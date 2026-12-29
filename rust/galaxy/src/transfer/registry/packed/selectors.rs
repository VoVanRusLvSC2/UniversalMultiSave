//! Require the same selector codec on each of the three transfer paths.
//! The phase-2 call is meaningful only after the parent layout is committed.
use super::{
    calls::{endpoints, lex},
    workers::Bodies,
    CHECK, PREP, SAVE,
};
use crate::{
    keys::binding_key,
    transfer::{selectors, Names},
};
use std::collections::HashSet;

pub fn verify(words: &[&str], rows: &[String], owners: &Names) -> Result<(), String> {
    let mut claims = HashSet::new();
    let mut clicks = HashSet::new();
    let mut plans = Vec::new();
    let mut paths = HashSet::new();
    for row in rows {
        if let Some((path, description)) = row
            .strip_prefix("Supported\tControl\t")
            .and_then(|r| r.split_once('\t'))
        {
            if description.starts_with("Click selector.") {
                claims.insert(path);
            }
        } else if let Some(rest) = row.strip_prefix("SelectorClick49\t") {
            let fields: Vec<_> = rest.split('\t').collect();
            let ["Control", path, handle, callback, expr, count] = fields.as_slice() else {
                return Err("Invalid selector listener".into());
            };
            if handle.is_empty()
                || callback.is_empty()
                || selectors::shape(path) != selectors::shape(expr)
                || count.parse::<usize>().unwrap_or_default() == 0
            {
                return Err(format!("Invalid selector listener {path}"));
            }
            clicks.insert(*path);
        } else if let Some(rest) = row.strip_prefix("SelectorArray49\t") {
            let fields: Vec<_> = rest.split('\t').collect();
            let &["Control", path, choices, sizes] = fields.as_slice() else {
                return Err("Malformed selector plan".into());
            };
            if !paths.insert(path) {
                return Err(format!("Repeated selector {path}"));
            }
            plans.push((path, choices, sizes));
        }
    }
    if claims != clicks || claims != paths {
        return Err("Incomplete selector proof".into());
    }
    if plans.is_empty() {
        if words.iter().any(|w| w.starts_with("UMSF49_SelectorA")) {
            return Err("Unreported selector implementation".into());
        }
        return Ok(());
    }
    let index = Bodies::new(words, &endpoints(words)?);
    let mut functions = Names::new();
    for (path, choices, sizes) in plans {
        let targets: Vec<_> = choices.split(',').map(str::to_owned).collect();
        if targets.iter().any(|t| !owners.contains(t)) {
            return Err(format!("Unknown selector target for {path}"));
        }
        let dims = sizes
            .split(',')
            .enumerate()
            .map(|(i, n)| (format!("i{i}"), n.to_owned()))
            .collect();
        let id = binding_key(path, "Control");
        let body = selectors::recipe(path, &dims, &targets)?;
        let expected = lex(&body)?;
        let cell = format!("UMSF49_Cell{id}");
        let callback = format!("UMSF49_Selector{id}");
        index.get(&cell)?;
        index.get(&callback)?;
        let mut starts = words
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| *pair == ["bool", &cell]);
        if !starts
            .next()
            .is_some_and(|(i, _)| words[i..].starts_with(&expected))
            || starts.next().is_some()
        {
            return Err(format!("Changed selector body {cell}"));
        }
        functions.insert(callback);
    }
    for (phase, num, ret) in [
        (SAVE, "0", "return;"),
        (CHECK, "1", "return false;"),
        (PREP, "2", "return false;"),
    ] {
        let body = index.get(phase)?;
        let mut pending = functions.clone();
        let mut drained = false;
        for (j, &word) in body.iter().enumerate() {
            if body[j..].starts_with(&["UMSX_EndLayout", "(", ")", ";"]) {
                drained = true;
            }
            if !word.starts_with("UMSF49_Selector") {
                continue;
            }
            let check = format!("if(!{word}({num})){{{ret}}}");
            if !pending.remove(word)
                || phase == PREP && !drained
                || j < 3
                || !body[j - 3..].starts_with(&lex(&check)?)
            {
                return Err(format!("Wrong selector phase {phase}"));
            }
        }
        if !pending.is_empty() {
            return Err(format!("Missing selector implementation in {phase}"));
        }
    }
    Ok(())
}
