//! Locate editor metadata in the outer body only. Labels in a tooltip,
//! commented example or nested branch cannot split a resumable invocation.
use crate::{
    source::{string_len, ScalarText},
    tokens,
};

fn label(text: &str, name: &str) -> Option<usize> {
    let mut pos = 0;
    let mut depth = 0usize;
    while let Some(at) = text[pos..].find(['/', '"', '{', '}']) {
        pos += at;
        let rest = &text[pos..];
        if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            if depth == 0 && rest[..end].trim_end() == name {
                return Some(pos);
            }
            pos += end;
        } else if let Some(after) = rest.strip_prefix("/*") {
            pos += after.find("*/")? + 4;
        } else if rest.starts_with('"') {
            pos += string_len(rest, true)?;
        } else {
            match rest.as_bytes()[0] {
                b'{' => depth += 1,
                b'}' => depth = depth.checked_sub(1)?,
                _ => {}
            }
            pos += 1;
        }
    }
    None
}

pub fn actions(body: &str) -> Option<(&str, &str)> {
    let pos = label(body, "// Actions")?;
    Some((&body[..pos], &body[pos + "// Actions".len()..]))
}
pub fn position(body: &str) -> Option<usize> {
    actions(body).map(|(prefix, _)| prefix.chars().count())
}
pub fn parts(body: &str) -> Result<(String, String, String, bool), String> {
    let (pre, rest) = actions(body).ok_or("blocking call or custom prologue")?;
    let mut ts = tokens(rest);
    let mut end = 0;
    for word in [
        "if",
        "(",
        "!",
        "runActions",
        ")",
        "{",
        "return",
        "true",
        ";",
        "}",
    ] {
        let token = ts
            .next()
            .and_then(Result::ok)
            .filter(|t| t.text == word)
            .ok_or("custom action guard")?;
        end = token.end;
    }
    let rest = &rest[ScalarText::new(rest).byte(end)..];
    let pre = &pre[..label(pre, "// Conditions").unwrap_or(pre.len())];
    let (decl, initial) = if let Some(at) = label(pre, "// Variable Initialization") {
        (
            &pre[..at],
            pre[at + "// Variable Initialization".len()..].trim(),
        )
    } else {
        (pre, "")
    };
    let has_cursor = pre.contains("uwMarkerResume");
    Ok((decl.into(), initial.into(), rest.into(), has_cursor))
}

pub fn checked(
    actions: &str,
    initial: &str,
    direct_timer: bool,
) -> Result<(String, String), String> {
    for token in tokens(actions) {
        let t = token.map_err(|e| e.to_string())?;
        if matches!(t.text, "testConds" | "runActions")
            || t.text
                .strip_prefix("WaitFor")
                .is_some_and(|s| !s.is_empty())
            || (!direct_timer && t.text == "EventTimer")
        {
            return Err("unsupported event or blocking action".into());
        }
    }
    if initial.contains("EventPlayer") {
        let ts = tokens(initial)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        if ts.len() == 6
            && ts[0].kind == crate::Kind::Name
            && ts[1..]
                .iter()
                .map(|t| t.text)
                .eq(["=", "EventPlayer", "(", ")", ";"])
        {
            return Ok((format!("{initial}\n{actions}"), String::new()));
        }
    }
    Ok((actions.into(), initial.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_outer_comment_starts_an_action() {
        let pre="string caption;\n// Variable Initialization\ncaption=\"💎 // Actions\";\n// Conditions\n/*\n// Actions\n*/\nif(testConds){\n// Actions\nCheck();}\n";
        let src = format!("{pre}// Actions\r\n if (! runActions) {{ return true; }}\nReward();");
        assert_eq!(position(&src), Some(pre.chars().count()));
        let (decl, init, body, _) = parts(&src).unwrap();
        assert_eq!(decl, "string caption;\n");
        assert_eq!(init, "caption=\"💎 // Actions\";");
        assert_eq!(body, "\nReward();");
        assert_eq!(position(pre), None);
    }
    #[test]
    fn event_response_only_moves_on_single_assignment() {
        let (actions, init) = checked("Show(\"WaitFor X\");", "p = EventPlayer();", false).unwrap();
        assert!(init.is_empty() && actions.starts_with("p = EventPlayer();\n"));
        assert_eq!(
            checked("Tick();", "p=EventPlayer(); Grant();", false)
                .unwrap()
                .0,
            "Tick();"
        );
        assert!(checked("WaitForPlayer();", "", false).is_err());
    }
}
