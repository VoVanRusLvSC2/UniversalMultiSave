//! Comparison-only event references. Preserve the set of equal targets
//! across a layout rebuild, since several slots may alias one button.

use crate::{
    keys::binding_key,
    transfer::{Names, Routes},
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Clicks = BTreeMap<String, Vec<String>>;
pub type Evidence = (String, String, String, String, Vec<String>);
pub type Controls = HashMap<String, Vec<(String, String)>>;
type Check<T> = Result<T, String>;

/// A choice only retains equality with named buttons. A window with anonymous
/// artwork can still supply a verified button identity after reconstruction.
pub fn owner_guard(key: &str, button: &str, parent: &str) -> String {
    format!(
        r#"if ({button}>0 && ({parent}<=0 || DialogControlGetDialog({button})!={parent} || DialogControlGetType({button})!=c_triggerControlTypeButton)) {{ DataTableSetString(true,"UMS.VerifyError","Changed click owner {key} {button}"); return false; }}"#
    )
}

fn covered(target: &str, controls: &Controls) -> bool {
    if let Some((head, tail)) = target.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
        let Ok(slot) = tail.parse::<usize>() else {
            return false;
        };
        return matches!(controls.get(&format!("{head}[i0]")).map(Vec::as_slice),
            Some([(_,size)]) if size.parse::<usize>().is_ok_and(|n|slot<n));
    }
    controls.contains_key(target)
}
pub fn collect(
    facts: Vec<Evidence>,
    listeners: &[String],
    triggers: &Routes,
    controls: &Controls,
    includes: &Names,
    records: &Names,
) -> (Clicks, Vec<String>) {
    let mut result = Clicks::new();
    let mut rows = Vec::new();
    let mut owners: HashMap<&str, Option<&str>> = HashMap::new();
    for (handle, callback) in triggers {
        if listeners.iter().filter(|h| *h == handle).count() == 1 {
            owners
                .entry(callback)
                .and_modify(|v| *v = None)
                .or_insert(Some(handle));
        }
    }
    for (field, writer, reader, local, targets) in facts {
        let Some(Some(handle)) = owners.get(writer.as_str()) else {
            continue;
        };
        if !controls.get(&field).is_some_and(Vec::is_empty) || !(1..=30).contains(&targets.len()) {
            continue;
        }
        let mut seen = HashSet::new();
        if std::iter::once(&field).chain(&targets).any(|s| {
            let base = s.split(['.', '[']).next().unwrap_or_default();
            includes.contains(base) || s.contains('.') && records.contains(base) || !seen.insert(s)
        }) || !targets.iter().all(|target| covered(target, controls))
        {
            continue;
        }
        rows.push(format!(
            "DelayedClick49\tControl\t{field}\t{handle}\t{writer}\t{reader}\t{local}\t{}",
            targets.join(",")
        ));
        result.insert(field, targets);
    }
    (result, rows)
}

pub type Generated = (Vec<String>, Vec<String>, Vec<String>);
pub fn emit(routes: Clicks) -> Check<Generated> {
    let mut output = Generated::default();
    for (field, targets) in routes {
        if !(1..=30).contains(&targets.len()) {
            return Err(format!("Invalid event choice width for {field}"));
        }
        let key = binding_key(&field, "Control");
        let mut matches = Vec::new();
        let mut resolve = Vec::new();
        for (i, target) in targets.iter().enumerate() {
            let bit = 1u32 << i;
            matches.push(format!("    if (value=={target}) {{ bits+={bit}; }}"));
            resolve.push(format!("    if ((bits&{bit})!=0) {{ value={target}; }}"));
        }
        output.0.push(
            galaxy!("ClickRecord49")
                .replace("\r\n", "\n")
                .replace("@key", &key)
                .replace("@field", &field)
                .replace("@limit", &(1u32 << targets.len()).to_string())
                .replace("@matches", &matches.join("\n"))
                .replace("@resolve", &resolve.join("\n")),
        );
        output.1.push(format!(
            "    if (!UMSF49_Choice{key}(true)) {{ return false; }}"
        ));
        output.2.push(format!(
            "    if (!UMSF49_Choice{key}(false)) {{ return false; }}"
        ));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_listeners_and_invalid_indices_are_not_promoted() {
        let controls = Controls::from([
            ("clicked".into(), vec![]),
            ("menu[i0]".into(), vec![("i0".into(), "2".into())]),
        ]);
        let run = |target: &str, handles: Routes| {
            collect(
                vec![(
                    "clicked".into(),
                    "onClick".into(),
                    "read".into(),
                    "v".into(),
                    vec![target.into()],
                )],
                &["a".into(), "b".into()],
                &handles,
                &controls,
                &Names::new(),
                &Names::new(),
            )
            .0
        };
        let mut triggers = Routes::from([("a".into(), "onClick".into())]);
        assert_eq!(run("menu[1]", triggers.clone()).len(), 1);
        assert!(run("menu[2]", triggers.clone()).is_empty());
        triggers.insert("b".into(), "onClick".into());
        assert!(run("menu[1]", triggers).is_empty());
    }
}
