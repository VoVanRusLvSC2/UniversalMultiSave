//! Match constructor rows around the exact assignment that publishes the
//! control. Replaying a factory restores the layout, never a second set of rows.
use super::{
    calls::lex,
    workers::{count, rows_of},
};
use crate::{
    keys::binding_key,
    transfer::{pair_history::valid_axis, Names},
    Kind,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
type Check<T> = Result<T, String>;

fn decimal(s: &str) -> bool {
    !s.is_empty() && (s == "0" || !s.starts_with('0')) && s.bytes().all(|b| b.is_ascii_digit())
}
fn literal(s: &str) -> bool {
    matches!(crate::tokens(s).next(),Some(Ok(t)) if t.text==s && t.kind==Kind::String)
}
fn layout(payload: &str) -> Check<String> {
    let actions: Vec<Vec<String>> =
        serde_json::from_str(payload).map_err(|_| "Invalid list placement")?;
    if actions.is_empty() {
        return Err("Empty list placement".into());
    }
    let mut code = String::new();
    for row in actions {
        let Some((op, args)) = row.split_first() else {
            return Err("Invalid list setter".into());
        };
        let integer = |v: &str| decimal(v.strip_prefix('-').unwrap_or(v));
        match (op.as_str(), args) {
            ("DialogControlSetVisible", [v]) if matches!(v.as_str(), "true" | "false") => {}
            ("DialogControlSetSize", [w, h]) if integer(w) && integer(h) => {}
            ("DialogControlSetPosition", [a, x, y])
                if a.starts_with("c_anchor")
                    && a.len() > 8
                    && valid_axis(a)
                    && integer(x)
                    && integer(y) => {}
            _ => return Err("Unexpected list layout operation".into()),
        }
        code += &format!(
            "UMSX_{op}(DialogControlLastCreated(),PlayerGroupAll(),{});",
            args.join(",")
        );
    }
    Ok(code)
}

fn writers(words: &[&str], path: &str, payload: &str) -> Check<()> {
    let edits: Vec<(String, Value)> =
        serde_json::from_str(payload).map_err(|_| format!("Invalid list edits {path}"))?;
    let mut additions = false;
    let mut expected = Vec::new();
    for (audience, label) in edits {
        let scope = match audience.as_str() {
            "all" => "PlayerGroupAll()",
            "event" => "PlayerGroupSingle(EventPlayer())",
            _ => return Err(format!("Invalid list audience {path}")),
        };
        let text = match label {
            Value::Null => {
                expected.push(format!("UMSX_RemoveAllItems({path},{scope});"));
                continue;
            }
            Value::String(s) if literal(&s) => format!("StringExternal({s})"),
            Value::Object(ref object) if object.len() == 2 => {
                let name = |key: &str| {
                    object
                        .get(key)
                        .and_then(|v| v.as_str())
                        .filter(|s| valid_axis(s))
                        .ok_or_else(|| format!("Invalid named list lookup {path}"))
                };
                format!("{}({}[EventPlayer()])", name("lookup")?, name("field")?)
            }
            _ => return Err(format!("Invalid named list label {path}")),
        };
        additions = true;
        expected.push(format!("UMSX_AddItem({path},{scope},{text});"));
    }
    if !additions {
        return Err(format!("No insertion for {path}"));
    }
    let prefix = format!("({path},");
    let prefix = lex(&prefix)?;
    let mut expected = expected.iter();
    for (i, &word) in words.iter().enumerate() {
        if matches!(
            word,
            "UMSX_AddItem"
                | "UMSX_RemoveAllItems"
                | "UMSX_RemoveItem"
                | "DialogControlAddItem"
                | "DialogControlRemoveAllItems"
                | "DialogControlRemoveItem"
                | "UMSX_DialogControlAddItem"
                | "UMSX_DialogControlRemoveItem"
                | "UMSX_DialogControlRemoveAllItems"
        ) && words[i + 1..].starts_with(&prefix)
        {
            let item = expected
                .next()
                .ok_or_else(|| format!("Extra named list edit {path}"))?;
            if !words[i..].starts_with(&lex(item)?) {
                return Err(format!("Changed named list edit {path}"));
            }
        }
    }
    if expected.next().is_some() {
        return Err(format!("Missing named list edit {path}"));
    }
    Ok(())
}

#[derive(Default)]
struct Anchors<'a> {
    direct: Vec<(usize, &'a str)>,
    claims: HashMap<&'a str, Vec<(usize, &'a str)>>,
}
impl<'a> Anchors<'a> {
    fn parse(words: &[&'a str]) -> Self {
        let mut out = Self::default();
        let mut depth = 0usize;
        let mut host = "";
        for (i, &word) in words.iter().enumerate() {
            match word {
                "{" => {
                    if depth == 0 {
                        host = if i >= 4 && words[i - 4] == "void" && words[i - 2..i] == ["(", ")"]
                        {
                            words[i - 3]
                        } else {
                            ""
                        };
                    }
                    depth += 1;
                }
                "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        host = "";
                    }
                }
                "DialogControlLastCreated" if i > 0 && words[i - 1] == "=" => {
                    out.direct.push((i, host))
                }
                "UMSL47_Claim" if words.get(i + 1) == Some(&"(") && i + 2 < words.len() => {
                    out.claims.entry(words[i + 2]).or_default().push((i, host))
                }
                _ => {}
            }
        }
        out
    }
}
const ROW_ACTIONS: [&str; 3] = [
    "UMSX_AddItem",
    "DialogControlAddItem",
    "DialogControlSelectItem",
];
struct Sequence<'a> {
    path: &'a str,
    parent: Option<&'a str>,
    local: bool,
    dynamic: bool,
    placement: Option<&'a String>,
}
impl Sequence<'_> {
    fn verify(
        &self,
        words: &[&str],
        anchors: &Anchors,
        labels: &[String],
        selected: usize,
        position: usize,
    ) -> Check<()> {
        let path = self.path;
        let key = binding_key(path, "Control");
        let address = format!("\"{key}\"");
        let claim = if self.local {
            format!("{path}=DialogControlLastCreated();")
        } else {
            format!("{path}=UMSL47_Claim({address},true,UMSL47_DialogControlLastCreated());")
        };
        let mut actions = vec![];
        for label in labels {
            if !literal(label) {
                return Err(format!("Invalid list label {path}"));
            }
            actions.push(format!("UMSX_AddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal({label}));"));
        }
        if selected != 0 {
            actions.push(format!(
                "DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),{selected});"
            ));
        }
        if position > actions.len() || (position > 0 && self.placement.is_some()) {
            return Err(format!("Invalid list publication {path}"));
        }
        let prior = actions[..position].concat();
        let after = actions[position..].concat();
        let setters = self.placement.map(String::as_str).unwrap_or_default();
        let code = format!("{prior}{claim}{setters}{after}");
        // A draw journal observes the published handle before its setters.
        // Require the very same owner, last-created cursor and list type.
        let journal = self.parent.filter(|_| self.local).map(|p| {
            format!("{prior}{claim}UMSO123_Add({p},DialogControlLastCreated(),c_triggerControlTypeListBox);{setters}{after}")
        });
        let journal = journal.as_deref().map(lex).transpose()?;
        let raw = format!("{claim}{}", setters.replace("UMSX_", ""));
        let sequence = lex(&code)?;
        let prefix = format!("{path}=");
        let prefix = lex(&prefix)?;
        let offset = lex(&prior)?.len() + prefix.len();
        let factory = self
            .parent
            .map(|p| format!("UMSX_UI{}", binding_key(p, "Dialog")));
        let child = format!("UMSX_Child{key}");
        let mut hits = 0;
        let mut replayed = 0;
        let claims = if self.local {
            anchors.direct.as_slice()
        } else {
            anchors
                .claims
                .get(address.as_str())
                .map(Vec::as_slice)
                .unwrap_or_default()
        };
        for &(anchor, host) in claims {
            let Some(start) = anchor.checked_sub(offset) else {
                continue;
            };
            if self.local && words[anchor - prefix.len()..anchor] == prefix {
                if host == child {
                    continue;
                }
                if Some(host) == factory.as_deref() {
                    if self.dynamic {
                        if !words[start..].starts_with(&sequence)
                            && !words[start..].starts_with(&lex(&raw)?)
                        {
                            return Err(format!("Changed empty list factory {path}"));
                        }
                        replayed += 1;
                    }
                    continue;
                }
            }
            let sequence = match journal.as_ref() {
                Some(s) if words[start..].starts_with(s) => s,
                _ if words[start..].starts_with(&sequence) => &sequence,
                _ => continue,
            };
            if words
                .get(start + sequence.len())
                .is_some_and(|s| ROW_ACTIONS.contains(s))
            {
                return Err(format!("Extra list constructor write {path}"));
            }
            if start > 0
                && words[start - 1] == ";"
                && words[..start - 1]
                    .iter()
                    .rev()
                    .take_while(|&&s| !matches!(s, ";" | "{" | "}"))
                    .any(|w| ROW_ACTIONS.contains(w))
            {
                return Err(format!("Extra row before list publication {path}"));
            }
            hits += 1;
        }
        if self.local && self.dynamic && replayed != 1 {
            return Err(format!("Missing or repeated empty list factory {path}"));
        }
        if hits != 1 {
            return Err(format!("Missing or changed registered list rows {path}"));
        }
        Ok(())
    }
}

pub fn verify(words: &[&str], rows: &[String], mut pending: Names, children: Names) -> Check<()> {
    if !pending.is_disjoint(&children) {
        return Err("Duplicate list owner".into());
    }
    pending.extend(children.iter().cloned());
    let mut layouts = HashMap::new();
    let mut written = HashSet::new();
    for [role, path, payload] in rows_of(rows, "ListWriters50")? {
        if role != "Control" || !pending.contains(path) || !written.insert(path) {
            return Err(format!("Invalid list writer {path}"));
        }
        writers(words, path, payload)?;
    }
    for [role, path, payload] in rows_of(rows, "ListLayout50")? {
        if role != "Control"
            || !pending.contains(path)
            || layouts.insert(path, layout(payload)?).is_some()
        {
            return Err(format!("Invalid list layout owner {path}"));
        }
    }
    if count(words, galaxy!("GraphControl49"))? != 1 {
        return Err("Changed registered list runtime".into());
    }
    let mut owners = HashMap::new();
    for [role, path, owner, _, _, _] in rows_of(rows, "BuilderControl49")? {
        if role == "Control" && children.contains(path) && owners.insert(path, owner).is_some() {
            return Err(format!("Duplicate list factory {path}"));
        }
    }
    let anchors = Anchors::parse(words);
    for row in rows {
        if !row.starts_with("RegisteredRows50\t") && !row.starts_with("BuilderRows50\t") {
            continue;
        }
        let data = row.split('\t').collect::<Vec<_>>();
        let &[route, "Control", path, selected, payload, ref offset @ ..] = data.as_slice() else {
            return Err("Invalid list evidence".into());
        };
        let local = children.contains(path);
        if !pending.remove(path) || local != (route == "BuilderRows50") || !decimal(selected) {
            return Err(format!("Wrong list route {path}"));
        }
        let position = match offset {
            [] if !local => 0,
            [value] if decimal(value) && (local || *value != "0") => value
                .parse::<usize>()
                .map_err(|_| "List publication overflow")?,
            _ => return Err(format!("Invalid list publication {path}")),
        };
        let labels: Vec<String> =
            serde_json::from_str(payload).map_err(|_| format!("Invalid list labels {path}"))?;
        let selected = selected
            .parse::<usize>()
            .map_err(|_| "List selection overflow")?;
        let dynamic = written.contains(path);
        if labels.is_empty() != dynamic
            || (dynamic && !layouts.contains_key(path))
            || selected > labels.len()
        {
            return Err(format!("Invalid list constructor {path}"));
        }
        Sequence {
            path,
            parent: owners.get(path).copied(),
            local,
            dynamic,
            placement: layouts.get(path),
        }
        .verify(words, &anchors, &labels, selected, position)?;
    }
    if let Some(path) = pending.iter().min() {
        return Err(format!("Missing registered list evidence {path}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_values_are_single_literals() {
        assert!(layout(r#"[["DialogControlSetPosition","c_anchorLeft","-1","0"]]"#).is_ok());
        for v in ["00", "+1", "", "1);Destroy();", "-"] {
            assert!(layout(&format!(r#"[["DialogControlSetSize","{v}","0"]]"#)).is_err());
        }
        assert!(!literal(r#""foo","bar""#));
    }
    #[test]
    fn untracked_row_removal_rejects_an_otherwise_complete_sequence() {
        let payload = r#"[["event","\"key\""]]"#;
        let code =
            r#"UMSX_AddItem(ui.rows,PlayerGroupSingle(EventPlayer()),StringExternal("key"));"#;
        assert!(writers(&lex(code).unwrap(), "ui.rows", payload).is_ok());
        let mutated = format!("{code} DialogControlRemoveItem(ui.rows,PlayerGroupAll(),1);");
        assert!(writers(&lex(&mutated).unwrap(), "ui.rows", payload).is_err());
    }
}
