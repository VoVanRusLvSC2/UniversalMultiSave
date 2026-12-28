//! Hoist a suspension only across a prefix that does not read mutable state.
//! This protects short-circuit evaluation, loop tests and target subscripts.
use super::{generic, Names};
use crate::{frames::entry::ScalarText, tokens, Kind, Token};

pub(super) fn stream(line: &str) -> Result<Vec<Token<'_>>, String> {
    tokens(line)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

pub type Split = (String, String, String);
pub fn first(
    line: &str,
    kind: impl Fn(&str) -> Option<String>,
    temp: &str,
    indices: &Names,
) -> Result<Option<Split>, String> {
    let ts = stream(line)?;
    let Some((i, ty)) = ts.windows(2).enumerate().find_map(|(i, w)| {
        if w[0].kind == Kind::Name && w[1].text == "(" {
            kind(w[0].text).map(|t| (i, t))
        } else {
            None
        }
    }) else {
        return Ok(None);
    };
    let name = ts[i].text;
    let token = |k: usize| ts.get(k).map_or("", |t| t.text);
    let mut start = 0;
    if ts[0].kind == Kind::Name {
        let mut j = 1;
        while j < i {
            if j + 1 < i && token(j) == "." && ts[j + 1].kind == Kind::Name {
                j += 2
            } else if j + 2 < i
                && token(j) == "["
                && token(j + 2) == "]"
                && (token(j + 1).bytes().all(|b| b.is_ascii_digit())
                    || indices.contains(token(j + 1)))
            {
                j += 3
            } else {
                break;
            }
        }
        if j < i && token(j) == "=" {
            start = j + 1
        }
    }
    if ts[..i].iter().any(|t| matches!(t.text, "{" | "}")) {
        return Err(format!("conditional expression containing {name}"));
    }
    // Canonical branch headers can end in an opening brace. Only pair
    // parentheses belonging to this call, never the outer branch.
    let mut depth = 0;
    let end = (i + 1..ts.len())
        .find(|&j| {
            match token(j) {
                "(" => depth += 1,
                ")" => depth -= 1,
                _ => {}
            }
            depth == 0
        })
        .ok_or("unclosed suspending expression")?;
    if start <= 2 && i == start && end + 2 == ts.len() && token(end + 1) == ";" {
        return Ok(None);
    }
    if !generic(&ty) || matches!(token(0), "else" | "while" | "for" | "do" | "switch") {
        return Err(format!("unsupported suspending expression in {name}"));
    }
    for (j, item) in ts.iter().enumerate().take(i).skip(start) {
        if matches!(token(j), "(" | "!" | "~" | "-" | "+") {
            continue;
        }
        if item.kind == Kind::Name && token(j + 1) == "(" && kind(token(j)).is_none() {
            continue;
        }
        return Err(format!("conditional or reordered call to {name}"));
    }
    let text = ScalarText::new(line);
    let a = text.byte(ts[i].start);
    let b = text.byte(ts[end].end);
    Ok(Some((
        ty,
        format!("{temp} = {};", &line[a..b]),
        format!("{}{temp}{}", &line[..a], &line[b..]),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_subscripts_only() {
        let ty = |s: &str| (s == "Later").then(|| "int".into());
        let keys = Names::from(["slot".into()]);
        let take = |line: &str| first(line, ty, "tmp", &keys);
        assert_eq!(
            take("a[slot].v=Later(x);").unwrap().unwrap().2,
            "a[slot].v=tmp;"
        );
        assert!(take("Credit(Other(),Later(x));").is_err());
        assert!(take("if (ready && Later(x)) {").is_err());
        assert!(take("a[i++]=Later(x);").is_err());
        assert!(take("x=Later(y);").unwrap().is_none());
    }
}
