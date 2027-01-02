//! Validate the report as a relational inventory before reading the executable
//! phases. A key, its creator and its parent must identify the same field.
use super::{
    calls::{endpoints, lex},
    key,
};
use crate::{
    keys::binding_key,
    transfer::{cells, Names, Routes},
};
use std::collections::{HashMap, HashSet};
pub mod branches;
mod choices;
mod displaced;
#[cfg(test)]
mod persistent_tests;
pub(super) mod phases;
pub mod roots;
mod slots;
pub mod startup;
pub use phases::verify_cursor;

type Pair = (String, String);
type Native = (String, String, String);
#[derive(Default)]
pub struct Inventory {
    pub roots: HashMap<String, usize>,
    pub raw: HashMap<String, Native>,
    pub split: Routes,
    pub guarded: Routes,
    pub count: usize,
    pub active: bool,
    edges: HashMap<String, Pair>,
    choices: Routes,
    claims: HashMap<String, Pair>,
    factories: HashMap<String, Vec<String>>,
    eager: Names,
    pages: Names,
    persistent: HashMap<String, String>,
    relative: Routes,
    startup: bool,
    readback: bool,
    slots: Vec<Native>,
}

fn signature(name: &str) -> String {
    let mut result = String::new();
    let mut rest = name;
    while let Some((head, tail)) = rest.split_once('[') {
        let Some((axis, end)) = tail.split_once(']') else {
            break;
        };
        result.push_str(head);
        if !axis.is_empty() && axis.chars().all(|c| c == '_' || c.is_alphanumeric()) {
            result.push_str("[]");
        } else {
            result.push_str(&format!("[{axis}]"));
        }
        rest = end;
    }
    result.push_str(rest);
    result
}

fn valid_edit(rows: &[String], child: &str, parent: &str, native: &str) -> bool {
    if native != "c_triggerControlTypeEditBox"
        || !crate::transfer::profiles::literal_edit_owner(child, parent)
    {
        return false;
    }
    let prefix =
        format!("GraphControl49\tControl\t{child}\t{parent}\tEditBox\tDialogControlCreate\t");
    rows.iter().filter(|r| r.starts_with(&prefix)).count() == 1
}

fn valid_meter(rows: &[String], child: &str, parent: &str, native: &str) -> bool {
    if native != "c_triggerControlTypeProgressBar" {
        return false;
    }
    if !parent.contains('[')
        && (!child.contains('[') || child.strip_suffix("[i0]").is_some_and(|p| !p.contains('[')))
    {
        let prefix = format!("BuilderControl49\tControl\t{child}\t{parent}\t{native}\tRaw48\t");
        if rows.iter().filter(|r| r.starts_with(&prefix)).count() == 1 {
            return true;
        }
        if !child.contains('[') {
            return false;
        }
    }
    let fixed = format!("FixedMeter50\tControl\t{child}\t");
    let graph = format!("GraphControl49\tControl\t{child}\t{parent}\tProgressBar\t");
    (rows.iter().any(|r| r.starts_with(&fixed))
        || (child.ends_with("[i0]") && parent.ends_with("[i0]")))
        && rows.iter().any(|r| r.starts_with(&graph))
}

/// A persistent projected window needs both sets of evidence. A plain
/// persistent window cannot silently replace a graph owner or vice versa.
fn retained_roots(rows: &[String]) -> Result<Names, String> {
    let mut seen = Names::new();
    for row in rows.iter().filter(|row| row.starts_with("StartupRoot50\t")) {
        let Some(path) = row.strip_prefix("StartupRoot50\tDialog\t") else {
            return Err("Malformed persistent root".into());
        };
        if path.is_empty() || path.contains('\t') || !seen.insert(path.into()) {
            return Err(format!("Invalid or duplicate persistent root {path}"));
        }
    }
    Ok(seen)
}

impl Inventory {
    fn parse(rows: &[String], proven: &Names, mixed: &Names) -> Result<Self, String> {
        let mut inventory = Self::default();
        let mut partial = HashSet::new();
        let mut counts = HashMap::new();
        for row in rows {
            let Some((tag, tail)) = row.split_once('\t') else {
                continue;
            };
            match tag {
                "Page106" => {
                    let path = tail
                        .strip_prefix("Dialog\t")
                        .and_then(|s| s.split_once('\t'))
                        .ok_or("Malformed page owner")?
                        .0;
                    if !inventory.pages.insert(path.into()) {
                        return Err(format!("Duplicate page owner {path}"));
                    }
                    continue;
                }
                "StartupRelative50" | "StartupGrid67" | "StartupPages68" => {
                    let Some((child, parent)) = tail
                        .strip_prefix("Dialog\t")
                        .and_then(|r| r.split_once('\t'))
                    else {
                        return Err("Malformed relative startup layout".into());
                    };
                    if child == parent
                        || child.contains('[') != (tag == "StartupGrid67")
                        || parent.contains('\t')
                        || parent.contains('[') != (tag == "StartupPages68")
                        || inventory
                            .relative
                            .insert(child.into(), parent.into())
                            .is_some()
                    {
                        return Err(format!(
                            "Invalid or repeated relative startup window {child}"
                        ));
                    }
                    continue;
                }
                "StartupPresence50" => {
                    let fields = tail.split('\t').collect::<Vec<_>>();
                    let ["Dialog", path, mask] = fields.as_slice() else {
                        return Err("Malformed startup occupancy".into());
                    };
                    let (path, mask) = (*path, *mask);
                    if path.is_empty()
                        || mask.is_empty()
                        || inventory
                            .persistent
                            .insert(path.into(), mask.into())
                            .is_some()
                    {
                        return Err(format!("Invalid or repeated startup occupancy for {path}"));
                    }
                    inventory.startup = true;
                    continue;
                }
                "FixedWindow49" => {
                    inventory.startup = true;
                    continue;
                }
                "PrivateWindow49" | "ArtWindow49" => {
                    inventory.readback = true;
                    continue;
                }
                "WindowRoot49" | "WindowEdge49" | "LiveOwnerCheck" | "SplitChild48"
                | "ProjectedChild48" | "LiveControl48" | "ProjectedSlots49" | "CursorGuard49"
                | "Partial" | "FixedBuilder50" => {}
                _ => continue,
            }
            let fields: Vec<_> = tail.split('\t').collect();
            match (tag, fields.as_slice()) {
                ("Partial", ["Control", child, ..]) => {
                    partial.insert(*child);
                }
                ("Partial", _) => {}
                ("WindowRoot49", ["Dialog", parent, count]) => {
                    let count = count
                        .parse()
                        .map_err(|_| format!("Invalid root count for {parent}"))?;
                    if inventory.roots.insert(parent.to_string(), count).is_some() {
                        return Err(format!("Duplicate dialog root {parent}"));
                    }
                }
                ("WindowEdge49", ["Control", child, parent, expr]) => {
                    if signature(expr) != signature(parent)
                        || inventory
                            .edges
                            .insert(child.to_string(), (parent.to_string(), expr.to_string()))
                            .is_some()
                    {
                        return Err(format!("Invalid window dependency for {child}"));
                    }
                    *counts.entry(parent.to_string()).or_insert(0usize) += 1;
                }
                ("LiveOwnerCheck", ["Control", child, parent]) => {
                    if inventory
                        .claims
                        .insert(
                            key(child, "Control"),
                            (child.to_string(), parent.to_string()),
                        )
                        .is_some()
                    {
                        return Err(format!("Bad live UI owner entry {child}"));
                    }
                }
                ("SplitChild48" | "ProjectedChild48", ["Control", child, parent]) => {
                    if inventory
                        .split
                        .insert(child.to_string(), parent.to_string())
                        .is_some()
                    {
                        return Err(format!("Bad split child {child}"));
                    }
                }
                ("LiveControl48", ["Control", child, parent, native]) => {
                    let choice = choices::claimed(rows, child, parent, native);
                    let allowed = matches!(
                        *native,
                        "c_triggerControlTypeButton"
                            | "c_triggerControlTypeLabel"
                            | "c_triggerControlTypeCheckBox"
                            | "c_triggerControlTypeImage"
                    ) || mixed.contains(*child)
                        || valid_meter(rows, child, parent, native)
                        || valid_edit(rows, child, parent, native)
                        || choice;
                    if choice {
                        inventory
                            .choices
                            .insert(child.to_string(), parent.to_string());
                    }
                    if !allowed
                        || inventory
                            .raw
                            .insert(
                                key(child, "Control"),
                                (child.to_string(), parent.to_string(), native.to_string()),
                            )
                            .is_some()
                    {
                        return Err(format!("Bad native control entry {child}"));
                    }
                }
                ("ProjectedSlots49", ["Control", child, parent, slots]) => {
                    inventory.slots.push((
                        child.to_string(),
                        parent.to_string(),
                        slots.to_string(),
                    ));
                }
                ("FixedBuilder50", [_, parent, ..]) => {
                    inventory.eager.insert(parent.to_string());
                }
                ("CursorGuard49", ["Control", child, parent]) => {
                    if inventory
                        .guarded
                        .insert(child.to_string(), parent.to_string())
                        .is_some()
                    {
                        return Err(format!("Unverified dialog cursor for {child}"));
                    }
                }
                _ => return Err(format!("Invalid owner evidence: {row}")),
            }
        }
        if counts != inventory.roots
            || inventory
                .pages
                .iter()
                .any(|p| !inventory.roots.contains_key(p) || inventory.persistent.contains_key(p))
        {
            return Err("Incomplete dialog graph".into());
        }
        for (child, parent) in &inventory.guarded {
            if (!partial.contains(child.as_str()) && !proven.contains(child))
                || inventory.split.get(child) != Some(parent)
            {
                return Err(format!("Unverified dialog cursor for {child}"));
            }
        }
        for (id, (child, parent, _)) in &inventory.raw {
            if !inventory
                .claims
                .get(id)
                .is_some_and(|(c, p)| child == c && parent == p)
            {
                return Err(format!("Unmatched native control {child}"));
            }
        }
        for (child, (_, expr)) in &inventory.edges {
            if inventory.raw.get(&key(child, "Control")).map(|r| &r.1) != Some(expr)
                || inventory.split.contains_key(child)
            {
                return Err(format!("Wrong graph owner for {child}"));
            }
        }
        for (child, parent) in &inventory.split {
            if inventory.raw.get(&key(child, "Control")).map(|r| &r.1) != Some(parent) {
                return Err(format!("Missing native route for split child {child}"));
            }
            inventory
                .factories
                .entry(factory(parent))
                .or_default()
                .push(child.clone());
        }
        let claims: Names = rows
            .iter()
            .filter_map(|row| {
                let (path, reason) = row.strip_prefix("Supported\tDialog\t")?.split_once('\t')?;
                reason
                    .starts_with("Persistent startup dialog,")
                    .then(|| path.to_owned())
            })
            .collect();
        let projected = retained_roots(rows)?;
        if !projected.is_subset(&claims)
            || claims.len() != inventory.persistent.len()
            || claims.iter().any(|p| {
                !inventory.persistent.contains_key(p)
                    || inventory.roots.contains_key(p) != projected.contains(p)
                    || inventory.eager.contains(p)
            })
        {
            return Err("Persistent window inventory mismatch".into());
        }
        for (child, parent) in &inventory.relative {
            if !inventory.roots.contains_key(child)
                || inventory.relative.contains_key(parent) != parent.contains('[')
                || !inventory.persistent.get(child).is_some_and(|mask| {
                    if child.contains('[') {
                        startup::grid_mask(child, mask)
                    } else {
                        mask == "true"
                    }
                })
                || !inventory.persistent.get(parent).is_some_and(|mask| {
                    if parent.contains('[') {
                        startup::grid_mask(parent, mask)
                    } else {
                        mask == "true"
                    }
                })
            {
                return Err(format!("Unproved startup anchor {child} -> {parent}"));
            }
        }
        inventory.count = inventory.claims.len();
        inventory.active = inventory.count > 0 || !inventory.eager.is_empty() || inventory.startup;
        inventory.readback |=
            inventory.startup || !inventory.eager.is_empty() || !inventory.roots.is_empty();
        Ok(inventory)
    }

    fn verify_slots(&self, words: &[&str], ends: &[usize]) -> Result<(), String> {
        if self.slots.is_empty() {
            return Ok(());
        }
        let mut bodies = HashMap::<_, Vec<_>>::new();
        for (start, w) in words.windows(5).enumerate() {
            if w[0] == "void" && w[1].starts_with("UMSX_UI") && w[2..] == ["(", ")", "{"] {
                bodies
                    .entry(w[1])
                    .or_default()
                    .push(&words[start + 5..ends[start + 4]]);
            }
        }
        for (child, parent, cells) in &self.slots {
            let name = factory(parent);
            let fail = || format!("Missing projected family {child}");
            let [body] = bodies.get(name.as_str()).ok_or_else(fail)?.as_slice() else {
                return Err(fail());
            };
            if self.split.get(child) != Some(parent) {
                return Err(fail());
            }
            let grid = child.strip_suffix("[i0][i1]");
            let base = lex(grid
                .or_else(|| child.strip_suffix("[i0]"))
                .ok_or_else(fail)?)?;
            let mut observed = Vec::new();
            for (i, w) in body
                .windows(base.len() + if grid.is_some() { 11 } else { 8 })
                .enumerate()
            {
                if i > 0 && body[i - 1] == "." {
                    continue;
                }
                if w.starts_with(&base) {
                    let tail = &w[base.len()..];
                    let (prefix, tail) = if grid.is_some() {
                        let ["[", row, "]", rest @ ..] = tail else {
                            continue;
                        };
                        if !row.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                            return Err(fail());
                        }
                        (format!("{row}:"), rest)
                    } else {
                        (String::new(), tail)
                    };
                    if let ["[", index, "]", "=", "DialogControlLastCreated", "(", ")", ";"] = tail
                    {
                        if !index.bytes().all(|b| b.is_ascii_digit()) {
                            return Err(fail());
                        }
                        observed.push(format!("{prefix}{index}"));
                    }
                }
            }
            if observed.join(",") != *cells
                || observed.is_empty()
                || observed.iter().collect::<HashSet<_>>().len() != observed.len()
            {
                return Err(format!("Changed projection order for {child}"));
            }
        }
        Ok(())
    }

    pub fn verify(
        words: &[&str],
        rows: &[String],
        proven: &Names,
        repairs: &HashSet<usize>,
    ) -> Result<Self, String> {
        let mixed = cells::verify(words, rows)?;
        let inventory = Self::parse(rows, proven, &mixed)?;
        choices::verify(words, rows, &inventory)?;
        if inventory.active
            || inventory.readback
            || !inventory.slots.is_empty()
            || rows.iter().any(|r| r.starts_with("Displaced48\t"))
            || words.contains(&"UMSF48_Handoff")
        {
            let ends = endpoints(words)?;
            inventory.verify_slots(words, &ends)?;
            displaced::verify(words, &ends, rows, &inventory)?;
            if inventory.readback {
                verify_template(words, &ends)?;
            }
            if inventory.active {
                inventory.phases(words, &ends, repairs)?;
            }
        }
        Ok(inventory)
    }
}

fn factory(parent: &str) -> String {
    format!("UMSX_UI{}", binding_key(parent, "Dialog"))
}

fn definition<'a>(words: &'a [&'a str], ends: &[usize], name: &str) -> Option<&'a [&'a str]> {
    let mut bodies = words.windows(2).enumerate().filter_map(|(i, w)| {
        if i == 0 || w != [name, "("] {
            return None;
        }
        let open = ends[i + 1] + 1;
        if words.get(open) != Some(&"{") {
            return None;
        }
        Some(&words[i - 1..=ends[open]])
    });
    let body = bodies.next()?;
    bodies.next().is_none().then_some(body)
}

fn verify_template(words: &[&str], ends: &[usize]) -> Result<(), String> {
    let template = lex(galaxy!("WindowGraph49"))?;
    let name = "UMSF49_VerifyWindow";
    let expected =
        definition(&template, &endpoints(&template)?, name).ok_or("Missing window template")?;
    if definition(words, ends, name) != Some(expected) {
        return Err("Changed window property readback".into());
    }
    Ok(())
}

/// A single token slice addresses both the script proof and all phase checks.
/// Never accept an externally supplied exclusion range or dependency allowlist.
pub fn verify_graph(words: &[&str], rows: &[String], packed: bool) -> Result<usize, String> {
    let proven = roots::verify(words, rows)?;
    let repairs = if rows
        .iter()
        .any(|r| r.starts_with("BranchOwner49\t") || r.starts_with("BranchRun49\t"))
    {
        branches::verify(words, rows)?
    } else {
        HashSet::new()
    };
    let inventory = Inventory::verify(words, rows, &proven, &repairs)?;
    if inventory.active {
        if !inventory.guarded.is_empty() || rows.iter().any(|r| r.starts_with("CursorOwner49\t")) {
            verify_cursor(words, rows, &inventory.guarded)?;
        }
    }
    // A direct builder child needs no projected owner. Its per-seat
    // property guards still have to be present in all three phases.
    if inventory.active || rows.iter().any(|r| r.starts_with("StockSample49\t")) {
        super::stock::verify(words, rows, &inventory.raw, &inventory.split, false)?;
    }
    if inventory.active {
        startup::verify(words, rows, inventory.roots.into_keys().collect(), packed)?;
    }
    Ok(inventory.count)
}

#[test]
fn projected_grid_verifies_the_row_and_order_in_the_actual_factory() {
    let child = "gv_ui.lv_cells[i0][i1]";
    let parent = "gv_ui.lv_window";
    let mut inventory = Inventory::default();
    inventory.split.insert(child.into(), parent.into());
    inventory
        .slots
        .push((child.into(), parent.into(), "lv_row:1,lv_row:3".into()));
    let source=format!("void {}(){{gv_ui.lv_cells[lv_row][1]=DialogControlLastCreated(); gv_ui.lv_cells[lv_row][3]=DialogControlLastCreated();}}",factory(parent));
    let check = |s: &str| {
        let words = lex(s).unwrap();
        inventory.verify_slots(&words, &endpoints(&words).unwrap())
    };
    check(&source).unwrap();
    for changed in [
        source.replace("[lv_row][3]", "[lv_other][3]"),
        source.replace("[3]", "[1]"),
        source.replace("[1]", "[2]"),
        source.replace("[lv_row]", "[lv_row+1]"),
        source.replace("DialogControlLastCreated", "Other"),
        source.replace("[3]", "[Next()]"),
        format!("{source}{source}"),
    ] {
        assert!(check(&changed).is_err(), "{changed}");
    }
}
