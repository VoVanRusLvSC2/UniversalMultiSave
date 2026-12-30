//! Link wait-frame destinations to the precise array cells and windows proved by
//! Recovery. A window may retire its own cell, never the entire shared array.
use super::{
    builders::Builders, names, root, strings, surface, Analysis, Module, Names, Order, Output,
    Router,
};
use std::collections::BTreeMap;
use ums_galaxy::transfer::{art, registry::layout::declaration, Phase, Plan, Routes, Row};
use ums_recovery::analysis::images;

#[derive(Default)]
pub(super) struct Images {
    windows: BTreeMap<String, Vec<String>>,
    cells: BTreeMap<String, art::Cells>,
    defaults: BTreeMap<String, (usize, String)>,
    sequences: Vec<Vec<String>>,
    notes: Vec<String>,
    checks: Vec<String>,
    modules: Vec<String>,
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

impl Images {
    pub(super) fn collect(
        m: &Module,
        ast: &mut Analysis<'_>,
        builders: &mut Builders,
    ) -> Result<Self, String> {
        let pairs = |key: &str| {
            serde_json::from_value::<Vec<(String, String)>>(m.triggers[key].clone())
                .map_err(|e| e.to_string())
        };
        let fixed: Routes = pairs("fixed")?.into_iter().collect();
        let mut frames = vec![];
        for receipt in &m.output.receipts {
            let Some(callback) = fixed.get(&receipt.handle) else {
                continue;
            };
            if receipt.cases.is_empty()
                || !receipt
                    .targets
                    .iter()
                    .any(|(_, (target, child))| *child && target.contains('['))
            {
                continue;
            }
            let (steps, edges) = receipt.targets.iter().cloned().unzip();
            frames.push((
                receipt.owner as usize,
                callback.clone(),
                edges,
                steps,
                receipt.fields.iter().cloned().collect(),
                receipt.cases.clone(),
            ));
        }
        if frames.is_empty() {
            return Ok(Self::default());
        }
        let d = &m.inventory.dialogs;
        let mut report = strings(&d["report"])?;
        report.extend_from_slice(builders.verdicts());
        let mut pending = images::Windows::default();
        for (i, line) in report.iter().enumerate() {
            if let ["Partial", "Dialog", path, _] = line.split('\t').collect::<Vec<_>>().as_slice()
            {
                if builders.kind(path) == Some("Dialog") {
                    pending.0.insert(path.to_string(), i);
                }
            }
        }
        for (path, widget) in &m.linking.widgets {
            if let Some(parent) = widget
                .parent
                .as_ref()
                .filter(|p| pending.0.contains_key(*p))
            {
                if builders.direct(path) {
                    pending.1.insert(path.clone(), parent.clone());
                }
            }
        }
        let fields = &m.inventory.domains.fields;
        let roots = fields.iter().map(|f| root(&f.path).to_owned()).collect();
        let conflicts = names::labels(&roots, &m.output.code)?.into_keys().collect();
        let mut excluded = m.inventory.stock.clone();
        excluded.extend(m.linking.widgets.keys().cloned());
        excluded.extend(m.linking.startup.fields.iter().cloned());
        excluded.extend(m.linking.xml_owners.controls.keys().cloned());
        for rows in [
            &d["live"]["links"],
            &m.empty_ui["steps"],
            &d["captionSteps"],
            &d["live"]["selected"]["steps"],
        ] {
            for row in rows.as_array().into_iter().flatten() {
                if let Some(path) = row[0].as_str() {
                    excluded.insert(path.to_owned());
                }
            }
        }
        excluded.extend(
            d["sharedSteps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| row["path"].as_str().map(String::from)),
        );
        // A registered transfer can own individual constant cells of an array.
        // Exclude the whole declaration before proving the remaining writers.
        let mut occupied: Names = [&d["scalar"], &d["indexed"], &d["scalar"]["retained"]]
            .into_iter()
            .flat_map(|plan| plan["steps"].as_array().into_iter().flatten())
            .filter_map(|row| row[0].as_str().map(declaration))
            .collect();
        occupied.extend(
            m.empty_ui["external"]
                .as_object()
                .into_iter()
                .flat_map(|v| v.keys().cloned()),
        );
        let edges: Names = d["live"]["selected"]["edges"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e[0].as_str().map(String::from))
            .collect();
        excluded.extend(edges.iter().cloned());
        let mut sizes = images::Sizes::new();
        let start = report.len();
        for f in fields {
            let [(axis, width)] = f.axes.as_slice() else {
                continue;
            };
            let path = &f.path;
            if axis != "i0"
                || f.kind != "int"
                || excluded.contains(path)
                || occupied.contains(&declaration(path))
                || !m
                    .inventory
                    .handles
                    .hints
                    .get(&declaration(path))
                    .is_some_and(|k| *k == "Control")
            {
                continue;
            }
            if let Ok(width) = width.parse::<usize>() {
                sizes.insert(path.clone(), width);
                report.push(format!("Partial\tControl\t{path}\tExisting control"));
            }
        }
        if sizes.is_empty() || pending.0.is_empty() {
            return Ok(Self::default());
        }
        let added = report.len();
        let input = images::Inputs {
            builders: pending.0.keys().cloned().collect(),
            windows: pending.clone(),
            frames,
            sizes,
            external: m.linking.imports.clone(),
            excluded,
            conflicts,
            edges,
            startup: pairs("initializers")?
                .into_iter()
                .map(|(_, cb)| cb)
                .collect(),
            report,
        };
        let proof = ast
            .staged_images(m.linking.marker_origin.clone(), input)
            .map_err(|err| format!("{err:?}"))?;
        let mut out = Self {
            cells: proof.cells.into_iter().collect(),
            defaults: proof
                .defaults
                .into_iter()
                .map(|(p, n, v)| (p, (n, v)))
                .collect(),
            sequences: proof.sequences.into_iter().map(|(_, v)| v).collect(),
            checks: proof.checks,
            modules: proof.lines,
            ..Default::default()
        };
        if out.cells.is_empty() {
            return Ok(out);
        }
        for (parent, siblings) in proof.windows {
            builders.release_window(&parent)?;
            out.notes.push(proof.report[pending.0[&parent]].clone());
            out.windows.insert(parent, siblings);
        }
        for line in &proof.report[start..added] {
            if line
                .split('\t')
                .nth(2)
                .is_some_and(|path| out.cells.contains_key(path))
            {
                out.notes.push(line.clone());
            }
        }
        out.notes.extend_from_slice(&proof.report[added..]);
        Ok(out)
    }

    pub(super) fn kind(&self, path: &str) -> Option<&'static str> {
        if self.windows.contains_key(path) {
            Some("Dialog")
        } else {
            self.cells.contains_key(path).then_some("Control")
        }
    }

    pub(super) fn paths(&self) -> Names {
        self.cells.keys().cloned().collect()
    }
    pub(super) fn order(&self, order: &mut Order) {
        order.images.extend_from_slice(&self.sequences);
    }
    pub(super) fn configure(&self, router: &mut Router) {
        router.widgets.dialogs.extend(self.windows.keys().cloned());
    }

    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        if self.cells.is_empty() {
            return Ok(());
        }
        let mut add = |code: &str| {
            if !lines.iter().any(|line| line.trim() == code.trim()) {
                lines.push(code.into());
            }
        };
        if !self.windows.is_empty() {
            add(template!("WindowGraph49"));
            add(template!("PrivateWindow49"));
            add(template!("ImageWindow50"));
        }
        add(template!("ForgetControl"));
        add(template!("StockPosition"));
        add(template!("GraphControl49"));
        add(template!("ImageCell50"));
        for code in &self.modules {
            add(code);
        }
        checks.extend_from_slice(&self.checks);
        report.extend_from_slice(&self.notes);
        Ok(())
    }

    pub(super) fn step(&self, plan: &Plan, row: &Row, index: bool) -> Result<Output, String> {
        let path = &row.path;
        if let Some(siblings) = self.windows.get(path) {
            return surface::Dialog {
                private: true,
                builder: true,
                image_window: true,
                private_children: Some(siblings.clone()),
                ..Default::default()
            }
            .emit(plan, row);
        }
        let cells = self.cells.get(path).ok_or("Missing staged image cells")?;
        let widget = surface::Control::default();
        let mut out = match row.phase {
            Phase::Prepare => widget.prepare(plan, row),
            Phase::Save => widget.capture(plan, row, &row.key_line)?,
            Phase::Refresh => {
                return Ok(Output {
                    code: surface::refresh(row, index),
                    ..Default::default()
                })
            }
            Phase::Restore => return Ok(Output::default()),
        };
        let (code, checks, readback) = art::emit(
            cells,
            path,
            &row.field,
            row.save(),
            &out.code,
            self.defaults.get(path).cloned(),
        );
        out.code = code;
        out.checks.extend(checks);
        out.readback.extend(readback);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_array_keeps_destination_guards_and_independent_parent_checks() {
        let path = "art[i0]";
        let mut images = Images::default();
        images
            .cells
            .insert(path.into(), vec![(1, "alpha".into()), (3, "beta".into())]);
        images
            .defaults
            .insert(path.into(), (4, "c_invalidDialogControlId".into()));
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let emit = |phase| {
            let row = plan
                .row(path, "Control", vec![("i0".into(), "4".into())], phase)
                .unwrap();
            images.step(&plan, &row, true).unwrap()
        };
        let save = emit(Phase::Save);
        assert!(save.code.contains("i0!=1 && i0!=3"));
        assert!(save.code.contains("UMSF50_CellSave(k,art[i0],alpha)"));
        assert_eq!(
            save.checks
                .iter()
                .filter(|line| line.contains("UMSF50_CellRecord"))
                .count(),
            2
        );
        let readback = save.readback.join("\n");
        assert!(readback.contains("art[1],alpha"));
        assert!(readback.contains("art[3],beta"));
        assert!(!readback.contains("art[3],alpha"));
        let prepare = emit(Phase::Prepare);
        assert!(prepare.code.contains("UMSF50_CellRestore(k,art[i0],beta)"));
        assert!(prepare.checks.is_empty());
    }

    #[test]
    fn bound_window_rebuilds_only_its_shell() {
        let mut images = Images::default();
        images
            .windows
            .insert("popup".into(), vec!["left".into(), "right".into()]);
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let emit = |phase| {
            let row = plan.row("popup", "Dialog", vec![], phase).unwrap();
            images.step(&plan, &row, true).unwrap()
        };
        let prepare = emit(Phase::Prepare);
        assert!(prepare.code.contains("UMSF50_ImageWindow(k,popup)"));
        assert!(prepare.code.contains("UMSX_Retire"));
        assert!(!prepare.code.contains("UMSX_UI"));
        let save = emit(Phase::Save);
        assert!(save
            .checks
            .iter()
            .any(|line| line.contains("UMSF49_PrivateOrder")));
    }
}
