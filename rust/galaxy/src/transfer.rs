//! Emit UMS12 field transfers in schedule order. The same row owns its key,
//! bank preflight, nested loops and read/write statement.
pub mod active_captions;
mod arrays;
pub mod art;
pub mod art_order;
pub mod banks;
pub mod builder;
pub mod builder_surfaces;
pub mod cells;
pub mod clicks;
pub mod closing;
pub mod contracts;
pub mod copies;
pub mod cursor_copies;
pub mod delegated;
pub mod dialogs;
pub mod dispatch;
pub mod event_cursor;
pub mod events;
pub mod grids;
pub mod lifecycle;
pub mod linked;
pub mod listeners;
pub mod live_owners;
pub mod mixed;
pub mod modules;
pub mod names;
pub mod order;
pub mod owners;
pub mod pair_history;
pub mod panels;
pub mod phase_parts;
pub mod phases;
pub mod pipeline;
pub mod private_phase;
pub mod profiles;
pub mod projection;
pub mod publications;
pub mod registered;
pub mod registry;
pub mod router;
pub mod seat_windows;
pub mod selections;
pub mod selectors;
pub mod shared;
pub mod shared_factory;
pub mod shared_hosts;
pub mod shared_projection;
pub mod shared_retirement;
pub mod shared_routes;
pub mod speed;
pub mod staged;
pub mod startup;
pub mod startup_controls;
pub mod startup_rosters;
pub mod surface;
pub mod user_fields;
pub mod user_selectors;
pub mod validation;
pub mod window_slots;
pub mod widget_graph;
pub use arrays::DEFAULTS;
pub mod cleanup;
pub mod films;
mod handles;
pub mod objectives;
pub mod point_actors;
pub mod provider_clock;
pub mod references;
pub mod region_arguments;
pub mod region_helpers;
mod regions;
pub mod retirements;
mod values;
pub mod voices;
pub mod window_owners;
pub mod window_recipes;
mod windows;
pub mod writers;

use crate::{
    keys::binding_key,
    templates::{fill, sections},
};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

/// Providers execute outside the observed map, so both clocks must share
/// the same raw epoch. This helper is linked into the adapter on demand.
pub const PROVIDER_TIME: &str = galaxy!("ProviderTime50");

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FieldTransfer")));
// Preserve the compact ASCII diagnostic consumed by older archive readers.
pub fn ascii_json(plan: &serde_json::Value) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for unit in plan.to_string().encode_utf16() {
        if unit < 127 {
            out.push(unit as u8 as char);
        } else {
            write!(out, "\\u{unit:04x}").unwrap();
        }
    }
    out
}
use registry::layout::declaration as shape;
pub type Names = HashSet<String>;
pub type Routes = HashMap<String, String>;
pub type ProviderClocks = std::collections::BTreeMap<String, (String, String)>;
pub type Axes = Vec<(String, String)>;
pub type Fields = Vec<(String, String, Axes)>;

#[derive(Default)]
pub struct Plan {
    pub expanded: bool,
    pub conflicts: Names,
    pub sparse: Names,
    pub absent: Names,
    pub owned_sounds: Names,
    pub owned_films: HashMap<String, films::Film>,
    pub cleanup_actors: HashMap<String, u8>,
    pub static_refs: HashMap<String, Vec<String>>,
    pub derived: Routes,
    pub literal_handles: Routes,
    pub area_aliases: Names,
    pub empty_controls: Names,
    pub clock_ages: Routes,
    pub checked_boards: Names,
    pub boards: Names,
    pub visual_paths: Names,
    pub retire_timers: Names,
    pub startup_timers: Names,
    pub provider_clocks: ProviderClocks,
    pub windows: Routes,
    pub owned_windows: Names,
    pub window_clocks: Routes,
    pub window_records: Names,
    pub checked_windows: Routes,
    pub dialog_mirrors: HashMap<String, std::collections::BTreeSet<usize>>,
    pub goals: Names,
    pub ordered_goals: objectives::Journal,
    pub member_goals: Names,
    pub destroyed_all: Names,
    pub geometries: Routes,
    pub bindings: Names,
    pub bank_ordinals: HashMap<String, usize>,
    pub placed_fields: Names,
    pub startup_fields: Names,
    pub region_args: HashMap<String, Vec<i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Refresh,
    Save,
    Restore,
    Prepare,
}
impl Phase {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "Refresh" => Ok(Self::Refresh),
            "Save" => Ok(Self::Save),
            "Restore" => Ok(Self::Restore),
            "Prepare" => Ok(Self::Prepare),
            _ => Err(format!("unknown checkpoint phase {name}")),
        }
    }
}

pub struct Row {
    pub path: String,
    pub kind: String,
    pub axes: Axes,
    pub phase: Phase,
    pub key: String,
    pub field: String,
    pub family: String,
    pub pad: String,
    pub key_line: String,
    default: Option<&'static str>,
}

/// One UI transfer carries its preflight, readback and dependency checks together.
#[derive(Default, Debug)]
pub struct Output {
    pub code: String,
    pub checks: Vec<String>,
    pub readback: Vec<String>,
    pub links: Vec<String>,
    pub report: Vec<String>,
}

#[derive(Default)]
pub struct Statement {
    pub code: String,
    pub checks: Vec<String>,
    pub report: Vec<String>,
}

impl Plan {
    pub fn row(&self, path: &str, kind: &str, axes: Axes, phase: Phase) -> Result<Row, String> {
        // An unsupported credential must never reach the ordinary string
        // codec, even when a caller supplied an independent typed-value plan.
        if kind == "string" && crate::inventory::policy::credential(path, kind) {
            return Err(format!(
                "Private provider field cannot be serialized: {path}"
            ));
        }
        let key = binding_key(path, kind);
        let root = path.split(['[', '.']).next().unwrap();
        let field = if self.conflicts.contains(root) {
            format!("@global@{path}")
        } else {
            path.to_owned()
        };
        let mut family = String::new();
        let mut tail = path;
        while let Some((head, rest)) = tail.split_once('[') {
            family.push_str(head);
            family.push_str("[]");
            tail = rest
                .split_once(']')
                .ok_or_else(|| format!("invalid field {path}"))?
                .1;
        }
        family.push_str(tail);
        let pad = "    ".repeat(1 + axes.len());
        let mut key_line = format!("{pad}k=\"{key}\"");
        for (index, _) in &axes {
            key_line.push_str(&format!("+\"_\"+IntToString({index})"));
        }
        key_line.push(';');
        if let Some(slots) = self.dialog_mirrors.get(path) {
            if kind != "Dialog"
                || axes.len() != 1
                || axes[0].0 != "i0"
                || self.sparse.contains(path)
            {
                return Err(format!("Invalid menu alias {path}"));
            }
            key_line.insert_str(pad.len(), &window_slots::skip_mirrors(slots));
        }
        let default = if matches!(phase, Phase::Save | Phase::Restore) && self.sparse.contains(path)
        {
            Some(arrays::default_value(kind).ok_or_else(|| format!("no sparse codec for {kind}"))?)
        } else {
            None
        };
        Ok(Row {
            path: path.into(),
            kind: kind.into(),
            axes,
            phase,
            key,
            field,
            family,
            pad,
            key_line,
            default,
        })
    }

    pub fn preflight(&self, row: &Row) -> Result<Vec<String>, String> {
        let mut checks = vec![];
        if row.phase != Phase::Save {
            return Ok(checks);
        }
        let path = &row.path;
        if self.checked_boards.contains(path) {
            row.check(
                &mut checks,
                [record("UMSF50_BoardRecord(k)", "Invalid scoreboard record")],
            );
        }
        if self.expanded && row.kind == "TimerWindow" && !self.absent.contains(path) {
            let mut tests = vec![record(
                "UMSF49_TimerWindowRecord(k)",
                "Invalid timer window record",
            )];
            if self.owned_windows.contains(&row.family) {
                tests.push(record("UMSF49_WindowVacancy(k)", "Invalid window vacancy"));
            }
            if self.window_clocks.contains_key(path)
                && (path.contains('.') || self.window_records.contains(&row.family))
            {
                tests.push(record("UMSF50_WindowTitle(k)", "Missing window title"));
            }
            row.check(&mut checks, tests);
        }
        if !self.absent.contains(path)
            && !self.static_refs.contains_key(path)
            && !self.region_args.contains_key(path)
            && (self.bindings.contains(&row.kind) || self.geometries.contains_key(path))
        {
            let valid = self.valid(row)?;
            row.check(
                &mut checks,
                [record(&valid, &format!("Invalid {} reference", row.kind))],
            );
        }
        Ok(checks)
    }
}

fn record(test: &str, message: &str) -> String {
    fill(PARTS["record"], &[("test", test), ("message", message)])
}

impl Row {
    pub fn save(&self) -> bool {
        self.phase == Phase::Save
    }
    fn check(&self, checks: &mut Vec<String>, tests: impl IntoIterator<Item = String>) {
        for (index, size) in &self.axes {
            checks.push(format!("        {index}=0; while ({index}<{size}) {{"));
        }
        checks.push(self.key_line.clone());
        checks.extend(tests);
        for (index, _) in self.axes.iter().rev() {
            checks.push(format!("        {index}+=1; }}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        calls::Syntax,
        codecs::{LIVE, TYPES},
    };
    #[test]
    fn all_value_templates_are_balanced_in_both_directions() {
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        plan.visual_paths.insert("a[]".into());
        for kind in TYPES.iter().chain(LIVE).map(|p| p.0).chain([
            "timer",
            "playergroup",
            "Objective",
            "Cutscene",
            "sound",
            "actor",
            "bitmask",
            "datetime",
        ]) {
            for phase in [Phase::Save, Phase::Restore] {
                for sparse in [false, true] {
                    if sparse && arrays::default_value(kind).is_none() {
                        continue;
                    }
                    plan.sparse.clear();
                    if sparse {
                        plan.sparse.insert("a[i0]".into());
                    }
                    let row = plan
                        .row("a[i0]", kind, vec![("i0".into(), "513".into())], phase)
                        .unwrap();
                    let out = plan.statement(&row).unwrap();
                    let mut lines = row.begin();
                    if sparse {
                        lines.pop();
                    }
                    lines.extend(row.finish(&out.code).unwrap());
                    for fragment in [
                        lines.join("\n"),
                        out.checks.join("\n"),
                        plan.preflight(&row).unwrap().join("\n"),
                    ] {
                        assert!(!fragment.contains('$'), "{kind} {fragment}");
                        Syntax::parse(&fragment)
                            .unwrap_or_else(|e| panic!("{kind} {phase:?}: {e}\n{fragment}"));
                    }
                }
            }
        }
    }
}
