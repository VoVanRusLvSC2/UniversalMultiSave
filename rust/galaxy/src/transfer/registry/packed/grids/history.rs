//! Match each history entry to an adjacent constructor and assignment in
//! the reported callback. Earlier publications are tracked per concrete cell.
use super::{lex, rows_of, template, Check, Paths, HISTORY};
use crate::{
    packed::Words,
    transfer::{
        grids::{prefix, Sites, IN_PANEL, PANEL},
        selectors::BUTTON,
    },
};
use std::collections::{BTreeMap, HashMap, HashSet};
const CLAIM: &str = "UMSF50_GridClaim";
const CREATE: &str = "DialogControlCreate";
const BUTTON_MAKER: &str = "libNtve_gf_CreateDialogItemButton";

#[derive(Hash, Eq, PartialEq)]
struct Expected<'a> {
    path: &'a str,
    target: &'a str,
    owner: &'a str,
    panel: Option<&'a str>,
    code: String,
}

pub(super) fn verify(
    words: Words,
    ends: &[usize],
    rows: &[String],
    records: &[[&str; 4]],
    kinds: &BTreeMap<&str, &str>,
) -> Check<Paths> {
    let publications = rows_of::<5>(rows, "GridPublication50")?;
    let calls = words.iter().filter(|w| **w == CLAIM).count();
    if publications.is_empty() {
        if calls != 0 || words.contains(&HISTORY) {
            return Err("Unreported startup grid history".into());
        }
        return Ok(Paths::new());
    }
    if calls != publications.len() + 2 || !template(words, galaxy!("GridHistory50"))? {
        return Err("Invalid grid history helper or publication count".into());
    }
    let paths = publications
        .iter()
        .map(|r| r[0].to_owned())
        .collect::<Paths>();
    let mut declared = HashMap::new();
    for [_, path, _, meta] in records {
        if !paths.contains(*path) {
            continue;
        }
        let (sites, _): (Sites, Vec<String>) =
            serde_json::from_str(meta).map_err(|_| format!("Invalid grid declarations {path}"))?;
        for [callback, _, op] in sites {
            *declared.entry((*path, callback, op)).or_insert(0usize) += 1;
        }
    }
    let mut expected = HashMap::new();
    for [path, func, target, owner, panel] in publications {
        let panel = (panel != "-").then_some(panel);
        if !kinds.contains_key(path)
            || panel.is_some_and(|p| !paths.contains(p) || kinds.get(p) != Some(&PANEL))
        {
            return Err(format!("Unbound grid history {path}"));
        }
        let expr = prefix(path, target, owner, panel)
            .ok_or_else(|| format!("Invalid grid receipt {target}"))?;
        let code = format!("{target}={expr}DialogControlLastCreated());");
        let entry = Expected {
            path,
            target,
            owner,
            panel,
            code,
        };
        *expected
            .entry(func)
            .or_insert_with(HashMap::new)
            .entry(entry)
            .or_insert(0usize) += 1;
    }
    let mut seen = HashSet::new();
    for (i, pair) in words.windows(2).enumerate() {
        if pair[1] != "(" {
            continue;
        }
        let Some(pending) = expected.get_mut(pair[0]) else {
            continue;
        };
        let begin = ends[i + 1] + 1;
        if words.get(begin) != Some(&"{") {
            continue;
        }
        if !seen.insert(pair[0]) {
            return Err("Duplicate grid publisher".into());
        }
        let mut published = HashSet::new();
        let mut preceding = None;
        for pos in begin + 1..ends[begin] {
            if words[pos] == "(" && words.get(ends[pos] + 1) == Some(&";") {
                preceding = Some(pos);
            }
            if words[pos] != CLAIM {
                continue;
            }
            let open = preceding
                .take()
                .filter(|&p| ends[p] + 2 < pos)
                .ok_or("Missing grid constructor")?;
            if words.get(pos + 1) != Some(&"(") {
                return Err("Missing grid receipt arguments".into());
            }
            let actual = words
                .get(ends[open] + 2..ends[pos + 1] + 2)
                .ok_or("Incomplete grid assignment")?;
            let mut found = false;
            for (entry, remaining) in pending.iter_mut() {
                if *remaining == 0 || actual != lex(&entry.code)? {
                    continue;
                }
                let owner = entry.owner;
                let path = entry.path;
                let maker = words[open - 1]
                    .strip_prefix("UMSX_")
                    .unwrap_or(words[open - 1]);
                let kind = kinds[path];
                let valid = match (maker, entry.panel) {
                    (BUTTON_MAKER, None) if kind == BUTTON => {
                        super::super::calls::button_args(words, ends, open, owner)?
                    }
                    (CREATE, None) | (IN_PANEL, Some(_)) => {
                        words[open + 1..ends[open]] == lex(&format!("{owner},{kind}"))?
                    }
                    _ => false,
                };
                if !valid
                    || entry
                        .panel
                        .is_some_and(|p| !published.contains(&(p, owner)))
                {
                    return Err(format!("Changed grid constructor {path}"));
                }
                let count = declared
                    .get_mut(&(path, pair[0].to_string(), maker.to_string()))
                    .ok_or_else(|| format!("Undeclared grid constructor {path}"))?;
                *count = count.checked_sub(1).ok_or("Repeated grid publication")?;
                *remaining -= 1;
                published.insert((path, entry.target));
                found = true;
                break;
            }
            if !found {
                return Err("Changed grid publication target".into());
            }
        }
    }
    if expected.values().any(|e| e.values().any(|n| *n != 0)) || declared.values().any(|n| *n != 0)
    {
        return Err("Incomplete grid publications".into());
    }
    Ok(paths)
}
