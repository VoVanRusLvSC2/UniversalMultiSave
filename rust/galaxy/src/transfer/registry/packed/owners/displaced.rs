//! Validate displaced buttons in the packed script, independently of the
//! compiler's edit plan. Source spelling is significant at token boundaries.
use super::super::{CHECK, PREP, RESET, SAVE};
use super::{
    key, lex,
    phases::{local, update_key},
    Inventory,
};
use crate::transfer::{owners::grid_key, pair_history::valid_axis, selectors::BUTTON};
use std::collections::{HashMap, HashSet};

const HANDOFF: &str = "UMSF48_Handoff";
const IO: &str = "UMSF48_DisplacedIO";
const RECORD: &str = "UMSF48_CheckDisplaced";
const LAYOUT: &str = "UMSF48_CheckPreviousLayout";

struct Family<'a> {
    path: &'a str,
    parent: &'a str,
    sites: usize,
}

fn families<'a>(
    rows: &'a [String],
    inventory: &Inventory,
) -> Result<HashMap<String, Family<'a>>, String> {
    let mut families = HashMap::new();
    for row in rows
        .iter()
        .filter_map(|row| row.strip_prefix("Displaced48\t"))
    {
        let fields = row.split('\t').collect::<Vec<_>>();
        let ["Control", path, parent, n] = fields.as_slice() else {
            return Err("Invalid displaced family".into());
        };
        let address = key(path, "Control");
        let bad = || format!("Bad displaced family {path}");
        let sites = n.parse::<usize>().map_err(|_| bad())?;
        if sites < 2
            || !n.bytes().all(|c| c.is_ascii_digit())
            || families.contains_key(&address)
            || !path.strip_suffix("[i0]").is_some_and(valid_axis)
            || !inventory
                .raw
                .get(&address)
                .is_some_and(|(child, host, kind)| {
                    child == path && host == parent && kind == BUTTON
                })
        {
            return Err(bad());
        }
        families.insert(
            address,
            Family {
                path,
                parent,
                sites,
            },
        );
    }
    Ok(families)
}

fn producer(words: &[&str], ends: &[usize], open: usize, owner: &str) -> Result<(), String> {
    let end = ends[open];
    let wrong = || format!("Wrong displaced button producer for {owner}");
    let expected = format!("{owner},");
    if !words[open + 1..end].starts_with(&lex(&expected)?) {
        return Err(wrong());
    }
    // Check arity without counting commas nested in string or function arguments.
    let mut count = 0;
    let mut pos = open + 1;
    let mut start = pos;
    while pos < end {
        if words[pos] == "," {
            if start == pos {
                return Err(wrong());
            }
            count += 1;
            start = pos + 1;
        }
        pos = ends[pos].max(pos) + 1;
    }
    if count != 8 || start >= end {
        return Err(wrong());
    }
    Ok(())
}

fn publications(
    words: &[&str],
    ends: &[usize],
    families: &mut HashMap<String, Family>,
) -> Result<(), String> {
    // Match the exact closing parenthesis immediately before each assignment.
    let mut producers = HashMap::new();
    for (i, pair) in words.windows(2).enumerate() {
        match pair {
            ["libNtve_gf_CreateDialogItemButton" | "UMSX_libNtve_gf_CreateDialogItemButton", "("] =>
            {
                producers.insert(ends[i + 1], i + 1);
            }
            [HANDOFF, "("] if i > 0 && words[i - 1] == "int" => continue,
            [HANDOFF, "("] => {
                let fail = "Unreported displaced control";
                let address = *words.get(i + 2).ok_or(fail)?;
                let f = families.get_mut(address).ok_or(fail)?;
                if i < 7 || words[i - 6] != ";" {
                    return Err(fail.into());
                }
                let axis = words[i - 3];
                let destination = f.path.replace("[i0]", &format!("[{axis}]"));
                let owner = f.parent.replace("[i0]", &format!("[{axis}]"));
                let open = producers
                    .get(&(i - 7))
                    .ok_or_else(|| format!("Wrong displaced button producer for {owner}"))?;
                producer(words, ends, *open, &owner)?;
                let expected = format!(
                    r#"{destination}={HANDOFF}({address}+"_"+IntToString({axis}),{destination},DialogControlLastCreated());"#
                );
                if !valid_axis(axis)
                    || words.get(i - 5..ends[i + 1] + 2) != Some(lex(&expected)?.as_slice())
                {
                    return Err(format!("Wrong displaced control assignment {destination}"));
                }
                f.sites = f
                    .sites
                    .checked_sub(1)
                    .ok_or("Repeated displaced control assignment")?;
            }
            _ => {}
        }
    }
    if families.values().any(|f| f.sites != 0) {
        return Err("Missing displaced control assignment".into());
    }
    Ok(())
}

fn routes(
    words: &[&str],
    ends: &[usize],
    families: &HashMap<String, Family>,
) -> Result<(), String> {
    let mut phases = HashSet::new();
    for (i, pair) in words.windows(2).enumerate() {
        let [phase @ (CHECK | PREP | RESET | SAVE), "("] = pair else {
            continue;
        };
        let begin = ends[i + 1] + 1;
        if words.get(begin) != Some(&"{") {
            continue;
        }
        if !phases.insert(*phase) {
            return Err(format!("Duplicate displaced phase {phase}"));
        }
        let body = words[begin + 1..ends[begin]]
            .iter()
            .map(|t| local(t))
            .collect::<Vec<_>>();
        let mut current = None;
        let mut seen = HashSet::new();
        for (j, &word) in body.iter().enumerate() {
            update_key(&body, j, &mut current);
            if !matches!(word, RECORD | IO | LAYOUT) {
                continue;
            }
            let fail = || format!("Unexpected displaced control route in {phase}");
            let key_at = current.ok_or_else(fail)?;
            let address = body[key_at];
            let f = families.get(address).ok_or_else(fail)?;
            let assignment = format!("k={};", grid_key(f.path)?);
            if !seen.insert(address)
                || key_at < 2
                || !body[key_at - 2..j].starts_with(&lex(&assignment)?)
            {
                return Err(fail());
            }
            let owner = f.parent;
            let (offset, code) = match *phase {
                PREP => (0, format!("{LAYOUT}(k);")),
                CHECK => (
                    3,
                    format!("if(!{RECORD}(k,{owner},{BUTTON},true)){{return false;}}"),
                ),
                _ => (
                    3,
                    format!(
                        "if(!{IO}(k,{owner},{BUTTON},{})){{return;}}",
                        *phase == SAVE
                    ),
                ),
            };
            if j < offset || !body[j - offset..].starts_with(&lex(&code)?) {
                return Err(format!("Wrong displaced control arguments in {phase}"));
            }
        }
        if seen.len() != families.len() {
            return Err(format!("Missing displaced control route in {phase}"));
        }
    }
    if phases.len() != 4 {
        return Err("Missing displaced control phase".into());
    }
    Ok(())
}

pub(super) fn verify(
    words: &[&str],
    ends: &[usize],
    rows: &[String],
    inventory: &Inventory,
) -> Result<(), String> {
    let mut plan = families(rows, inventory)?;
    if plan.is_empty() && !words.contains(&HANDOFF) {
        return Ok(());
    }
    publications(words, ends, &mut plan)?;
    if !plan.is_empty() {
        routes(words, ends, &plan)?;
    }
    Ok(())
}
