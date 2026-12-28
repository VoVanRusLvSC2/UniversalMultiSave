//! Resolve dynamic trigger callbacks only to declared, map-owned global handles.
//! A local, member or expression may still suspend but has no stable global ID.
use crate::{tokens, Kind};
use std::collections::HashSet;

pub type Registration = (Option<String>, String, usize);

pub fn entries(
    source: &str,
    suspenders: &HashSet<String>,
    recovery: Option<Vec<Registration>>,
) -> Result<Vec<Registration>, String> {
    let ts = tokens(source)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut depth = 0isize;
    let mut handles = HashSet::new();
    for w in ts.windows(3) {
        match w[0].text {
            "{" => depth += 1,
            "}" => depth -= 1,
            "trigger" if depth == 0 && matches!(w[2].text, ";" | "=") => {
                handles.insert(w[1].text);
            }
            _ => (),
        }
    }
    if let Some(nodes) = recovery {
        return Ok(nodes
            .into_iter()
            .filter(|(_, name, _)| suspenders.contains(name))
            .map(|(handle, name, line)| {
                (handle.filter(|h| handles.contains(h.as_str())), name, line)
            })
            .collect());
    }
    let mut entries = Vec::new();
    for (i, w) in ts.windows(4).enumerate() {
        if w[0].text != "TriggerCreate"
            || w[1].text != "("
            || w[2].kind != Kind::String
            || w[3].text != ")"
        {
            continue;
        }
        let name = &w[2].text[1..w[2].text.len() - 1];
        if !suspenders.contains(name) {
            continue;
        }
        let handle = if i >= 3
            && ts[i - 1].text == "="
            && handles.contains(ts[i - 2].text)
            && !matches!(ts[i - 3].text, "." | "trigger")
        {
            Some(ts[i - 2].text.to_owned())
        } else {
            None
        };
        entries.push((handle, name.to_owned(), w[0].line));
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn global_member_and_local() {
        let src = r#"trigger action;
        void f(){action=TriggerCreate("Callback");
        s.action=TriggerCreate("Callback");
        trigger temp=TriggerCreate("Callback");
        action=TriggerCreate("Other");}"#;
        let callbacks = HashSet::from(["Callback".to_owned()]);
        let records = vec![
            (Some("action".into()), "Callback".into(), 2),
            (Some("s.action".into()), "Callback".into(), 3),
            (Some("temp".into()), "Callback".into(), 4),
            (Some("action".into()), "Other".into(), 5),
        ];
        let expected = vec![
            (Some("action".into()), "Callback".into(), 2),
            (None, "Callback".into(), 3),
            (None, "Callback".into(), 4),
        ];
        assert_eq!(entries(src, &callbacks, Some(records)).unwrap(), expected);
        assert_eq!(entries(src, &callbacks, None).unwrap(), expected);
    }
}
