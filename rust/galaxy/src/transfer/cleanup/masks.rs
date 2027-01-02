//! Player-specific effects. Recognize the complete native signal helper,
//! including cleanup of both the temporary agent and the UI override.
use super::{
    factory, ident, tracked_index, Proof, Tree, Words, END, LAST, MASK_MODEL, MASK_POINT, SEND,
};
use crate::{keys::binding_key, packed::tokens};
use std::ops::Range;

pub(super) const OBSERVE: &str = galaxy!("AudiencePublish113");
const SET: &str = "UMSV113_Set";
const PRESENT: &str = "UMSV113_Present";
const RETIRE: &str = "UMSV113_Retire";
const TRANSFORM: &str = "UMSV113_Transform";
const PUBLISH: &str = "UMSV113_Publish";

pub(super) fn calls(w: Words) -> usize {
    w.iter()
        .filter(|&&v| {
            matches!(
                v,
                SET | PRESENT | RETIRE | TRANSFORM | PUBLISH | "UMSV113_Signal"
            )
        })
        .count()
}

fn helper(tree: &Tree, name: &str) -> Option<()> {
    let w = tree.w;
    let body = tokens(OBSERVE.split_once("int[2049]")?.0).ok()?;
    let mut defs = w.windows(2).enumerate().filter(|(i, p)| {
        *p == ["void", name]
            && w.get(i + 2) == Some(&"(")
            && w.get(tree.pairs[i + 2] + 1) == Some(&"{")
    });
    let (at, _) = defs.next()?;
    if defs.next().is_some() {
        return None;
    }
    let actual = w.get(at..at + body.len())?;
    let mut bindings = std::collections::BTreeMap::new();
    for (&a, &b) in body.iter().zip(actual) {
        if matches!(
            a,
            "UMSV113_Signal" | "viewers" | "value" | "show" | "agent" | "others"
        ) {
            if !ident(b) || bindings.insert(a, b).is_some_and(|prev| prev != b) {
                return None;
            }
        } else if a != b {
            return None;
        }
    }
    (bindings
        .values()
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        == 6)
        .then_some(())
}

fn audience(tree: &Tree, i: usize, end: usize) -> Option<usize> {
    let w = tree.w;
    if !matches!(w.get(end..end + 4)?, [",", "true" | "false", ")", ";"]) {
        return None;
    }
    let open = tree.pairs[end + 2];
    if open < 2 || !matches!(w[open - 2], "{" | "}" | ";") {
        return None;
    }
    match w.get(open + 1..i - 1)? {
        ["PlayerGroupActive", "(", ")"] | ["PlayerGroupAll", "(", ")"] => {}
        [v]
        | ["PlayerGroupSingle", "(", v, ")"]
        | ["PlayerGroupSingle", "(", "UnitGetOwner", "(", v, ")", ")"]
            if ident(v) => {}
        _ => return None,
    }
    Some(open - 1)
}

// Walk only the uninterrupted last-created cursor. An optional model swap
// is a single guarded setter, never a conditional constructor.
fn point(tree: &Tree, mut at: usize) -> Option<()> {
    let w = tree.w;
    if w[at - 1] == "}" {
        let open = tree.pairs[at - 1];
        let start = open.checked_sub(8)?;
        let ["if", "(", "(", model, "!=", "null", ")", ")", "{", SEND, "(", LAST, "(", ")", ",", "libNtve_gf_ModelSwap", "(", link, ",", variation, ")", ")", ";", "}"] =
            w.get(start..at)?
        else {
            return None;
        };
        if model != link || !ident(model) || !ident(variation) {
            return None;
        }
        at = start;
    }
    loop {
        if w.get(at.checked_sub(2)?..at)? != [")", ";"] {
            return None;
        }
        let open = tree.pairs[at - 2];
        if open < 2 || !matches!(w[open - 2], "{" | "}" | ";") {
            return None;
        }
        let args = w.get(open + 1..at - 2)?;
        if w[open - 1] == "UMSV47_libNtve_gf_CreateActorAtPoint" {
            return matches!(args,[asset,",","Point","(",x,",",y,")"] if (ident(asset)||asset.starts_with('"')) && ident(x) && ident(y)).then_some(());
        }
        let [LAST, "(", ")", ",", op, "(", values @ .., ")"] = args else {
            return None;
        };
        if w[open - 1] != SEND {
            return None;
        }
        match (*op, values) {
            ("libNtve_gf_SetFacing" | "libNtve_gf_SetHeight", [v]) if ident(v) => {}
            ("libNtve_gf_SetTintColor", [color, ",", hdr, ",", duration])
                if ident(color) && ident(hdr) && duration.parse::<f64>() == Ok(0.0) => {}
            ("libNtve_gf_SetScale", [x, ",", y, ",", z, ",", duration])
                if ident(x) && ident(y) && ident(z) && duration.parse::<f64>() == Ok(0.0) => {}
            _ => return None,
        }
        at = open - 1;
    }
}

fn exact(w: Words, at: usize, code: &str) -> Option<usize> {
    let parts = tokens(code).ok()?;
    let end = at + parts.len();
    (w.get(at..end)? == parts).then_some(end)
}

pub(super) fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    path.strip_suffix("[i0]")?;
    let w = tree.w;
    let mut uses = tree.uses(path, "actor", skip, tracked_index)?.into_iter();
    let mut edits = vec![];
    let mut releases = vec![];
    let mut explicit = 0;
    let mut writes = 0;
    let mut kind = None;
    let mut model_only = false;
    let mut helpers = std::collections::BTreeSet::new();
    let base = binding_key(path, "actor");
    while let Some((i, end)) = uses.next() {
        if i < 3 || end >= w.len() || w[end - 1] != "]" {
            return None;
        }
        let index = &w[tree.pairs[end - 1] + 1..end - 1];
        let cell = w[i..end].concat();
        let key = format!(r#""{base}"+"_"+IntToString({})"#, index.concat());
        if w[i - 1] == "," {
            let at = audience(tree, i, end)?;
            if helpers.insert(w[at]) {
                if tree.packed {
                    if w[at] != SET {
                        return None;
                    }
                } else {
                    helper(tree, w[at])?;
                }
            }
            edits.push((at..at + 1, SET.into()));
            continue;
        }
        if w[end] == "=" {
            if !matches!(index,[v] if ident(v)) || !matches!(w[i - 1], ";" | "}" | "{") {
                return None;
            }
            if tree.packed && w.get(end + 1) == Some(&END) {
                let (j, after) = uses.next()?;
                if j != end + 3
                    || w[end + 2] != "("
                    || w[j..after] != w[i..end]
                    || w.get(after..after + 4)? != [",", r#""Destroy Immediate""#, ")", ";"]
                {
                    return None;
                }
                releases.push((end + 1, cell));
                continue;
            }
            let (k, expected) = if factory(tree, i) == Some(5) {
                (MASK_MODEL, 5)
            } else {
                point(tree, i)?;
                (MASK_POINT, 1)
            };
            if kind.replace(k).is_some_and(|prev| prev != k) {
                return None;
            }
            let code = format!("{PUBLISH}({key},{cell},{LAST}(),{expected})");
            let next = if tree.packed {
                let j = exact(w, end + 1, &format!("{PUBLISH}({key},"))?;
                if uses.next()? != (j, j + end - i) {
                    return None;
                }
                exact(w, end + 1, &code)?
            } else {
                exact(w, end + 1, &format!("{LAST}()"))?
            };
            if w.get(next) != Some(&";") {
                return None;
            }
            edits.push((end + 1..next, code));
            writes += 1;
            continue;
        }
        if w[i - 1] != "(" {
            return None;
        }
        if (!tree.packed && matches!(w[end], "==" | "!=")) || (tree.packed && w[i - 2] == PRESENT) {
            model_only = true;
            let (start, next, eq) = if tree.packed {
                let next = exact(w, i - 2, &format!("{PRESENT}({cell},{key})"))?;
                if i < 3 || w[i - 3] != "(" || w.get(next) != Some(&"==") {
                    return None;
                }
                let eq = match *w.get(next + 1)? {
                    "true" => true,
                    "false" => false,
                    _ => return None,
                };
                (i - 2, next + 2, eq)
            } else {
                if w.get(end + 1) != Some(&"null") {
                    return None;
                }
                (i, end + 2, w[end] == "!=")
            };
            if w.get(next) != Some(&")") {
                return None;
            }
            edits.push((start..next, format!("{PRESENT}({cell},{key})=={eq}")));
            continue;
        }
        if !matches!(w[i - 3], ";" | "{" | "}") || w[end] != "," {
            return None;
        }
        let close = tree.pairs[i - 1];
        if w.get(close + 1) != Some(&";") {
            return None;
        }
        let args = w.get(end + 1..close)?;
        if matches!(args,["libNtve_gf_SetFacing"|"libNtve_gf_SetHeight","(",v,")"] if ident(v)||v.parse::<f64>().is_ok_and(f64::is_finite))
        {
            if w[i - 2] != if tree.packed { TRANSFORM } else { SEND } {
                return None;
            }
            model_only = true;
            edits.push((i - 2..i - 1, TRANSFORM.into()));
            continue;
        }
        let msg = *args.last()?;
        if !matches!(msg, r#""Destroy""# | r#""Destroy Immediate""#) {
            return None;
        }
        let code = format!("{RETIRE}({cell},{key},{msg})");
        if tree.packed {
            if exact(w, i - 2, &code)? != close + 1 {
                return None;
            }
        } else if w[i - 2] != SEND || args.len() != 1 {
            return None;
        }
        if msg == r#""Destroy Immediate""# {
            let next = close + 2;
            if w.get(next..next + end - i) != Some(&w[i..end])
                || w.get(next + end - i..next + end - i + 3) != Some(&["=", "null", ";"])
            {
                if tree.packed || !matches!(index,[v] if ident(v)) {
                    return None;
                }
                releases.push((i - 2, cell));
                continue;
            }
            if uses.next()? != (next, next + end - i) {
                return None;
            }
        }
        model_only = true;
        explicit += 1;
        edits.push((i - 2..close + 1, code));
    }
    let kind = kind?;
    if helpers.is_empty()
        || (model_only && kind != MASK_MODEL)
        || (!releases.is_empty() && kind != MASK_POINT)
        || explicit + releases.len() == 0
    {
        return None;
    }
    Some(Proof {
        kind,
        writes,
        explicit,
        publications: edits,
        releases,
        models: vec![],
        workers: vec![],
    })
}
