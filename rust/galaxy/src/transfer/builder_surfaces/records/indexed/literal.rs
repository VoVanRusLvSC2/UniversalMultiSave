//! Fixed-index publications inside an uninterrupted dialog constructor.
//! Preserve the order of allocations separately from the array indices.
//! Unwritten cells are verified vacant and never receive synthetic controls.
use super::super::lists::StaticList;
use super::{address, binding_key, kind, normal, scalar, unguard, Roster};
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

impl super::Index<'_> {
    // The editor lowers a repeated visibility/fade effect into a worker
    // loop. Match its entire body, so a branch, a yield or an increment
    // inside it cannot expose a hole in a partially occupied array.
    pub(super) fn bounded_effect(&self, at: usize, base: &str, roster: &Roster) -> Option<()> {
        let (lo, hi, name) = self.owner(at)?;
        if !name.starts_with("UMSW_Run") {
            return None;
        }
        let w = &self.words;
        let start = lo + w[lo..at].iter().rposition(|t| *t == "for")?;
        let [.., "if", "(", "uwPc", "==", "0", ")", "{", var, "=", low, ";", "}", "if", "(", "uwPc", "==", "0", "||", "false", ")", "{"] =
            &w[lo..start]
        else {
            return None;
        };
        let ["for", "(", ";", "false", "||", "(", "uwPc", "==", "0", "&&", "(", test, "<=", limit, ")", ")", ";", step, "+", "=", "1", ")", "{", "if", "(", "uwPc", "==", "0", ")", "{", rest @ ..] =
            &w[start..hi]
        else {
            return None;
        };
        if var != test || var != step || w.get(at + 4) != Some(var) {
            return None;
        }
        let mut constants = w[lo..start]
            .windows(6)
            .filter(|v| v.starts_with(&["const", "int", limit, "="]) && v[5] == ";");
        let high = scalar(constants.next()?[4])?;
        let low = scalar(low)?;
        if constants.next().is_some()
            || high >= 64
            || low > high
            || w[lo..start]
                .windows(3)
                .filter(|v| *v == ["int", var, ";"])
                .count()
                != 1
            || !(low..=high).all(|n| roster.cells.iter().any(|c| c.0 == format!("{base}[{n}]")))
        {
            return None;
        }
        let mut body = rest;
        while let [op, "(", root, ".", field, "[", axis, "]", ",", "PlayerGroupAll", "(", ")", ",", args @ ..] =
            body
        {
            if axis != var || !roster.fields.contains_key(&format!("{root}.{field}[i0]")) {
                return None;
            }
            body = match (normal(op), args) {
                ("DialogControlSetVisible", ["false", ")", ";", tail @ ..]) => tail,
                ("DialogControlFadeTransparency", [duration, ",", alpha, ")", ";", tail @ ..])
                    if [duration, alpha]
                        .iter()
                        .all(|n| n.parse::<f64>().is_ok_and(f64::is_finite)) =>
                {
                    tail
                }
                _ => return None,
            };
        }
        (body.starts_with(&["}", "}", "}"]) && at < hi - body.len()).then_some(())
    }
}

fn setup(mut prefix: &[&str]) -> Option<()> {
    let mut locals = HashSet::new();
    while !prefix.is_empty() {
        let n = prefix.iter().position(|&w| w == ";")?;
        match &prefix[..n] {
            ["int", name] if locals.insert(*name) => (),
            ["const", "int", _, "=", n] if scalar(n).is_some() => (),
            [name, "=", n] | [name, "=", "-", n]
                if locals.contains(name) && scalar(n).is_some() =>
            {
                ()
            }
            _ => return None,
        }
        prefix = &prefix[n + 1..];
    }
    Some(())
}

fn literals(args: &[&str]) -> bool {
    args.iter().enumerate().all(|(i, &t)| {
        let invoked = args.get(i + 1) == Some(&"(");
        if matches!(
            t,
            "PlayerGroupAll" | "StringToText" | "StringExternal" | "Color" | "ColorWithAlpha"
        ) {
            return invoked;
        }
        !invoked
            && (matches!(t, "," | "(" | ")" | "-" | "true" | "false")
                || t.starts_with('"')
                || t.starts_with("c_trigger")
                || t.starts_with("c_anchor")
                || t.parse::<f64>().is_ok_and(f64::is_finite))
    })
}

pub(super) fn matched(
    parent: &str,
    body: &[&str],
    worker: &[&str],
    published: bool,
    list_for: impl Fn(&str, &str) -> Option<StaticList>,
) -> Option<(Range<usize>, Roster)> {
    let w = unguard(body)?;
    let start = w.iter().position(|&s| s == "DialogCreate")?;
    setup(&w[..start])?;
    let code = &w[start..];
    let mut pos = 0;
    let mut publication = None;
    let mut pending = None;
    let mut list = None;
    let mut roster = Roster {
        cells: vec![],
        fields: BTreeMap::new(),
    };
    let mut claimed = HashSet::new();
    while pos < code.len() {
        let end = pos + code[pos..].iter().position(|&s| s == ";")?;
        let stmt = &code[pos..end];
        match stmt {
            ["DialogControlCreate", "(", "DialogLastCreated", "(", ")", ",", ty, ")"]
                if publication.is_some() && pending.is_none() && !roster.cells.is_empty() =>
            {
                // The scalar list is the final child. Its constructor only
                // replays layout. The worker must append its exact roster.
                let ["DialogControlSetPosition", "(", "DialogControlLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", anchor, ",", x, ",", y, ")", ";", "DialogControlSetSize", "(", "DialogControlLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", width, ",", height, ")", ";", root, ".", field, "=", "DialogControlLastCreated", "(", ")", ";"] =
                    &code[end + 1..]
                else {
                    return None;
                };
                if !anchor.starts_with("c_anchor")
                    || [x, y, width, height].iter().any(|n| scalar(n).is_none())
                {
                    return None;
                }
                let name = format!("{root}.{field}");
                list = Some(list_for(&name, ty)?);
                let (path, key) = address(&name);
                if path == parent || roster.fields.insert(path, 1).is_some() {
                    return None;
                }
                roster.cells.push((name, ty.to_string(), key));
                break;
            }
            [op, "(", root, ".", field, ",", args @ .., ")"]
                if publication.is_some()
                    && pending.is_none()
                    && format!("{root}.{field}") == parent
                    && literals(args) =>
            {
                pending = Some(kind(op)?.to_owned());
            }
            ["DialogCreate", "(", width, ",", height, ",", anchor, ",", x, ",", y, ",", "true" | "false", ")"]
                if pos == 0
                    && [width, height, x, y].iter().all(|v| scalar(v).is_some())
                    && anchor.starts_with("c_anchor") =>
            {
                ()
            }
            [root, ".", field, "=", "DialogLastCreated", "(", ")"]
                if format!("{root}.{field}") == parent
                    && publication.is_none()
                    && pending.is_none() =>
            {
                publication = Some(pos + 4);
            }
            [root, ".", field, "[", slot, "]", "=", "DialogControlLastCreated", "(", ")"] => {
                let idx = scalar(slot)?;
                let name = format!("{root}.{field}[{idx}]");
                if idx >= 64 || !claimed.insert(name.clone()) {
                    return None;
                }
                let (path, key) = address(&name);
                let width = roster.fields.entry(path).or_default();
                *width = (*width).max(idx + 1);
                roster.cells.push((name, pending.take()?, key));
            }
            [op, "(", cursor, "(", ")", ",", args @ .., ")"] if literals(args) => {
                if let Some(ty) = kind(op) {
                    if *cursor != "DialogLastCreated" || publication.is_none() || pending.is_some()
                    {
                        return None;
                    }
                    pending = Some(ty.to_owned());
                } else if matches!(*op, "DialogSetImageVisible" | "DialogSetVisible") {
                    if *cursor != "DialogLastCreated" || pending.is_some() {
                        return None;
                    }
                } else if matches!(
                    *op,
                    "libNtve_gf_SetDialogItemStyle"
                        | "libNtve_gf_SetDialogItemColor"
                        | "libNtve_gf_SetDialogItemImage"
                        | "DialogControlFadeTransparency"
                ) {
                    if *cursor != "DialogControlLastCreated"
                        || pending.is_none() && roster.cells.is_empty()
                    {
                        return None;
                    }
                } else {
                    return None;
                }
            }
            _ => return None,
        }
        pos = end + 1;
    }
    if pending.is_some() || roster.cells.is_empty() || roster.cells.len() > 64 {
        return None;
    }
    let at = publication?;
    let key = format!("\"{}\"", binding_key(parent, "Dialog"));
    let mut pattern = code.to_vec();
    if published {
        let (root, field) = parent.split_once('.')?;
        pattern.splice(
            at..at + 3,
            [
                "UMSF50_Publish",
                "(",
                &key,
                ",",
                root,
                ".",
                field,
                ",",
                "DialogLastCreated",
                "(",
                ")",
                ")",
            ],
        );
    }
    let source = worker.iter().map(|w| normal(w)).collect::<Vec<_>>();
    let mut sites = source
        .windows(pattern.len())
        .enumerate()
        .filter(|(_, part)| *part == pattern);
    let at = sites.next()?.0;
    let mut end = at + pattern.len();
    if let Some(plan) = &list {
        end = plan.end(worker, end)?;
    }
    if sites.next().is_some()
        || at > 0 && !matches!(source[at - 1], ";" | "{" | "}")
        || list.is_none()
            && source[end..]
                .iter()
                .any(|&s| matches!(s, "DialogLastCreated" | "DialogControlLastCreated"))
    {
        return None;
    }
    if list.is_some() {
        let mut window = false;
        let mut control = false;
        for &op in &source[end..] {
            match op {
                "DialogCreate" => window = true,
                "DialogControlCreate" if window => control = true,
                "DialogLastCreated" if !window => return None,
                "DialogControlLastCreated" if !control => return None,
                _ => {}
            }
        }
    }
    Some((at..end, roster))
}
