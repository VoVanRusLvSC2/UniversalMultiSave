//! Verify a complete vision transaction against the unpacked script. The
//! report supplies identities and extents. Only the shipped code can prove
//! that capture, preflight, commit and readback use the same inventory.
use super::{
    codec::{Codec, Entry, Recipes, Rule},
    hooks, Context,
};
use crate::packed::{delimiters, positions, tokens, Words};
use std::collections::{HashMap, HashSet};

mod components;
pub use components::{area_routes, cursor, table_writes};

fn number(text: &str) -> Result<usize, String> {
    text.parse::<usize>()
        .ok()
        .filter(|v| v.to_string() == text)
        .ok_or_else(|| format!("Invalid vision index {text}"))
}

fn entry(path: &str, layout: &str, sites: &str) -> Result<Entry, String> {
    let mut axes = vec![];
    if layout != "-" {
        for width in layout.split(',') {
            let n = number(width)?;
            if n == 0 {
                return Err(format!("Invalid vision grid size for {path}"));
            }
            axes.push((format!("i{}", axes.len()), n));
        }
    }
    // Paths feed the Galaxy emitter. Only member accesses and the original
    // canonical indices are allowed, even if an altered report and script agree.
    let mut axis = 0;
    for member in path.split('.') {
        let field = member.split('[').next().unwrap();
        let mut chars = field.chars();
        if !chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
            || !chars.all(|c| c == '_' || c.is_alphanumeric())
        {
            return Err(format!("Invalid vision field {path}"));
        }
        let mut suffix = &member[field.len()..];
        while !suffix.is_empty() {
            suffix = suffix
                .strip_prefix(&format!("[i{axis}]"))
                .ok_or_else(|| format!("Invalid vision axis for {path}"))?;
            axis += 1;
        }
    }
    if axis != axes.len() {
        return Err(format!("Incomplete vision grid {path}"));
    }
    Ok((path.into(), axes, number(sites)?))
}

#[derive(Default)]
struct Inventory {
    entries: Vec<Entry>,
    recipes: Recipes,
    timed: bool,
    table: bool,
}

fn single(rows: &[String], tag: &str) -> Result<bool, String> {
    let mut matches = rows
        .iter()
        .filter(|row| row.split_once('\t').is_some_and(|r| r.0 == tag));
    let found = matches.next().is_some();
    if matches.next().is_some() {
        return Err(format!("Duplicate {tag} proof"));
    }
    Ok(found)
}

impl Inventory {
    fn parse(rows: &[String]) -> Result<Self, String> {
        let mut grid = Self {
            table: single(rows, "VisionTable")?,
            timed: single(rows, "VisionDuration50")?,
            ..Default::default()
        };
        let mut names = HashSet::new();
        let mut claims = HashMap::new();
        let mut unused = HashSet::new();
        for row in rows {
            if !row.starts_with("Vision")
                && !row.starts_with("Supported\trevealer\t")
                && !row.starts_with("Unused\trevealer\t")
            {
                continue;
            }
            let parts = row.split('\t').collect::<Vec<_>>();
            let (path, recipe) = match parts.as_slice() {
                ["VisionGrid50", path, ordinal, layout, sites] => {
                    if number(ordinal)? != grid.entries.len() || !names.insert(*path) {
                        return Err(format!("Invalid vision grid {path}"));
                    }
                    grid.entries.push(entry(path, layout, sites)?);
                    continue;
                }
                ["VisionEmpty50", name] => (*name, Rule::Empty),
                ["VisionOwned50", name] => (*name, Rule::Owned),
                ["VisionEntire50", name] => (*name, Rule::Entire),
                ["VisionProvider50", name, recipe, id] => (
                    *name,
                    Rule::Adopted {
                        recipe: number(recipe)?,
                        id: number(id)?
                            .try_into()
                            .map_err(|_| "Invalid provider region")?,
                    },
                ),
                ["VisionRetired50", name, options] => {
                    let values = options
                        .split(',')
                        .map(number)
                        .collect::<Result<Vec<_>, _>>()?;
                    let rule = Rule::from_codes(values)?;
                    if !matches!(rule, Rule::Placed(_)) {
                        return Err("Invalid fixed vision recipe".into());
                    }
                    (*name, rule)
                }
                ["Supported", "revealer", path, reason, ..] => {
                    let kind = if reason.starts_with("Fixed region source.") {
                        "fixed"
                    } else if reason.starts_with("Owned vision source.") {
                        "owned"
                    } else if reason.starts_with("Named region source.") {
                        "named"
                    } else if reason.starts_with("Whole-map region source.") {
                        "entire"
                    } else if reason.starts_with("Verified empty vision field.") {
                        "empty"
                    } else {
                        continue;
                    };
                    if claims.insert(*path, kind).is_some() {
                        return Err(format!("Duplicate vision proof for {path}"));
                    }
                    continue;
                }
                ["Unused", "revealer", path, reason, ..]
                    if reason.starts_with("AST declaration only,") =>
                {
                    unused.insert(*path);
                    continue;
                }
                ["VisionGrid50" | "VisionOwned50" | "VisionEmpty50" | "VisionEntire50"
                | "VisionRetired50" | "VisionProvider50", ..] => {
                    return Err("Malformed vision inventory".into())
                }
                _ => continue,
            };
            if grid.recipes.insert(path.into(), recipe).is_some() {
                return Err(format!("Duplicate vision recipe for {path}"));
            }
        }
        if grid.recipes.keys().any(|key| !names.contains(key.as_str())) {
            return Err("Unbound vision recipe".into());
        }
        for (path, _, sites) in &grid.entries {
            let claim = claims.remove(path.as_str());
            let ok = match grid.recipes.get(path) {
                Some(Rule::Empty) => {
                    *sites == 0
                        && (claim == Some("empty")
                            || claim.is_none() && unused.contains(path.as_str()))
                }
                Some(Rule::Owned) => *sites > 0 && claim == Some("owned"),
                Some(Rule::Entire) => *sites > 0 && claim == Some("entire"),
                Some(Rule::Adopted { .. }) => *sites == 1 && claim == Some("fixed"),
                Some(Rule::Placed(_)) => *sites > 0 && claim == Some("fixed"),
                _ if *sites > 0 => claim == Some("named"),
                _ => claim.is_none(),
            };
            if !ok {
                return Err(format!("Mismatched vision proof for {path}"));
            }
        }
        if !claims.is_empty() {
            return Err("Missing vision grid inventory".into());
        }
        Ok(grid)
    }
}

fn once(words: Words, expected: &str) -> Result<bool, String> {
    let pattern = tokens(expected)?;
    Ok(!pattern.is_empty() && positions(words, &pattern).count() == 1)
}

const PHASES: [&str; 7] = [
    "UMS_AutoCheckFields",
    "UMS_AutoCapture",
    "UMS_AutoApply",
    "UMSR47_SaveVision",
    "UMSR47_LoadVision",
    "UMSR47_ValidateVision",
    "UMSR47_AbortVision",
];

pub fn transaction(words: Words, rows: &[String]) -> Result<bool, String> {
    transaction_with_includes(words, rows, std::iter::empty())
}

/// Scripts extracted into a local include own the revealer destructor, while
/// MapScript owns the journal. Both must ship, and neither may be duplicated.
pub fn transaction_with_includes<'a>(
    words: Words,
    rows: &[String],
    includes: impl IntoIterator<Item = &'a str>,
) -> Result<bool, String> {
    let declared = single(rows, "VisionPreflight50")?;
    if !declared && !words.iter().any(|name| PHASES[3..].contains(name)) {
        if rows.iter().any(|r| {
            r.starts_with("VisionGrid50\t")
                || r.starts_with("VisionCursor50\t")
                || r.starts_with("VisionDuration50\t")
        }) {
            return Err("Missing declared vision transaction".into());
        }
        return Ok(false);
    }
    let links = delimiters(words)?;
    let mut phases = HashMap::new();
    let mut calls = HashMap::new();
    for (i, pair) in words.windows(2).enumerate() {
        let name = pair[0];
        if pair[1] != "(" || !PHASES.contains(&name) {
            continue;
        }
        let brace = links[i + 1] + 1;
        if words.get(brace) == Some(&"{") {
            if phases
                .insert(name, &words[brace + 1..links[brace]])
                .is_some()
            {
                return Err(format!("Duplicate vision phase {name}"));
            }
        } else if i == 0 || !matches!(words[i - 1], "void" | "bool") {
            *calls.entry(name).or_insert(0usize) += 1;
        }
    }
    if !declared && !phases.keys().any(|name| PHASES[3..].contains(name)) {
        return Ok(false);
    }
    if !declared || phases.len() != PHASES.len() || !single(rows, "VisionCursor50")? {
        return Err("Incomplete vision transaction".into());
    }
    let inventory = Inventory::parse(rows)?;
    let gate = crate::templates::sections(galaxy!("TransferPhases"))["checkVision"];
    if !once(phases["UMS_AutoCheckFields"], gate)?
        || !once(phases["UMS_AutoCapture"], "UMSR47_SaveVision();")?
        || !once(phases["UMS_AutoApply"], "UMSR47_LoadVision();")?
        || calls.get("UMSR47_SaveVision") != Some(&1)
        || calls.get("UMSR47_LoadVision") != Some(&1)
    {
        return Err("Unbound or duplicate vision transaction".into());
    }
    if inventory.timed
        && !once(
            phases["UMS_AutoCapture"],
            "UMSR47_SaveVision();UMSR50_SaveDurations();",
        )?
    {
        return Err("Incomplete timed vision transaction".into());
    }
    if inventory.table
        && (!once(phases["UMS_AutoCapture"], "UMSR47_SaveTableSight();")?
            || !once(
                phases["UMS_AutoApply"],
                "UMSR47_LoadVision();UMSR47_LoadTableSight();",
            )?)
    {
        return Err("Unbound shared vision table".into());
    }
    for (path, axes, _) in &inventory.entries {
        if let Some(Rule::Adopted { id, recipe }) = inventory.recipes.get(path) {
            let root = path
                .strip_suffix("[i0]")
                .ok_or("Missing provider player axis")?;
            let [(_, width)] = axes.as_slice() else {
                return Err("Missing provider width".into());
            };
            if !once(words, &super::adoption(root, &width.to_string(), *id))?
                || !once(
                    words,
                    &format!("if (recipe=={recipe}) {{ return RegionFromId({id}); }}"),
                )?
                || !once(
                    phases["UMS_AutoCapture"],
                    "UMSR47_ExternalVision(); UMSR47_SaveVision();",
                )?
                || !once(
                    phases["UMS_AutoApply"],
                    "UMSR47_ExternalVision(); UMSR47_LoadVision();",
                )?
            {
                return Err(format!("Incomplete provider vision binding for {path}"));
            }
        }
    }
    let codec = Codec::build(&inventory.entries, &inventory.recipes)?;
    if !codec.release.is_empty() {
        let cleanup = components::cleanup(true)?;
        retirement(words, includes, &cleanup)?;
    }
    // Require one contiguous transaction, including the readback and optional
    // scheduler. A reordered or injected statement cannot match the template.
    let context = Context {
        timed: inventory.timed,
        table: inventory.table,
        ..Default::default()
    };
    let mut state = context.state(&inventory.entries, codec);
    let mut linked = std::collections::BTreeSet::new();
    for path in rows
        .iter()
        .filter_map(|row| row.strip_prefix("VisionField54\t"))
    {
        if !linked.insert(path) {
            return Err(format!("Duplicate vision field {path}"));
        }
    }
    if !linked.is_empty()
        && linked != super::rectangles::candidates(rows.iter().map(String::as_str))
    {
        return Err("Incomplete vision field inventory".into());
    }
    super::rectangles::attach(&mut state, &linked)?;
    if !once(words, &state)? {
        return Err("Altered vision capture, preflight, commit or readback".into());
    }
    Ok(true)
}

fn retirement<'a>(
    words: Words,
    includes: impl IntoIterator<Item = &'a str>,
    cleanup: &str,
) -> Result<(), String> {
    let pattern = tokens(cleanup)?;
    let mut destructors = 0;
    let mut calls = 0;
    let mut observe = |terms: Words| {
        destructors += positions(terms, &pattern).count();
        calls += positions(terms, &["UMSR50_RememberRelease", "("]).count();
    };
    observe(words);
    for source in includes {
        if source.contains("UMSR50_RememberRelease") {
            observe(&tokens(source.trim_start_matches('\u{feff}'))?)
        }
    }
    if destructors != 1 || calls != 3 {
        return Err("Invalid vision retirement witness".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
