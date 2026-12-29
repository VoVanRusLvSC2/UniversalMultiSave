//! Match GUI leaves by complete calls, never by substrings in string literals.
//! Recognized leaves may remain editable beside unrelated campaign actions.
use super::journal::snippet;
use crate::{calls::Syntax, source::ScalarText, Kind};

pub fn campaign(actions: &str) -> Result<bool, String> {
    Ok(Syntax::parse(actions)?.items.iter().any(|token| {
        token.kind == Kind::Name
            && token
                .text
                .strip_prefix("lib")
                .and_then(|s| s.split_once("_gf_"))
                .is_some_and(|(id, _)| !id.is_empty())
    }))
}

pub fn bookmark(index: usize) -> String {
    snippet("bookmark", &[("index", &index.to_string())]) + "\n"
}

pub fn worker(index: usize, locals: &str, actions: &str) -> (String, String, String) {
    let name = format!("UMSX_Action{index}");
    let args = [
        ("worker", name.as_str()),
        ("locals", locals),
        ("actions", actions),
    ];
    (
        snippet("dispatch", &args) + "\n",
        snippet("handler", &args),
        format!("{name}();"),
    )
}

fn standalone(line: &str) -> Option<&str> {
    let syntax = Syntax::parse(line).ok()?;
    let call = syntax.calls("").next()?;
    (call.index == 0
        && call.after + 1 == syntax.items.len()
        && syntax.items[call.after].text == ";")
        .then_some(call.name)
}

pub struct Caption<'a> {
    pub native: &'static str,
    pub script: &'a str,
    pub params: Vec<&'a str>,
}

/// Only a direct localized argument with a known parameter owner can be
/// replaced. A quoted example of StringExternal is not a GUI dependency.
pub fn captions<'a>(actions: &str, after: &'a str) -> Option<Vec<Caption<'a>>> {
    if !actions.contains("lib") || actions.lines().count() != after.lines().count() {
        return None;
    }
    let mut result = vec![];
    for (before, changed) in actions.lines().zip(after.lines()) {
        if before == changed {
            continue;
        }
        let (native, wrapper) = match standalone(before.strip_prefix("    ")?)? {
            "TransmissionSendForPlayerSelect" => {
                ("00B542C6", "UMSX_TransmissionSendForPlayerSelect")
            }
            "UnitGroupIssueOrder" => ("00000108", "UMSX_GroupOrderAtUnit"),
            "TriggerStop" => ("698FE891", "UMSX_TriggerStop"),
            "TriggerDestroy" => ("F97DA2B8", "UMSX_TriggerDestroy"),
            _ => return None,
        };
        let script = changed.trim();
        if standalone(script)? != wrapper {
            return None;
        }
        let mut params = vec![];
        if native == "00B542C6" {
            let syntax = Syntax::parse(script).ok()?;
            for call in syntax
                .calls("StringExternal")
                .filter(|c| c.name == "StringExternal")
            {
                let token = &syntax.items[call.index + 2];
                if call.spans.as_slice() != [(token.start, token.end)] || token.kind != Kind::String
                {
                    return None;
                }
                if let Some(id) = token
                    .text
                    .strip_prefix("\"Param/Value/")
                    .and_then(|s| s.strip_suffix('"'))
                {
                    params.push(id);
                }
            }
            if params.is_empty() {
                return None;
            }
        }
        result.push(Caption {
            native,
            script,
            params,
        });
    }
    (!result.is_empty()).then_some(result)
}

pub struct Tail<'a> {
    pub body: &'a str,
    pub plain: String,
    pub record: String,
    pub merged: String,
}

pub fn direct_lines(body: &str) -> Option<Vec<&str>> {
    body.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| standalone(s).map(|_| s))
        .collect()
}

/// Extract only generated top-level journal statements and only if all of
/// them can slide to the final return without crossing a suspension or branch.
pub fn tail<'a>(actions: &'a str, after: &str) -> Option<Tail<'a>> {
    if !after.contains("UMSX_Observe(") {
        return None;
    }
    let head = actions.trim_end().strip_suffix("    return true;")?;
    if !head.is_empty() && !head.ends_with('\n') {
        return None;
    }
    let syntax = Syntax::parse(head).ok()?;
    if syntax.items.iter().any(|t| {
        t.text.starts_with("Wait")
            || matches!(
                t.text,
                "{" | "}"
                    | "return"
                    | "if"
                    | "else"
                    | "while"
                    | "do"
                    | "for"
                    | "switch"
                    | "break"
                    | "continue"
                    | "TriggerExecute"
            )
    }) {
        return None;
    }
    let tree = Syntax::parse(after).ok()?;
    let view = ScalarText::new(after);
    let mut plain = String::new();
    let mut record = String::new();
    let mut previous = 0;
    for call in tree
        .calls("UMSX_Observe")
        .filter(|c| c.name == "UMSX_Observe")
    {
        let valid = call.spans.len() == 2
            && call.spans.iter().all(|&(a, b)| {
                let value = view.slice(a, b);
                value.len() == 18
                    && value.starts_with('"')
                    && value.ends_with('"')
                    && value[1..17]
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            });
        if !valid {
            continue;
        }
        let start = view.byte(call.start);
        let end = view.byte(call.end);
        if !after[..start].ends_with("    ")
            || start > 4 && !after[..start - 4].ends_with('\n')
            || !after[end..].starts_with(";\n")
        {
            continue;
        }
        plain.push_str(&after[previous..start - 4]);
        record.push_str(&after[start - 4..end + 2]);
        previous = end + 2;
    }
    if record.is_empty() {
        return None;
    }
    plain.push_str(&after[previous..]);
    let merged = format!("{head}{record}{}", &actions[head.len()..]);
    Some(Tail {
        body: head,
        plain,
        record,
        merged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_direct_caption_has_an_editable_owner() {
        let src = "    TransmissionSendForPlayerSelect(libFoo());";
        let ok = "    UMSX_TransmissionSendForPlayerSelect(StringExternal(\"Param/Value/ID\"));";
        assert_eq!(captions(src, ok).unwrap()[0].params, ["ID"]);
        assert!(captions(
            src,
            r#"    UMSX_TransmissionSendForPlayerSelect("StringExternal(\"Param/Value/ID\")");"#
        )
        .is_none());
        assert!(captions(src, &format!("{ok} Bad();")).is_none());
    }
    #[test]
    fn tail_preserves_unicode_and_rejects_jumps() {
        let record = "    UMSX_Observe(\"0000000000000000\",\"fedcba9876543210\");\n";
        let head = "    Paint(\"краска 🚀 Wait()\");\n";
        let src = format!("{head}    return true;\n");
        let out = tail(&src, &format!("{record}{src}")).unwrap();
        assert_eq!(out.plain, src);
        assert_eq!(out.merged, format!("{head}{record}    return true;\n"));
        assert!(tail(&format!("    if (ok) {src}"), record).is_none());
        assert!(tail(&format!("    Wait(t,c_timeGame);\n{src}"), record).is_none());
        assert!(tail(&src, &format!("/*\n{record}*/")).is_none());
    }
}
