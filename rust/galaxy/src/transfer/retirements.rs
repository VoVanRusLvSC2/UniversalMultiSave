//! Retire an owned board/window only where Recovery proves the expression is
//! a standalone destroy call with a stable address. Limit Recovery queries to
//! candidate bodies instead of reparsing every embedded library at once.
use crate::{
    positions::Positions,
    source::{mask, ScalarText, View},
    Cursor,
};
use std::collections::BTreeSet;

pub type Site = (usize, usize, String);
const HEADER: &str = "void WindowRelease() ";

struct Family<'a> {
    operation: &'static str,
    paths: Vec<&'a str>,
    roots: Vec<&'a str>,
}

fn families<'a>(source: &str, report: &'a str) -> Result<Vec<Family<'a>>, String> {
    let mut windows = BTreeSet::new();
    let mut boards = BTreeSet::new();
    for row in report.lines() {
        let mut cols = row.split('\t');
        let paths = match (cols.next(), cols.next()) {
            (Some("WindowVacancy49"), Some("TimerWindow")) => &mut windows,
            (Some("BoardRelease50"), Some("int")) => &mut boards,
            _ => continue,
        };
        let path = cols
            .nth(1)
            .filter(|path| !path.is_empty())
            .ok_or("Missing handle retirement path")?;
        paths.insert(path);
    }
    let mut result = vec![];
    for (operation, paths) in [
        ("TimerWindowDestroy", &windows),
        ("BoardDestroy", &boards),
        ("UMSX_BoardDestroy", &boards),
    ] {
        if !paths.is_empty() && source.contains(operation) {
            result.push(Family {
                operation,
                roots: paths
                    .iter()
                    .map(|path| path.split(['[', '.']).next().unwrap())
                    .collect(),
                paths: paths.iter().copied().collect(),
            });
        }
    }
    Ok(result)
}

fn patch(body: &str, masked: &str, op: &str, mut sites: Vec<Site>) -> Result<String, String> {
    let offsets = Positions::new(masked);
    let text = ScalarText::new(body);
    let length = body.chars().count();
    let mut cursor = 0;
    let mut result = String::new();
    sites.sort_unstable();
    for (start, end, address) in sites {
        // Recovery indexes the masked fragment in UTF-16 including the
        // synthetic header. Keep the original comments in untouched ranges.
        let range = |value| {
            offsets
                .scalar(value)
                .checked_sub(HEADER.len())
                .ok_or("Handle release points into header")
        };
        let (a, b) = (range(start)?, range(end)?);
        if a < cursor || a >= b || b > length || address.is_empty() {
            return Err("Invalid or overlapping handle release ranges".into());
        }
        let call = text.slice(a, b);
        if !call.starts_with(op) || !call.ends_with(';') {
            return Err("Handle release source range changed".into());
        }
        result.push_str(text.slice(cursor, a));
        result.push_str(&format!(
            "{{ if ({address}>0) {{ {op}({address}); {address}=0; }} }}"
        ));
        cursor = b;
    }
    result.push_str(text.slice(cursor, length));
    Ok(result)
}

pub fn close(
    source: &str,
    report: &str,
    mut query: impl FnMut(&str, &[&str], &str) -> Result<Vec<Site>, String>,
) -> Result<String, String> {
    let targets = families(source, report)?;
    if targets.is_empty() {
        return Ok(source.to_owned());
    }
    let mut cursor = Cursor::default();
    let mut result = String::with_capacity(source.len());
    let mut depth = 0usize;
    let mut start = 0;
    let mut last = 0;
    let unbalanced = "Unbalanced game script during window release verification";
    while let Some(token) = cursor.next_token(source).map_err(|e| e.to_string())? {
        match token.text {
            "{" => {
                if depth == 0 {
                    start = cursor.byte - 1
                }
                depth += 1;
            }
            "}" => {
                depth = depth.checked_sub(1).ok_or(unbalanced)?;
                if depth != 0 {
                    continue;
                }
                let mut body = std::borrow::Cow::Borrowed(&source[start..cursor.byte]);
                for family in &targets {
                    if !body.contains(family.operation)
                        || !family.roots.iter().any(|root| body.contains(root))
                    {
                        continue;
                    }
                    let masked = mask(&format!("{HEADER}{body}"), View::Recovery);
                    let sites = query(&masked, &family.paths, family.operation)?;
                    if !sites.is_empty() {
                        body = std::borrow::Cow::Owned(patch(
                            &body,
                            &masked,
                            family.operation,
                            sites,
                        )?);
                    }
                }
                if let std::borrow::Cow::Owned(body) = body {
                    result.push_str(&source[last..start]);
                    result.push_str(&body);
                    last = cursor.byte;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(unbalanced.into());
    }
    result.push_str(&source[last..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    const REPORT: &str = "BoardRelease50\tint\tlist[i0]\tlist[]";
    #[test]
    fn filter_bodies_and_keep_non_bmp_offsets_and_comments() {
        let source =
            r#"void unrelated(){Say("}");} void useIt(){/*🍀*/ Say("🚀"); BoardDestroy(list[i]);}"#;
        let mut calls = 0;
        let output = close(source, REPORT, |text, paths, op| {
            calls += 1;
            assert_eq!(paths, ["list[]"]);
            assert!(!text.contains("🍀"));
            let start = text[..text.find(op).unwrap()].encode_utf16().count();
            Ok(vec![(
                start,
                start + "BoardDestroy(list[i]);".len(),
                "list[i]".into(),
            )])
        })
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(
            output,
            source.replace(
                "BoardDestroy(list[i]);",
                "{ if (list[i]>0) { BoardDestroy(list[i]); list[i]=0; } }"
            )
        );
    }

    #[test]
    fn reject_invalid_ranges_before_returning_any_rewrites() {
        let body = "{BoardDestroy(x);}";
        let masked = format!("{HEADER}{body}");
        let start = HEADER.len() + 1;
        let site = (start, start + "BoardDestroy(x);".len(), "x".to_owned());
        for invalid in [
            (0, 1, "x".to_owned()),
            (start, usize::MAX, "x".to_owned()),
            site.clone(),
        ] {
            assert!(patch(body, &masked, "BoardDestroy", vec![site.clone(), invalid]).is_err());
        }
        assert!(
            close("} void f(){BoardDestroy(list[i]);}", REPORT, |_, _, _| Ok(
                vec![]
            ))
            .is_err()
        );
    }
}
