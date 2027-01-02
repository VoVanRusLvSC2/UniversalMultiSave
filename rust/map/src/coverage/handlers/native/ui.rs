//! Direct GUI controls keep the constructor chosen by the Recovery proof.
//! Preparation orders windows ahead of children in transfer::order.
use super::{strings, surface, Module, Names, Output, Schedule};
use ums_galaxy::transfer::{Phase, Plan, Row};

use super::{
    builders::Builders, projected::Projected, registered::Registered, shared::Shared,
    staged::Staged,
};

/// Use the same ownership precedence for scheduling, validation and emission.
/// A specialized projection can cover a subset of a generic builder family.
#[derive(Default)]
pub(super) struct Routes {
    pub registered: Registered,
    pub clicks: super::clicks::Clicks,
    pub shared: Shared,
    pub projected: Projected,
    pub builders: Builders,
    pub staged: Staged,
    pub pairs: super::pairs::Pairs,
    pub portraits: super::portraits::Portraits,
    pub images: super::image_cells::Images,
    pub existing: super::existing::Existing,
}

#[derive(Clone, Copy)]
enum Owner {
    Shared,
    Projected,
    Image,
    Click,
    Builder,
    Staged,
    Selection,
    Pair,
}

impl Routes {
    pub fn collect(module: &mut Module, ast: &mut super::Analysis<'_>) -> Result<Self, String> {
        let dialogs = &module.inventory.dialogs;
        let registered = Registered::new(module)?;
        let projected = Projected::collect(dialogs)?;
        let shared = Shared::collect(dialogs)?;
        let mut builders = Builders::collect(module, &projected, &shared)?;
        let staged = Staged::collect(module)?;
        let portraits = super::portraits::Portraits::collect(module)?;
        let images = super::image_cells::Images::collect(module, ast, &mut builders)?;
        let clicks = super::clicks::Clicks::collect(module, &mut builders)?;
        let mut routes = Self {
            pairs: Default::default(),
            clicks,
            portraits,
            images,
            existing: Default::default(),
            registered,
            projected,
            shared,
            builders,
            staged,
        };
        routes.pairs = super::pairs::Pairs::collect(module, ast, &routes)?;
        routes.existing = super::existing::Existing::collect(module, &routes, ast)?;
        Ok(routes)
    }
    fn resolve(&self, path: &str) -> Option<(Owner, &str)> {
        self.shared
            .kind(path)
            .map(|k| (Owner::Shared, k))
            .or_else(|| self.projected.kind(path).map(|k| (Owner::Projected, k)))
            .or_else(|| self.images.kind(path).map(|k| (Owner::Image, k)))
            .or_else(|| self.clicks.kind(path).map(|k| (Owner::Click, k)))
            .or_else(|| self.builders.kind(path).map(|k| (Owner::Builder, k)))
            .or_else(|| self.staged.kind(path).map(|k| (Owner::Staged, k)))
            .or_else(|| self.portraits.kind(path).map(|k| (Owner::Selection, k)))
            .or_else(|| self.pairs.kind(path).map(|k| (Owner::Pair, k)))
    }
    pub fn kind(&self, path: &str) -> Option<&str> {
        self.resolve(path).map(|(_, kind)| kind)
    }

    /// The field's declared kind stays the same when a constructor replaces
    /// a surviving-only reference. Their saved records are incompatible.
    pub fn codec(&self, module: &Module, path: &str) -> &'static str {
        if self.registered.owns(path) {
            return "registered";
        }
        match self.resolve(path).map(|(owner, _)| owner) {
            Some(Owner::Shared) => "shared",
            Some(Owner::Projected) => self.projected.codec(path),
            Some(Owner::Image) => "image",
            Some(Owner::Click) => "click",
            Some(Owner::Builder) => "builder",
            Some(Owner::Staged) => "staged",
            Some(Owner::Selection) => "selection",
            Some(Owner::Pair) if self.pairs.history => "pair-history",
            Some(Owner::Pair) => "pair",
            None if self.existing.builders.contains(path) => "builder",
            None if self.existing.menu_button(path) => "startup-menu-v1",
            None if module.direct_widget(path) => "direct",
            None if self.existing.kind(path).is_some() => self.existing.codec(path),
            None => "external",
        }
    }

    pub fn step(
        &self,
        module: &Module,
        plan: &Plan,
        row: &Row,
        index: bool,
    ) -> Result<Output, String> {
        if let Some(out) = self.registered.step(row, index) {
            return Ok(out);
        }
        let path = &row.path;
        match self.resolve(path).map(|(owner, _)| owner) {
            Some(Owner::Shared) => self.shared.step(row, index),
            Some(Owner::Projected) => self.projected.step(plan, row, index),
            Some(Owner::Image) => self.images.step(plan, row, index),
            Some(Owner::Click) => self.clicks.step(plan, row, index),
            Some(Owner::Builder) => self.builders.step(plan, row, index),
            Some(Owner::Staged) => self.staged.step(module, plan, row, index),
            Some(Owner::Selection) => self.portraits.step(plan, row, index),
            Some(Owner::Pair) => self.pairs.step(plan, row, index),
            None if !module.direct_widget(path) && self.existing.kind(path).is_some() => {
                self.existing.step(plan, row, index)
            }
            None => self
                .existing
                .guard_menu(row, module.widget_step(plan, row, index)?),
        }
    }
}
impl Module {
    pub(super) fn direct_widget(&self, path: &str) -> bool {
        self.linking.xml_owners.controls.contains_key(path)
            || self.linking.startup.fields.contains(path)
            || self.linking.widgets.contains_key(path)
            || self.private_window(path)
    }
    pub(super) fn private_window(&self, path: &str) -> bool {
        let d = &self.inventory.dialogs;
        d["private"]
            .as_array()
            .is_some_and(|v| v.iter().any(|k| k == path))
            && d["helpers"]
                .as_array()
                .is_some_and(|v| v.iter().any(|h| h[0] == path && h[1] == "Dialog"))
    }
    pub(super) fn widget_step(
        &self,
        plan: &Plan,
        row: &Row,
        index: bool,
    ) -> Result<Output, String> {
        if row.phase == Phase::Refresh {
            return Ok(Output {
                code: surface::refresh(row, index),
                ..Default::default()
            });
        }
        if row.kind == "Dialog" {
            return surface::Dialog {
                builder: true,
                private: true,
                ..Default::default()
            }
            .emit(plan, row);
        }
        let ordinary = surface::Control::default();
        let c = if let Some(layout) = self.linking.xml_owners.controls.get(&row.path) {
            layout
        } else if self.linking.startup.fields.contains(&row.path) {
            &ordinary
        } else {
            self.linking
                .widgets
                .get(&row.path)
                .ok_or("Missing child constructor")?
        };
        match row.phase {
            Phase::Prepare => Ok(c.prepare(plan, row)),
            Phase::Save => c.capture(plan, row, &row.key_line),
            Phase::Refresh => Ok(Output {
                code: surface::refresh(row, index),
                ..Default::default()
            }),
            Phase::Restore => Ok(Output::default()),
        }
    }
    pub(super) fn install_widgets(
        &self,
        schedule: &Schedule,
        ui: &Routes,
        lines: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        if !schedule
            .fields
            .iter()
            .any(|f| matches!(f.kind.as_str(), "Control" | "Dialog"))
        {
            return Ok(());
        }
        let d = &self.inventory.dialogs;
        for (path, c) in &self.linking.widgets {
            if ui.builders.direct(path) || ui.kind(path).is_some() || ui.registered.owns(path) {
                continue;
            }
            if (c.worker.is_none() && c.parent.as_ref().is_none_or(|p| !self.private_window(p)))
                || c.stage.is_some()
                || c.built.is_some()
                || c.inherited
            {
                return Err(format!("Missing specialized UI dependencies for {path}"));
            }
        }
        for path in self.linking.xml_owners.controls.keys() {
            if self.linking.widgets.contains_key(path) || self.linking.startup.fields.contains(path)
            {
                return Err(format!("Conflicting control constructors for {path}"));
            }
        }
        let mut seen = Names::new();
        for module in strings(&d["modules"])?
            .into_iter()
            .chain(strings(&self.layouts["modules"])?)
        {
            if seen.insert(module.clone()) {
                lines.push(module);
            }
        }
        lines.extend(strings(&self.layouts["helpers"])?);
        report.extend_from_slice(&self.linking.xml_owners.notes);
        if !self.linking.widgets.is_empty() {
            lines.push(
                include_str!("../../../../../../src/ums_scenario/galaxy/ChildPresence48.galaxy")
                    .into(),
            );
        }
        for helper in d["helpers"]
            .as_array()
            .ok_or("Missing UI helper registry")?
        {
            if helper[1] == "Dialog"
                && helper[0]
                    .as_str()
                    .is_some_and(|p| ui.existing.replaced_builder(p))
            {
                continue;
            }
            lines.push(helper[2].as_str().ok_or("Invalid GUI constructor")?.into());
        }
        report.extend(strings(&d["report"])?);
        Ok(())
    }
}

// The preliminary dialog plan and the final transfer can describe the same
// route. Join only those two matching rows. Keep duplicate routes within a
// phase and conflicting owners visible to the packed verifier.
pub(super) fn append_transfers(report: &mut Vec<String>, rows: Vec<String>) {
    let mut preliminary: Names = report
        .iter()
        .filter(|s| {
            s.starts_with("ChildPresence48\tControl\t") || s.starts_with("StockPosition\tControl\t")
        })
        .cloned()
        .collect();
    report.extend(rows.into_iter().filter(|line| !preliminary.remove(line)));
}

#[test]
fn join_matching_presence_across_phases_only() {
    let a = "ChildPresence48\tControl\tbutton\tpanel".to_string();
    let b = "ChildPresence48\tControl\tbutton\tother".to_string();
    let c = "ChildPresence48\tControl\tlabel\tpanel".to_string();
    let mut rows = vec![a.clone()];
    append_transfers(&mut rows, vec![a.clone(), b.clone(), c.clone()]);
    assert_eq!(rows, [a.clone(), b, c]);
    let mut repeated = vec![a.clone()];
    append_transfers(&mut repeated, vec![a.clone(), a.clone()]);
    assert_eq!(repeated, [a.clone(), a]);
}

#[test]
fn join_matching_stock_positions_across_phases_only() {
    let position = "StockPosition\tControl\tlabel".to_string();
    let staged = "StagedPosition\tControl\tlabel".to_string();
    let mut rows = vec![position.clone()];
    append_transfers(
        &mut rows,
        vec![position.clone(), staged.clone(), position.clone()],
    );
    assert_eq!(rows, [position.clone(), staged, position]);
}
