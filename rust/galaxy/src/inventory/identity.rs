//! Ownership checks for anonymous triggers and array members. A single
//! escaping record invalidates every proof derived from that root.
use crate::{calls::Syntax, storage::Field};
use std::collections::{HashMap, HashSet};

pub type Bindings = HashMap<String, String>;
pub type Managed = HashMap<String, (&'static str, &'static str, &'static str)>;

pub fn trigger_ids(
    source: &str,
    gui: Vec<(String, String)>,
    rows: &[Field],
    revision: &str,
) -> Result<Bindings, String> {
    let mut ids = HashMap::<String, Option<String>>::new();
    for (name, id) in gui {
        if !id.is_empty() && name.chars().count() == 16 && name.chars().all(char::is_lowercase) {
            ids.entry(format!("gt_{name}"))
                .and_modify(|v| *v = None)
                .or_insert(Some(id));
        }
    }
    if !revision.is_empty() {
        let mut declared = HashMap::new();
        for (path, kind, dims) in rows {
            if kind == "trigger"
                && dims.is_empty()
                && path
                    .strip_prefix("gt_")
                    .is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_lowercase()))
            {
                *declared.entry(path).or_insert(0usize) += 1;
            }
        }
        for (name, n) in declared {
            if n == 1 {
                ids.entry(name.clone())
                    .or_insert_with(|| Some(format!("script:{revision}/{name}")));
            }
        }
    }
    if ids.is_empty() {
        return Ok(Bindings::new());
    }
    let ast = Syntax::fragment(source)?;
    let words: Vec<_> = ast.items.iter().map(|t| t.text).collect();
    let mut created = HashSet::new();
    for (i, &word) in words.iter().enumerate() {
        if !ids.contains_key(word) || i > 0 && words[i - 1] == "." {
            continue;
        }
        let mut before = i;
        let mut after = i + 1;
        while before > 0 && words[before - 1] == "(" && ast.closes[before - 1] == after {
            if before >= 2 && words[before - 2] == "TriggerDestroy" {
                ids.remove(word);
                break;
            }
            before -= 1;
            after += 1;
        }
        if words.get(after) == Some(&"=") {
            let callback = format!("\"{word}_Func\"");
            if !words[after + 1..].starts_with(&["TriggerCreate", "(", &callback, ")", ";"])
                || !created.insert(word)
            {
                ids.remove(word);
            }
        }
    }
    Ok(ids
        .into_iter()
        .filter_map(|(name, id)| created.contains(name.as_str()).then_some((name, id?)))
        .collect())
}

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
enum Use {
    External,
    None,
    Close,
    Bind,
    Link,
    Check,
    Other,
}

fn classify(prefix: &[&str], idx: &[&str], tail: &[&str]) -> Use {
    match tail {
        ["=", "BankLastCreated", "(", ")", ";", ..] => Use::External,
        ["=", "c_timerWindowNone", ";", ..] => Use::None,
        [")", ";", ..] if prefix.ends_with(&["UMSD_Destroy", "("]) => Use::Close,
        _ => {
            // These names belong to the timer registry emitted by UMS.
            let ["udIndex", "[", key, "]"] = idx else {
                return Use::Other;
            };
            match tail {
                ["=", "udWindow", "[", k, "]", ";", ..] if key == k => Use::Bind,
                ["=", "id", ";", ..] if *key == "i" => Use::Link,
                ["==", "udWindow", "[", "i", "]", ")", ..] if *key == "i" => Use::Check,
                _ => Use::Other,
            }
        }
    }
}

pub fn members(source: &str, roots: &HashSet<String>) -> Result<Managed, String> {
    let ast = Syntax::fragment(source)?;
    let words: Vec<_> = ast.items.iter().map(|t| t.text).collect();
    let mut escaped = HashSet::new();
    let mut uses = HashMap::new();
    for (i, &name) in words.iter().enumerate() {
        if !roots.contains(name) {
            continue;
        }
        if words.get(i + 1) != Some(&"[") {
            if !(i > 0 && words[i - 1] == "]" && words.get(i + 1) == Some(&";")) {
                escaped.insert(name);
            }
            continue;
        }
        let end = ast.closes[i + 1];
        let [".", member, tail @ ..] = &words[end + 1..] else {
            escaped.insert(name);
            continue;
        };
        uses.entry((name, *member))
            .or_insert_with(HashSet::new)
            .insert(classify(&words[..i], &words[i + 2..end], tail));
    }
    let mut result = Managed::new();
    for ((root, member), modes) in uses {
        if escaped.contains(root) {
            continue;
        }
        let key = format!("{root}[].{member}");
        if modes.len() == 1 && modes.contains(&Use::External) {
            result.insert(
                key,
                (
                    "bank",
                    "ExternalBank",
                    "Write-only cache of a map-owned bank",
                ),
            );
        } else if [Use::Link, Use::Bind, Use::Check]
            .iter()
            .all(|m| modes.contains(m))
            && !modes.contains(&Use::External)
            && !modes.contains(&Use::Other)
        {
            result.insert(
                key,
                (
                    "TimerWindow",
                    "TimerRegistry",
                    "Countdown recreates and rebinds the window",
                ),
            );
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destroy_through_parentheses_revokes_gui_identity() {
        let label = "abcdefghijklmnop";
        let name = format!("gt_{label}");
        let assignment = format!("{name}=TriggerCreate(\"{name}_Func\");");
        let probe = |s: &str| trigger_ids(s, vec![(label.into(), "X".into())], &[], "").unwrap();
        assert_eq!(probe(&assignment)[&name], "X");
        assert!(probe(&format!("{assignment}TriggerDestroy(({name}));")).is_empty());
        assert!(probe(&format!("{assignment}({name})=other;")).is_empty());
    }
    #[test]
    fn aliases_escape_the_whole_owner_not_neighboring_arrays() {
        let roots = HashSet::from(["a".into(), "b".into()]);
        let body = "a[i].x=BankLastCreated(); b[i].x=BankLastCreated(); Take(a[f(x)]);";
        let found = members(body, &roots).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found["b[].x"].1, "ExternalBank");
    }
}
