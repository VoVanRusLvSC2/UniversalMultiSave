//! A suspended dialog local holds an engine ID which can become stale. Bind
//! the generated spill reload to the saved child instead. Index the selected
//! worker bodies once, including all locals sharing a worker.
use crate::{calls::Syntax, source::ScalarText};
use std::collections::HashMap;

pub type Local = (String, String, String);

pub fn rebind(runtime: &str, locals: &[Local]) -> Result<String, String> {
    if locals.is_empty() {
        return Ok(runtime.into());
    }
    let mut requested = HashMap::<_, HashMap<_, _>>::new();
    for (owner, local, child) in locals {
        let row = requested.entry(format!("UMSW_Run{owner}")).or_default();
        if row.insert(local.as_str(), child).is_some() {
            return Err(format!("Duplicate local dialog handoff {owner} {local}"));
        }
    }
    let syntax = Syntax::parse(runtime)?;
    let tokens = &syntax.items;
    let mut edits = vec![];
    let mut seen = std::collections::HashSet::new();
    for (i, signature) in tokens.windows(5).enumerate() {
        if signature[0].text != "bool"
            || signature[2].text != "("
            || signature[3].text != ")"
            || signature[4].text != "{"
        {
            continue;
        }
        let worker = signature[1].text;
        let Some(fields) = requested.get(worker) else {
            continue;
        };
        if !seen.insert(worker) {
            return Err(format!("Duplicate local dialog worker {worker}"));
        }
        let mut matched = std::collections::HashSet::new();
        let body = &tokens[i + 4..syntax.closes[i + 4]];
        for span in body.windows(8) {
            let name = span[1].text;
            let Some(child) = fields.get(name) else {
                continue;
            };
            if !matches!(span[0].text, ";" | "{" | "}")
                || span[2].text != "="
                || !span[3]
                    .text
                    .strip_prefix("uwDataint")
                    .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
                || span[4].text != "["
                || span[5].text != "uwSlot"
                || span[6].text != "]"
                || span[7].text != ";"
            {
                continue;
            }
            if !matched.insert(name) {
                return Err(format!("Duplicate local dialog handoff {worker} {name}"));
            }
            edits.push((span[3].start, span[6].end, child));
        }
        if let Some(name) = fields.keys().filter(|name| !matched.contains(**name)).min() {
            return Err(format!(
                "Missing local dialog handoff {} {name}",
                &worker["UMSW_Run".len()..]
            ));
        }
    }
    if let Some(name) = requested
        .keys()
        .filter(|name| !seen.contains(name.as_str()))
        .min()
    {
        return Err(format!(
            "Missing local dialog worker {}",
            &name["UMSW_Run".len()..]
        ));
    }
    let text = ScalarText::new(runtime);
    let mut result = String::with_capacity(runtime.len());
    let mut previous = 0;
    for (start, end, child) in edits {
        if start < previous {
            return Err("Overlapping local dialog handoffs".into());
        }
        result.push_str(text.slice(previous, start));
        result.push_str(&format!("DialogControlGetDialog({child})"));
        previous = end;
    }
    result.push_str(&runtime[text.byte(previous)..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_rebind_the_requested_workers_once() {
        let code = r#"// 🦀
bool UMSW_Run2(){a=uwDataint1[uwSlot];}
bool UMSW_Run5(){Say("a=uwDataint0[uwSlot];");a=uwDataint2[uwSlot]; b = uwDataint7[uwSlot];}"#;
        let rows = [
            ("5".into(), "b".into(), "kids[2]".into()),
            ("5".into(), "a".into(), "kids[1]".into()),
        ];
        assert_eq!(
            rebind(code, &rows).unwrap(),
            code.replace("uwDataint2[uwSlot]", "DialogControlGetDialog(kids[1])")
                .replace("uwDataint7[uwSlot]", "DialogControlGetDialog(kids[2])")
        );
        for bad in [
            format!("{code}{code}"),
            code.replace("b =", "other ="),
            code.replace("b =", "a=uwDataint6[uwSlot]; b ="),
            code.replace("Run5", "Run8"),
        ] {
            assert!(rebind(&bad, &rows).is_err());
        }
    }
}
