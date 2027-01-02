//! A model pool can hold two types of factory and lend a model to a
//! suspended worker. Only the pool owns destruction. On resume the worker
//! obtains the same slot instead of reconstructing another model.
use super::{ident, once, shared, Proof, Tree, LAST, SEND};
use crate::packed::tokens;
use std::ops::Range;

pub(super) const OBSERVE: &str = galaxy!("ModelPool115");
const PUBLISH: &str = "UMSV115_Publish";
const NOTIFY: &str = "UMSV115_Send";
const FACE: &str = "UMSV47_libNtve_gf_MakeModelFaceAngle";
const POINT: &str = "UMSV47_libNtve_gf_CreateModelAtPoint";
const ATTACH: &str = "UMSV47_libNtve_gf_AttachModelToUnit";

fn animation(msg: &str) -> bool {
    let Some(s) = msg.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else {
        return false;
    };
    s == "AnimGlobalLoopsStart"
        || matches!(s.split_once(' '),Some(("AnimBracketStart"|"AnimBracketStop"|"AnimSetTimeScale",arg)) if !arg.is_empty())
}

fn rotation(tree: &Tree, i: usize, end: usize) -> Option<()> {
    let w = tree.w;
    let name = w[i - 2];
    let close = tree.pairs[i - 1];
    if w[i - 1] != "(" || w.get(close + 1) != Some(&";") || !matches!(w[i - 3], "{" | "}" | ";") {
        return None;
    }
    let mut args = w.get(end..close)?;
    for _ in 0..3 {
        let [",", root, "[", idx, "]", ".", field, rest @ ..] = args else {
            return None;
        };
        if *root != w[i] || *idx != w[i + 2] || !ident(field) {
            return None;
        }
        args = rest;
    }
    if !args.is_empty() {
        return None;
    }
    let mut defs = w.windows(2).enumerate().filter(|(at, p)| {
        *p == ["void", name]
            && w.get(at + 2) == Some(&"(")
            && w.get(tree.pairs[at + 2] + 1) == Some(&"{")
    });
    let (at, _) = defs.next()?;
    if defs.next().is_some() {
        return None;
    }
    let open = tree.pairs[at + 2] + 1;
    let ["actor", value, ",", "fixed", _, ",", "fixed", _, ",", "fixed", _] =
        w.get(at + 3..open - 1)?
    else {
        return None;
    };
    let mut body = w.get(open + 1..tree.pairs[open])?;
    while let ["fixed", v, ";", rest @ ..] | [v, "=", "Sin" | "Cos", "(", _, ")", ";", rest @ ..] =
        body
    {
        if v == value || !ident(v) {
            return None;
        }
        body = rest;
    }
    let [SEND, "(", a, ",", "libNtve_gf_SetRotation", "(", expr @ .., ")", ")", ";"] = body else {
        return None;
    };
    (a == value
        && expr.iter().filter(|&&s| s == ",").count() == 5
        && expr.iter().enumerate().all(|(j, &s)| {
            s != *value
                && match s {
                    "(" => j == 0 || !ident(expr[j - 1]),
                    ")" | "*" | "+" | "-" | "," => true,
                    _ => ident(s) || s.parse::<f64>().is_ok_and(f64::is_finite),
                }
        }))
    .then_some(())
}

fn bounds(tree: &Tree, site: usize) -> Option<(usize, usize)> {
    (1..site).rev().find_map(|i| {
        if tree.w[i] == "{" && tree.pairs[i] > site && tree.w[i - 1] == ")" {
            let open = tree.pairs[i - 1];
            if open >= 2 && matches!(tree.w[open - 2], "void" | "bool") {
                return Some((i + 1, tree.pairs[i]));
            }
        }
        None
    })
}

fn borrower(
    tree: &Tree,
    site: usize,
    alias: usize,
    edits: &mut Vec<shared::Change>,
) -> Option<Option<shared::Worker>> {
    let w = tree.w;
    let name = w[alias];
    let (begin, limit) = bounds(tree, site)?;
    let body = &w[begin..limit];
    let worker = shared::function(tree, site);
    let mut allowed = vec![alias..alias + 6];
    let mut parks = 0;
    let mut span = |code: &str| -> Option<Range<usize>> {
        let r = once(body, code).ok()?;
        let r = begin + r.start..begin + r.end;
        allowed.push(r.clone());
        Some(r)
    };
    span(&format!("actor {name};"))?;
    if let Some((_, _, owner)) = worker {
        span(&format!("uwSlot=UMSW_Claim({owner});"))?;
        let load = span(&format!("{name}=uwDataactor1[uwSlot];"))?;
        if load.end > alias {
            return None;
        }
        span(&format!("{name}=null;"))?;
        if !tree.packed {
            let start = span("if (uwDataactor1Saved[uwSlot] &&")?.start;
            let open = tree.pairs[start + 1] + 1;
            let end = tree.pairs[open];
            let finish = span(&format!("{name}={LAST}();uwDataactor1[uwSlot]={name};"))?;
            let ["&&", point, "!=", "null", ")"] = w.get(start + 6..open)? else {
                return None;
            };
            if start < load.end
                || end >= alias
                || finish.end != end
                || w[open] != "{"
                || !ident(point)
            {
                return None;
            }
            // Only the generated reconstruction stub can be removed.
            let ["libNtve_gf_CreateModelAtPoint", "(", asset, ",", target, ")", ";"] =
                w.get(open + 1..open + 8)?
            else {
                return None;
            };
            if !ident(asset) || target != point {
                return None;
            }
            let mut j = open + 8;
            while j < finish.start {
                if !matches!(w.get(j..j+9)?,[SEND|FACE,"(",LAST,"(",")",",",v,")",";"] if ident(v))
                {
                    return None;
                }
                j += 9;
            }
            if j != finish.start
                || !w[load.end..alias]
                    .windows(7)
                    .any(|s| s == [POINT, "(", *asset, ",", *point, ")", ";"])
            {
                return None;
            }
            edits.push((start..end + 1, String::new()));
        }
    }
    for i in begin..limit {
        if w[i] != name
            && (worker.is_none() || !matches!(w[i], "uwDataactor1" | "uwDataactor1Saved"))
        {
            continue;
        }
        if allowed.iter().any(|r| r.contains(&i)) {
            continue;
        }
        if worker.is_some()
            && w.get(i..i + 5) == Some(&["uwDataactor1", "[", "uwSlot", "]", "="])
            && w.get(i + 6) == Some(&";")
        {
            if w[i + 5] == name && i > site {
                parks += 1;
                allowed.push(i..i + 7);
            } else if w[i + 5] != "null" {
                return None;
            }
            continue;
        }
        if i <= site
            || w[i] != name
            || w[i - 1] != "("
            || !matches!(w[i - 3], "{" | "}" | ";")
            || w[i - 2] != if tree.packed { NOTIFY } else { SEND }
            || !matches!(w.get(i+1..i+5)?,[",",msg,")",";"] if animation(msg))
        {
            return None;
        }
        edits.push((i - 2..i - 1, NOTIFY.into()));
    }
    if let Some((_, _, owner)) = worker {
        if parks == 0 {
            return None;
        }
        return Some(Some(shared::Worker {
            owner,
            changes: vec![],
            finish_refs: vec![],
        }));
    }
    Some(None)
}

fn recipe(
    tree: &Tree,
    site: usize,
    edits: &mut Vec<shared::Change>,
    workers: &mut Vec<shared::Worker>,
) -> Option<u8> {
    let w = tree.w;
    let mut at = site;
    let idx = w[site + 2];
    if at >= 8 && w[at - 8..at] == [idx, "=", "(", idx, "+", "1", ")", ";"] {
        at -= 8
    }
    if at >= 6 && w[at - 5..at] == ["=", LAST, "(", ")", ";"] {
        at -= 6;
        if !ident(w[at]) {
            return None;
        }
        if let Some(worker) = borrower(tree, site, at, edits)? {
            workers.push(worker)
        }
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
        if args.iter().enumerate().any(|(i, &s)| {
            matches!(s, "=" | ";" | "{" | "}" | "++" | "--")
                || (s == "("
                    && i > 0
                    && ident(args[i - 1])
                    && !matches!(
                        args[i - 1],
                        LAST | "Point"
                            | "RegionGetCenter"
                            | "CatalogFieldValueGet"
                            | "IntToString"
                            | "libNtve_gf_SetZ"
                            | "libNtve_gf_SetScale"
                    ))
        }) {
            return None;
        }
        match w[open - 1] {
            POINT if args.contains(&",") => return Some(2),
            ATTACH if matches!(args,[host,"[",player,"]",",",model,",",socket] if ident(host)&&ident(player)&&model.starts_with('"')&&socket.starts_with('"')) => {
                return Some(5)
            }
            SEND | FACE => {
                let [LAST, "(", ")", ",", msg @ ..] = args else {
                    return None;
                };
                at = open - 1;
                if let [v] = msg {
                    let value = if ident(v) {
                        let [id, "=", value, ";"] = w.get(at.checked_sub(4)?..at)? else {
                            return None;
                        };
                        if id != v {
                            return None;
                        }
                        at -= 4;
                        *value
                    } else {
                        *v
                    };
                    if w[open - 1] == FACE {
                        if !value.parse::<f64>().is_ok_and(f64::is_finite) {
                            return None;
                        }
                    } else if !value.starts_with("\"SetScale ")
                        && !value.starts_with("\"AnimSetTimeScale ")
                    {
                        return None;
                    }
                } else if w[open - 1] != SEND
                    || !matches!(
                        msg,
                        ["libNtve_gf_SetZ" | "libNtve_gf_SetScale", "(", .., ")"]
                            | [
                                "(",
                                "(",
                                "(",
                                r#""ModelSwap ""#,
                                "+",
                                "CatalogFieldValueGet",
                                ..,
                                ")"
                            ]
                    )
                {
                    return None;
                }
            }
            _ => return None,
        }
    }
}

pub(super) fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    let (root, member) = path.split_once("[i0].")?;
    if !ident(root) || !ident(member) {
        return None;
    }
    let w = tree.w;
    let mut uses = tree
        .uses(path, "actor", skip, |s| matches!(s,[v] if ident(v)))?
        .into_iter();
    let mut edits = vec![];
    let mut releases = vec![];
    let mut workers = vec![];
    let mut kinds = std::collections::BTreeSet::new();
    let mut writes = 0;
    while let Some((i, end)) = uses.next() {
        if i < 3 || end >= w.len() {
            return None;
        }
        let cell = w[i..end].concat();
        if w[i - 1] == "(" && w.get(end..end + 3) == Some(&["!=", "null", ")"]) {
            continue;
        }
        if w.get(end..end + 2) == Some(&["=", PUBLISH])
            || w.get(end..end + 5) == Some(&["=", LAST, "(", ")", ";"])
        {
            let kind = recipe(tree, i, &mut edits, &mut workers)?;
            let code = format!("{PUBLISH}({cell},{LAST}(),{kind})");
            let next = if tree.packed {
                let expr = tokens(&code).ok()?;
                let next = end + 1 + expr.len();
                if w.get(end + 1..next)? != expr
                    || w.get(next) != Some(&";")
                    || uses.next()? != (end + 3, end + 3 + end - i)
                {
                    return None;
                }
                next
            } else {
                if w.get(end..end + 5)? != ["=", LAST, "(", ")", ";"] {
                    return None;
                }
                end + 4
            };
            edits.push((end + 1..next, code));
            kinds.insert(kind);
            writes += 1;
            continue;
        }
        let (call, after) = if tree.packed
            && w.get(end..end + 3) == Some(&["=", shared::DETACH, "("])
        {
            let (j, after) = uses.next()?;
            if !matches!(w[i - 1], "{" | "}" | ";") || j != end + 3 || w[j..after] != w[i..end] {
                return None;
            }
            (end + 1, after)
        } else if !tree.packed && w[i - 2..i] == [SEND, "("] && matches!(w[i - 3], "{" | "}" | ";")
        {
            (i - 2, end)
        } else {
            rotation(tree, i, end)?;
            continue;
        };
        if w.get(after..after + 4)? != [",", r#""Destroy Immediate""#, ")", ";"] {
            return None;
        }
        let (j, clear) = uses.next()?;
        if j != after + 4
            || w[j..clear] != w[i..end]
            || w.get(clear..clear + 3)? != ["=", "null", ";"]
        {
            return None;
        }
        releases.push((call, cell));
    }
    if releases.is_empty() || workers.is_empty() || kinds.len() != 2 {
        return None;
    }
    Some(Proof {
        kind: super::POOL,
        writes,
        explicit: 0,
        publications: edits,
        releases,
        models: vec![],
        workers,
    })
}
