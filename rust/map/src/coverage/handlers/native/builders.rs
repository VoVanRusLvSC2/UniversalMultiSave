//! Link guarded window constructors and their direct or split children.
//! Startup window proofs take precedence over ordinary dialog reconstruction.
mod branches;

use super::{projected::Projected, strings, surface, Module, Names, Output, Router};
use serde_json::Value;
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    contracts::{self, Change},
    owners::{self, Owner},
    registry::packed::stock,
    Phase, Plan, Routes, Row,
};

#[derive(Default)]
pub(super) struct Builders {
    windows: Names,
    direct: Names,
    split: BTreeMap<String, (Owner, surface::Control)>,
    modules: Vec<&'static str>,
    notes: Vec<String>,
}

fn read<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid builder projection: {e}"))
}

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

impl Builders {
    pub(super) fn collect(
        module: &Module,
        projected: &Projected,
        shared: &super::shared::Shared,
    ) -> Result<Self, String> {
        let d = &module.inventory.dialogs;
        let mut out = Self::default();
        let mut parents = Names::new();
        let mut children = Names::new();
        for row in d["helpers"].as_array().ok_or("Missing GUI constructors")? {
            let path: String = read(&row[0])?;
            if row[2].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err(format!("Empty constructor for {path}"));
            }
            if row[1] == "Dialog" {
                if !parents.insert(path.clone()) {
                    return Err(format!("Duplicate dialog constructor for {path}"));
                }
                if shared.kind(&path).is_none()
                    && projected.kind(&path).is_none()
                    && !module.private_window(&path)
                {
                    out.notes.push(format!(
                        "Partial\tDialog\t{path}\tUI-only builder and live controls"
                    ));
                    out.windows.insert(path);
                }
            } else if row[1] == "Control" {
                children.insert(path);
            }
        }
        let mut inherited = false;
        let mut lists = false;
        let mut built = false;
        for (path, c) in &module.linking.widgets {
            let Some(parent) = &c.parent else { continue };
            if !parents.contains(parent) || !children.contains(path) || c.stage.is_some() {
                continue;
            }
            if c.built
                .as_ref()
                .is_some_and(|(_, p, codec)| p != parent || codec != "Child")
                || c.inherited && c.built.is_none()
            {
                return Err(format!("Invalid child binding for {path}"));
            }
            built |= c.built.is_some();
            inherited |= c.inherited;
            lists |= c.list.is_some();
            out.direct.insert(path.clone());
        }
        out.link_split(&d["live"], &parents)?;
        if built || !out.split.is_empty() {
            out.modules.push(template!("GraphControl49"));
        }
        if inherited {
            out.modules.push(template!("StagedInheritance49"));
        }
        if lists {
            out.modules.push(template!("RegisteredList50"));
        }
        Ok(out)
    }

    fn link_split(&mut self, live: &Value, parents: &Names) -> Result<(), String> {
        let facts = &live["constructed"];
        let bindings: BTreeMap<String, (String, String, String)> = read(&facts["bindings"])?;
        let grids: Routes = read(&facts["grids"])?;
        let samples: BTreeMap<String, usize> = read(&facts["samples"])?;
        let mut projected = Routes::new();
        let mut checked = Names::new();
        let mut records = strings(&live["report"])?;
        for line in &records {
            if let Some(path) = line
                .strip_prefix("CheckedRoute49\tControl\t")
                .and_then(|r| r.split('\t').next())
            {
                checked.insert(path.to_owned());
            }
            if let ["ProjectedChild48" | "SplitChild48", "Control", path, parent] =
                line.split('\t').collect::<Vec<_>>().as_slice()
            {
                if projected
                    .insert(path.to_string(), parent.to_string())
                    .is_some_and(|p| p != *parent)
                {
                    return Err(format!("Conflicting split owners for {path}"));
                }
            }
        }
        let extra = strings(&facts["report"])?;
        let mut decorations = Routes::new();
        let mut cursors = Routes::new();
        for line in &extra {
            match line.split('\t').collect::<Vec<_>>().as_slice() {
                ["Decoration49", "Control", path, _, kind, _] => {
                    decorations.insert(path.to_string(), kind.to_string());
                }
                ["CursorOwner49", "Control", path, parent] => {
                    cursors.insert(path.to_string(), parent.to_string());
                }
                _ => {}
            }
        }
        let mut constructed = Names::new();
        let mut owners = Routes::new();
        let mut kinds = Routes::new();
        for step in facts["steps"]
            .as_array()
            .ok_or("Missing constructed control steps")?
        {
            let path: String = read(&step[0])?;
            if !constructed.insert(path.clone()) {
                return Err(format!("Duplicate split control step for {path}"));
            }
        }
        for link in live["links"].as_array().ok_or("Missing owner links")? {
            let path: String = read(&link[0])?;
            let Some(parent) = projected.remove(&path) else {
                continue;
            };
            let native: String = read(&link[3])?;
            if link[1] != parent || !parents.contains(&parent) || self.direct.contains(&path) {
                return Err(format!(
                    "Missing or conflicting split constructor for {path}"
                ));
            }
            let binding = bindings.get(&path);
            if binding.is_some_and(|(k, p, c)| k != &native || p != &parent || c != "Raw48") {
                return Err(format!("Split child ownership mismatch for {path}"));
            }
            if native == "c_triggerControlTypeCheckBox" && checked.contains(&path) {
                decorations.insert(path.clone(), "CheckBox".into());
            }
            let decoration = decorations.contains_key(&path);
            if constructed.remove(&path) != (binding.is_some() || decoration) {
                return Err(format!("Inconsistent split control checks for {path}"));
            }
            let cursor = cursors.contains_key(&path);
            if cursor && (cursors[&path] != parent || binding.is_none() && !decoration) {
                return Err(format!("Invalid cursor dependency for {path}"));
            }
            owners.insert(path.clone(), parent.clone());
            kinds.insert(path.clone(), native.clone());
            let grid = grids.get(&path);
            let sample = samples.get(&path).copied();
            let owner = Owner {
                parent: parent.clone(),
                kind: Some(native.clone()),
                rebuild: true,
                built: binding.is_some(),
                cursor,
                decoration,
                sample,
                sibling: grid.map(|s| owners::grid_key(s)).transpose()?,
                ..Default::default()
            };
            let c = surface::Control {
                built: binding.cloned(),
                position: Some(surface::Position {
                    cursor: cursor.then(|| parent.clone()),
                    grid: grid.cloned(),
                    sample: sample.map(|s| s.to_string()),
                    owner: parent.clone(),
                    native: native.clone(),
                    decoration,
                    ..Default::default()
                }),
                ..Default::default()
            };
            self.notes
                .push(format!("LiveOwnerCheck\tControl\t{path}\t{parent}"));
            self.notes.push(format!(
                "LiveControl48\tControl\t{path}\t{parent}\t{native}"
            ));
            self.notes.push(format!("StockPosition\tControl\t{path}"));
            self.split.insert(path, (owner, c));
        }
        if !projected.is_empty() || !constructed.is_empty() {
            return Err("Missing split owner link".into());
        }
        if self.split.values().any(|(o, _)| o.cursor) {
            self.modules
                .extend([template!("WindowGraph49"), template!("CursorOwner49")]);
        }
        if self.split.values().any(|(o, _)| o.decoration) {
            self.modules.push(template!("Decoration49"));
        }
        if self.split.values().any(|(o, _)| o.sample.is_some()) {
            self.modules.push(template!("StockSample49"));
        }
        records.extend_from_slice(&extra);
        self.notes.extend(extra);
        let mut approved = Names::new();
        for line in strings(&facts["approvals"])? {
            let path = line
                .split('\t')
                .nth(2)
                .ok_or("Missing builder approval path")?;
            if self.direct.contains(path) || self.split.contains_key(path) {
                if !approved.insert(path.into())
                    || line.starts_with("Supported\t") && !bindings.contains_key(path)
                {
                    return Err(format!("Invalid builder verdict for {path}"));
                }
                self.notes.push(line);
            }
        }
        // A proven raw type permits reconstruction. Only the matching
        // decoration proof can certify the remaining property journal.
        let first = records.len();
        for path in self.split.keys().filter(|p| !approved.contains(*p)) {
            let line = format!("Partial\tControl\t{path}\tExisting control");
            let Some(Change::Text(row)) = contracts::Row::parse(&line)
                .and_then(|r| r.live(&owners, &kinds, &Default::default()))
            else {
                return Err(format!("Missing split control verdict for {path}"));
            };
            records.push(row);
        }
        for (i, line) in stock::describe(&records, &decorations) {
            records[i] = line;
        }
        self.notes.extend(records.drain(first..));
        Ok(())
    }

    /// Only scalar controls checked by link_split can share a family journal.
    pub(super) fn projected_member(&self, path: &str) -> Option<(&str, &str)> {
        let (owner, control) = self.split.get(path)?;
        let (kind, parent, codec) = control.built.as_ref()?;
        (codec == "Raw48"
            && owner.parent == *parent
            && !owner.displaced
            && !owner.decoration
            && !path.contains('[')
            && !parent.contains('['))
        .then_some((parent, kind))
    }

    pub(super) fn verdicts(&self) -> &[String] {
        &self.notes
    }

    /// A staged image proof replaces the original partial builder verdict.
    pub(super) fn release_window(&mut self, parent: &str) -> Result<(), String> {
        let marker = format!("Partial\tDialog\t{parent}\t");
        let before = self.notes.len();
        self.notes.retain(|line| !line.starts_with(&marker));
        if !self.windows.remove(parent) || before != self.notes.len() + 1 {
            return Err(format!("Missing builder ownership for {parent}"));
        }
        Ok(())
    }

    pub(super) fn direct(&self, path: &str) -> bool {
        self.direct.contains(path)
    }

    pub(super) fn kind(&self, path: &str) -> Option<&'static str> {
        if self.windows.contains(path) {
            Some("Dialog")
        } else if self.split.contains_key(path) {
            Some("Control")
        } else {
            None
        }
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router.widgets.dialogs.extend(self.windows.iter().cloned());
    }

    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        _checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        for body in &self.modules {
            super::install_helper(lines, body);
        }
        report.extend_from_slice(&self.notes);
        Ok(())
    }

    pub(super) fn step(&self, plan: &Plan, row: &Row, index: bool) -> Result<Output, String> {
        if self.windows.contains(&row.path) {
            return surface::Dialog {
                builder: true,
                ..Default::default()
            }
            .emit(plan, row);
        }
        let (owner, c) = self.split.get(&row.path).ok_or("Missing split transfer")?;
        let mut out = match row.phase {
            Phase::Save => {
                let mut out = c.capture(plan, row, &row.key_line)?;
                out.checks.extend(owner.preflight(row, &row.key_line)?);
                out
            }
            Phase::Prepare => c.prepare(plan, row),
            Phase::Refresh => {
                return Ok(Output {
                    code: surface::refresh(row, index),
                    ..Default::default()
                })
            }
            Phase::Restore => return Ok(Output::default()),
        };
        out.code = owner.guard(row, &out.code);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        json!({
            "report":["ProjectedChild48\tControl\tbuttons[i0]\tmenu","SplitChild48\tControl\tlabel\tmenu"],
            "links":[["buttons[i0]","menu",[],"cell(i0)"],["label","menu",[],"c_triggerControlTypeLabel"]],
            "constructed":{
                "report":["Decoration49\tControl\tlabel\tmenu\tLabel\tAnimatedWriteout"],
                "bindings":{"buttons[i0]":["cell(i0)","menu","Raw48"]},
                "grids":{},"samples":{},"steps":[["buttons[i0]"],["label"]],
                "approvals":["Supported\tControl\tbuttons[i0]\tBuilder stock control"]
            }
        })
    }

    #[test]
    fn split_children_keep_their_parent_axis_and_verdict() {
        let mut b = Builders::default();
        b.link_split(&fixture(), &Names::from(["menu".into()]))
            .unwrap();
        let p = Plan {
            expanded: true,
            ..Default::default()
        };
        let emit = |phase| {
            let row = p
                .row(
                    "buttons[i0]",
                    "Control",
                    vec![("i0".into(), "4".into())],
                    phase,
                )
                .unwrap();
            b.step(&p, &row, true).unwrap()
        };
        let save = emit(Phase::Save);
        assert!(save
            .code
            .contains("UMSF48_SaveRaw(k,buttons[i0],menu,cell(i0))"));
        assert!(save
            .checks
            .join("\n")
            .contains("UMSF49_Built(k,0,0,cell(i0),true,true)"));
        assert!(emit(Phase::Prepare).code.contains("UMSF48_PrepareRaw"));
        assert!(b
            .notes
            .iter()
            .any(|r| r.starts_with("Partial\tControl\tlabel\t") && r.contains("Writeout")));
        assert!(b
            .notes
            .iter()
            .any(|r| r == "StockPosition\tControl\tbuttons[i0]"));
    }

    #[test]
    fn split_children_require_a_matching_constructor_and_codec() {
        let mut b = Builders::default();
        assert!(b.link_split(&fixture(), &Names::new()).is_err());
        let mut f = fixture();
        f["constructed"]["bindings"]["buttons[i0]"][2] = json!("Child");
        assert!(b.link_split(&f, &Names::from(["menu".into()])).is_err());
    }
}
