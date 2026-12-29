//! A click routed by a loop must still assign inside both the original loop
//! and its matching if arm. Seeing the same variable names is insufficient.
use super::{
    dispatch::{positions, tokens, Words},
    packed::{Route, Script},
};
use crate::packed::delimiters;
use std::collections::HashSet;

fn locate(w: Words, path: &str, expr: &str) -> Result<usize, String> {
    let part = tokens(expr)?;
    let mut hits = positions(w, &part);
    hits.next()
        .filter(|_| hits.next().is_none())
        .ok_or_else(|| format!("Changed click selection for {path}: {expr}"))
}

fn nested(w: Words, ends: &[usize], keyword: &str, test: usize, action: usize) -> Option<usize> {
    (0..test)
        .rev()
        .filter(|&i| w[i] == keyword && w.get(i + 1) == Some(&"("))
        .find_map(|i| {
            let end = ends[i + 1];
            (i + 1 < test
                && test < end
                && w.get(end + 1) == Some(&"{")
                && end + 1 < action
                && action < ends[end + 1])
                .then_some(end)
        })
}

pub(super) fn verify(row: Words, expected: &[Route], script: &Script) -> Result<(), String> {
    let [_, kind, path, owner, f, axis, dest, first, last, op, bound] = row else {
        return Err("Invalid click selection".into());
    };
    let field = path
        .strip_suffix("[i0]")
        .ok_or("Missing click selection axis")?;
    let number = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("Invalid click selection index for {path}"))
    };
    let (low, high) = (number(first)?, number(last)?);
    let literals: HashSet<_> = expected
        .iter()
        .filter(|route| route.path == *path && route.owner == *owner && route.function == *f)
        .map(|r| r.target)
        .collect();
    if *kind != "Control"
        || high < low
        || high - low >= literals.len()
        || !matches!(*op, "<" | "<=")
        || !(low..=high).all(|n| literals.contains(format!("{field}[{n}]").as_str()))
    {
        return Err(format!("Uncovered click selection for {path}"));
    }
    let callback = script.body(f)?;
    let mut calls = callback
        .iter()
        .filter(|name| script.workers.contains_key(**name));
    let name = calls.next();
    if calls.next().is_some() {
        return Err(format!("Ambiguous click worker for {path}"));
    }
    let body = name.map_or(callback, |n| script.workers[n]);
    let resumed = name.is_some_and(|n| n.starts_with("UMSW_Run"));
    let cursor = if resumed {
        "uwEventDialogControl"
    } else {
        "EventDialogControl()"
    };
    let find = |s: &str| locate(body, path, s);
    let limit = high
        .checked_add(usize::from(*op == "<"))
        .ok_or("Click selection limit overflow")?
        .to_string();
    if *bound != limit {
        find(&format!("const int {bound}={limit};"))?;
    }
    let start = find(&format!("{axis}={first};"))?;
    let check = find(&format!("{axis}{op}{bound}"))?;
    let increment = format!("{axis}+=1");
    let step = find(&format!("{increment})"))?;
    let compare = find(&format!("{cursor}=={field}[{axis}]"))?;
    let assign = find(&format!("{dest}={axis};"))?;
    if resumed && find("uwEventDialogControl=EventDialogControl();")? >= compare {
        return Err(format!("Late event capture for {path}"));
    }
    let ends = delimiters(body)?;
    if !(start < check
        && check < step
        && step < compare
        && compare < assign
        && nested(body, &ends, "for", check, assign) == Some(step + tokens(&increment)?.len())
        && nested(body, &ends, "if", compare, assign).is_some())
    {
        return Err(format!("Reordered click selection for {path}"));
    }
    Ok(())
}
