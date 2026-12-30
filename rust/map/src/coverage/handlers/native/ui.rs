//! Direct GUI controls keep the constructor chosen by the Recovery proof.
//! Preparation orders windows ahead of children in transfer::order.
use super::{strings, surface, Module, Names, Output, Schedule};
use ums_galaxy::transfer::{Phase, Plan, Row};

impl Module {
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
            if c.parent.as_ref().is_none_or(|p| !self.private_window(p))
                || c.stage.is_some()
                || c.built.is_some()
                || c.inherited
                || c.worker.is_some()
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
        report.extend(strings(&self.layouts["notes"])?);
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
            lines.push(helper[2].as_str().ok_or("Invalid GUI constructor")?.into());
        }
        report.extend(strings(&d["report"])?);
        Ok(())
    }
}
