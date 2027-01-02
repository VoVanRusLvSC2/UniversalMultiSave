//! Intersect the live registration set with the original map's placed-unit
//! listeners. Only the generated adapter knows which handlers were retained.
use crate::templates::{fill, sections};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("Rewind")));
pub type Listener = (String, String, String, String, bool);
pub type Facts = (Vec<String>, Vec<String>, Vec<String>, Vec<Listener>);

// Recovery emits a canonical literal only for a pair of editor placements.
// Keep the original tail in the listener identity for the second AST pass.
fn pair(row: &Listener) -> Option<(&str, &str)> {
    if row.0 != "UnitRange" || row.4 {
        return None;
    }
    let (id, rest) = row.3.strip_prefix(", UnitFromId(")?.split_once("), ")?;
    let (radius, direction) = rest.split_once(", ")?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let fixed = radius
        .split_once('.')
        .map_or_else(|| digits(radius), |(a, b)| digits(a) && digits(b));
    (digits(id)
        && !id.starts_with('0')
        && id != row.2
        && fixed
        && matches!(direction, "true" | "false"))
    .then_some((id, rest))
}

/// Only stable placed-unit handles can be rebound after a world replacement.
/// Preserve source order and multiplicity for the trigger identity proof.
pub fn placed(facts: &Facts, units: &HashSet<String>) -> Vec<Listener> {
    let retired: HashSet<_> = facts.1.iter().collect();
    facts
        .3
        .iter()
        .filter(|row| units.contains(&row.2) && !retired.contains(&row.1))
        .filter(|row| {
            row.0 != "UnitRange"
                || row.4
                || pair(row).is_some_and(|(other, _)| units.contains(other))
        })
        .cloned()
        .collect()
}

#[derive(Default, Debug)]
pub struct Patch {
    pub code: String,
    pub report: String,
    pub before: Vec<String>,
    pub restore: Vec<String>,
    pub install: Vec<String>,
}

pub fn plan(
    adapter: &str,
    registered: Vec<String>,
    facts: Facts,
    required: &[Listener],
    modes: &HashMap<String, String>,
) -> Result<Patch, String> {
    let (_, destroyed, mut ids, listeners) = facts;
    let removed: HashSet<_> = destroyed.into_iter().collect();
    let targets: BTreeSet<_> = registered
        .into_iter()
        .filter(|t| !removed.contains(t) && !crate::inventory::policy::runtime_trigger(t))
        .collect();
    let mut seen = HashSet::new();
    let mut events = Vec::new();
    for row in &listeners {
        if row.0 == "UnitRange" && !row.4 && !required.contains(row) {
            continue;
        }
        if targets.contains(&row.1) && seen.insert(row) {
            events.push(row);
        }
    }
    for event in required {
        if !seen.contains(event) || !ids.contains(&event.2) {
            return Err(format!(
                "Missing generated subscription {} {} on placed unit {}",
                event.1, event.0, event.2
            ));
        }
        if event.0 == "UnitRange"
            && !event.4
            && !pair(event).is_some_and(|(other, _)| ids.iter().any(|id| id == other))
        {
            return Err("Missing or invalid second placed unit in range subscription".into());
        }
    }
    // Sort by numeric value with no machine-integer limit. Keep the editor's spelling.
    if ids
        .iter()
        .any(|id| id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("Invalid placed unit identifier".into());
    }
    ids.sort_by(|a, b| {
        let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
        (a.len(), a).cmp(&(b.len(), b))
    });
    let mut out = Patch::default();
    let mut hooks = vec![];
    if !targets.is_empty() {
        let rows = targets
            .iter()
            .map(|t| {
                let guard = modes
                    .get(t)
                    .filter(|s| !s.is_empty())
                    .map(|s| format!("{s} && "))
                    .unwrap_or_default();
                fill(PARTS["stop_row"], &[("guard", &guard), ("target", t)])
            })
            .collect::<Vec<_>>()
            .join("\n");
        hooks.push(fill(PARTS["stop"], &[("rows", &rows)]));
        out.before.push(PARTS["stop_hook"].into());
        out.report.push_str(&format!(
            "StopOnLoad\t{}\tMap-owned handlers after emergency capture\n",
            targets.len()
        ));
    }
    for chunk in ids.chunks(40) {
        out.install
            .push(fill(PARTS["batch"], &[("ids", &chunk.join(" "))]));
    }
    if !ids.is_empty() {
        out.report
            .push_str(&format!("PlacedUnits\t{}\tStable editor IDs\n", ids.len()));
    }
    // Replay in InitMap order, even when two handlers share a unit.
    let mut rows = vec![];
    for (i, event) in events.into_iter().enumerate() {
        let (kind, target, id, tail, center) = event;
        let slot = format!("umsrLast{i}");
        if let Some((other, filters)) = pair(event) {
            let args = [
                ("slot", slot.as_str()),
                ("target", target.as_str()),
                ("id", id.as_str()),
                ("other", other),
                ("filters", filters),
            ];
            hooks.push(fill(PARTS["pair_slots"], &args));
            out.install.push(fill(PARTS["pair_initial"], &args));
            rows.push(fill(PARTS["pair_listener"], &args));
            out.report.push_str(&format!(
                "PlacedRangePair\t{target}\t{id}\t{other}\t{filters}\n"
            ));
            continue;
        }
        let variable;
        let (selector, tail) = if *center && tail.starts_with("UnitRefFromVariable(") {
            let (path, rest) = tail
                .split_once("),")
                .ok_or("Malformed variable range filter")?;
            variable = (format!("{path}),u"), format!(",{rest}"));
            (variable.0.as_str(), variable.1.as_str())
        } else {
            (
                PARTS[if *center { "center" } else { "unit" }],
                tail.as_str(),
            )
        };
        let args = [
            ("slot", slot.as_str()),
            ("target", target),
            ("id", id),
            ("kind", kind),
            ("tail", tail),
            ("ref", selector),
        ];
        hooks.push(fill(PARTS["slot"], &args));
        out.install.push(fill(PARTS["initial"], &args));
        rows.push(fill(PARTS["listener"], &args));
    }
    if !rows.is_empty() {
        hooks.push(fill(PARTS["rebind"], &[("rows", &rows.join("\n"))]));
        out.restore.push(PARTS["rebind_hook"].into());
        out.report.push_str(&format!(
            "PlacedEvents\t{}\tPlaced unit listeners with fixed filters\n",
            rows.len()
        ));
    }
    if adapter.contains("void UMSR_Stage()") {
        out.restore.push(PARTS["stage_hook"].into());
    }
    out.code = hooks.join("\n");
    out.code.push('\n');
    out.code.push_str(adapter);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, t: &str) -> Listener {
        ("UnitDied".into(), t.into(), id.into(), String::new(), false)
    }
    #[test]
    fn replay_in_startup_order_once_with_gated_stop() {
        let ids = (1..=42).rev().map(|n| n.to_string()).collect();
        let subs = vec![
            row("2", "gt_Z"),
            row("2", "gt_Z"),
            row("2", "gt_A"),
            row("3", "gt_Removed"),
        ];
        let live = ["gt_A", "gt_Z", "gt_Removed", "gt_UMS"]
            .map(str::to_string)
            .to_vec();
        let state = (vec![], vec!["gt_Removed".into()], ids, subs);
        let modes = HashMap::from([("gt_A".into(), "isActive".into())]);
        let out = plan(
            "void UMSR_Stage(){}",
            live,
            state,
            &[row("2", "gt_A")],
            &modes,
        )
        .unwrap();
        assert_eq!(out.code.matches("TriggerAddEventUnitDied(").count(), 2);
        assert!(out.code.find("UnitDied(gt_Z") < out.code.find("UnitDied(gt_A"));
        assert!(out.code.contains("if (isActive && gt_A!=null"));
        assert!(!out.code.contains("gt_Removed") && !out.code.contains("gt_UMS"));
        assert_eq!(out.install.len(), 4);
        assert_eq!(out.install[1], "    UMS_BindBatch(\"41 42\");");
        assert_eq!(out.restore, ["UMSR_Rebind();", "UMSR_Stage();"]);
    }
    #[test]
    fn required_listener_needs_both_registration_and_unit() {
        let facts = (vec![], vec![], vec!["3".into()], vec![row("2", "gt_A")]);
        let result = plan(
            "",
            vec!["gt_A".into()],
            facts,
            &[row("2", "gt_A")],
            &HashMap::new(),
        );
        assert!(result
            .unwrap_err()
            .contains("Missing generated subscription"));
    }
}

#[test]
fn placed_rejects_retired_and_unverified_owners_without_collapsing_duplicates() {
    let first: Listener = ("A".into(), "live".into(), "7".into(), String::new(), false);
    let mut second: Listener = first.clone();
    second.0 = "B".into();
    let mut stale = second.clone();
    stale.1 = "dead".into();
    let mut missing = second.clone();
    missing.2 = "8".into();
    let facts = (
        vec![],
        vec!["dead".into()],
        vec!["7".into(), "8".into()],
        vec![first.clone(), stale, second.clone(), missing, first.clone()],
    );
    assert_eq!(
        placed(&facts, &HashSet::from(["7".into()])),
        vec![first.clone(), second, first]
    );
}
