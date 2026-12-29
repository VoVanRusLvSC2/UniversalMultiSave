//! Give a scrolling label a private field before worker lowering. Resuming
//! after a Wait must use that saved control, never a later LastCreated value.
use super::{gui::Edit, registrations::patch};
use crate::{source::ScalarText, tokens, transfer::Names, Kind};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

pub type Function = (usize, usize, String);
pub type Claim = (String, String, String, usize);
pub type Claims = BTreeMap<String, Claim>;
pub type Children = HashMap<String, (String, String)>;

const HELPERS: &[&str] = &[
    "DialogCreate",
    "DialogLastCreated",
    "DialogSetImageVisible",
    "libNtve_gf_CreateDialogItemLabel",
    "libNtve_gf_SetDialogItemStyle",
    "DialogControlLastCreated",
    "DialogSetVisible",
    "PlayerGroupAll",
    "DialogControlSetPosition",
    "Wait",
    "StringExternal",
    "StringToText",
    "ColorWithAlpha",
    "Color",
];

pub fn relevant(source: &str) -> bool {
    [
        "DialogControlSetPosition",
        "DialogControlLastCreated",
        "libNtve_gf_CreateDialogItemLabel",
        "Wait",
    ]
    .iter()
    .all(|n| source.contains(n))
}
pub fn inspect_library(source: &str) -> bool {
    HELPERS.iter().any(|name| source.contains(name))
}
pub fn shadowed(functions: &[Function]) -> bool {
    functions
        .iter()
        .any(|(_, _, name)| HELPERS.contains(&name.as_str()))
}

pub struct Site {
    pub function: String,
    pub owner: String,
    pub positions: Vec<usize>,
}

/// Only a complete boolean GUI callback can publish a label. All positions
/// are offsets in the original source, including text before the callback.
pub fn callbacks<'a>(source: &'a str, functions: &'a [Function]) -> Vec<(usize, &'a str, &'a str)> {
    let view = ScalarText::new(source);
    let len = source.chars().count();
    let mut result = vec![];
    for (start, end, name) in functions {
        let Some(open) = start.checked_sub(5) else {
            continue;
        };
        if end > &len || start > end || view.slice(open, *start) != "bool " {
            continue;
        }
        let body = view.slice(open, *end);
        if [
            "// Actions",
            "DialogControlSetPosition",
            "DialogControlLastCreated",
        ]
        .iter()
        .all(|s| body.contains(s))
        {
            result.push((open, name.as_str(), body));
        }
    }
    result
}

fn root(name: &str) -> &str {
    name.split('.').next().unwrap()
}

fn declarations(
    source: &str,
    counts: &HashMap<&str, usize>,
) -> Result<HashMap<String, usize>, String> {
    // The global slot must follow its owner, outside structures and before
    // generated workers. Ambiguous declarations cannot supply an owner.
    let mut result = HashMap::new();
    let mut depth = 0usize;
    let mut statement = Vec::new();
    let roots: std::collections::HashSet<_> = counts.keys().map(|name| root(name)).collect();
    for token in tokens(source) {
        let t = token.map_err(|e| e.to_string())?;
        match t.text {
            "{" => depth += 1,
            "}" => {
                depth = depth.saturating_sub(1);
                statement.clear();
            }
            _ if depth != 0 => (),
            ";" => {
                if let [(Kind::Name, _), (_, name)] = statement.as_slice() {
                    if roots.contains(name) {
                        result
                            .entry(String::from(*name))
                            .and_modify(|p| *p = 0)
                            .or_insert(t.end);
                    }
                }
                statement.clear();
            }
            "include" => (),
            _ if t.kind != Kind::String => statement.push((t.kind, t.text)),
            _ => (),
        }
    }
    Ok(result)
}

fn replace_reads(
    view: &ScalarText<'_>,
    len: usize,
    refs: &[usize],
    alias: &str,
) -> Option<Vec<Edit>> {
    let mut edits = Vec::new();
    for &pos in refs {
        if pos >= len {
            return None;
        }
        let mut it = tokens(view.slice(pos, len.min(pos + 256)));
        for (i, want) in ["DialogControlLastCreated", "(", ")"].iter().enumerate() {
            let t = it.next()?.ok()?;
            if t.text != *want {
                return None;
            }
            edits.push((
                pos + t.start,
                pos + t.end,
                if i == 0 { alias.into() } else { String::new() },
            ));
        }
    }
    Some(edits)
}

pub fn publish(
    source: &str,
    libraries: &[String],
    sites: Vec<Site>,
    tracked: bool,
) -> Result<(String, Claims), String> {
    if sites.is_empty() {
        return Ok((source.into(), Claims::new()));
    }
    let mut counts = HashMap::new();
    for s in &sites {
        *counts.entry(s.owner.as_str()).or_insert(0) += 1;
    }
    let slots = declarations(source, &counts)?;
    let view = ScalarText::new(source);
    let len = source.chars().count();
    let mut claims = Claims::new();
    let mut edits = vec![];
    for Site {
        owner,
        function,
        positions,
    } in &sites
    {
        let [decl, local, after, start, refs @ ..] = positions.as_slice() else {
            continue;
        };
        let Some(slot) = slots.get(root(owner)).copied() else {
            continue;
        };
        if counts[owner.as_str()] != 1
            || slot == 0
            || slot >= *decl
            || decl >= local
            || local >= after
            || after >= start
            || *start >= len
            || refs.is_empty()
            || refs.iter().any(|r| r <= start)
            || !view.slice(*decl, len).starts_with("bool ")
            || view.slice(after - 1, *after) != ";"
        {
            continue;
        }
        let digest = format!("{:x}", Sha256::digest(format!("{function}.{owner}")));
        let suffix = &digest[..16];
        if source.contains(suffix) || libraries.iter().any(|lib| lib.contains(suffix)) {
            continue;
        }
        let field = format!("gv_umsScroll50_{suffix}");
        let alias = format!("lv_umsScroll50_{suffix}");
        let Some(reads) = replace_reads(&view, len, refs, &alias) else {
            continue;
        };
        edits.extend(reads);
        let initial = if tracked {
            " = c_invalidDialogControlId"
        } else {
            ""
        };
        edits.extend([
            (slot, slot, format!(" int {field}{initial};")),
            (*local, *local, format!("int {alias};\n    ")),
            (
                *after,
                *after,
                format!("\n    {field} = DialogControlLastCreated();"),
            ),
            (*start, *start, format!("{alias} = {field};\n    ")),
        ]);
        if tracked && function.ends_with("_Func") {
            claims.insert(field, (owner.clone(), function.clone(), alias, refs.len()));
        }
    }
    // Multiple members can have the same struct root. Preserve the schema's
    // lexical order for declarations inserted at the same offset.
    edits.sort_unstable();
    Ok((patch(source, edits)?, claims))
}

pub fn committed(
    mut claims: Claims,
    waits: &HashMap<String, Vec<String>>,
    shared: &Names,
    children: &Children,
    builders: &HashMap<String, String>,
) -> Claims {
    claims.retain(|field, (owner, callback, alias, count)| {
        let Some((parent, body)) = children.get(field) else {
            return false;
        };
        let Some(host) = builders.get(owner) else {
            return false;
        };
        *count > 0
            && parent == owner
            && waits
                .get(field)
                .is_some_and(|calls| matches!(calls.as_slice(),[call] if call==callback))
            && ![
                root(owner),
                field.as_str(),
                callback.as_str(),
                alias.as_str(),
            ]
            .iter()
            .any(|s| shared.contains(*s))
            && [body, host].iter().all(|text| {
                [
                    field.as_str(),
                    "libNtve_gf_CreateDialogItemLabel(",
                    "libNtve_gf_SetDialogItemStyle(",
                ]
                .iter()
                .all(|needle| text.matches(needle).count() == 1)
            })
    });
    claims
}

#[cfg(test)]
mod tests {
    use super::*;
    fn site(source: &str) -> Site {
        let at = |s: &str| source[..source.find(s).unwrap()].chars().count();
        Site {
            function: "Story_Func".into(),
            owner: "parent".into(),
            positions: vec![
                at("bool Story"),
                at("int y;"),
                at("Create();") + 9,
                at("while"),
                at("DialogControlLastCreated"),
            ],
        }
    }
    const CODE:&str="// 🚀\nint parent;\nbool Story_Func(){int y; Create(); while(y){Move(DialogControlLastCreated()); Wait(1,1);} }";

    #[test]
    fn only_a_unique_owner_can_capture_the_control() {
        let (text, claims) = publish(CODE, &[], vec![site(CODE)], true).unwrap();
        assert_eq!(claims.len(), 1);
        assert!(text.contains("Move(lv_umsScroll50_"));
        assert_eq!(text.matches("DialogControlLastCreated").count(), 1);
        assert_eq!(
            publish(CODE, &[text], vec![site(CODE)], true).unwrap().0,
            CODE
        );
        assert_eq!(
            publish(CODE, &[], vec![site(CODE), site(CODE)], true)
                .unwrap()
                .0,
            CODE
        );
        let mut wrong = site(CODE);
        *wrong.positions.last_mut().unwrap() += 1;
        assert_eq!(publish(CODE, &[], vec![wrong], true).unwrap().0, CODE);
    }

    #[test]
    fn builder_and_wait_must_agree_on_the_same_field() {
        let (_, claims) = publish(CODE, &[], vec![site(CODE)], true).unwrap();
        let field = claims.keys().next().unwrap().clone();
        let body =
            format!("libNtve_gf_CreateDialogItemLabel();{field}=libNtve_gf_SetDialogItemStyle();");
        let children = Children::from([(field.clone(), ("parent".into(), body.clone()))]);
        let builders = HashMap::from([("parent".into(), body)]);
        let waits = HashMap::from([(field, vec!["Story_Func".into()])]);
        assert_eq!(
            committed(claims.clone(), &waits, &Names::new(), &children, &builders),
            claims
        );
        assert!(committed(
            claims.clone(),
            &waits,
            &Names::from(["parent".into()]),
            &children,
            &builders
        )
        .is_empty());
        assert!(committed(claims, &HashMap::new(), &Names::new(), &children, &builders).is_empty());
    }
}
