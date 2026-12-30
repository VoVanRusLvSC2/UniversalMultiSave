//! Native panels are startup-only, factory-created controls. The original
//! constructor creates the panel in each session. The bank restores its
//! mapped geometry and rejects a missing, replaced or reparented handle.
use super::super::{Analysis, Module};
use super::Projected;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::domains::root,
    source::{mask, View},
    transfer::{
        pipeline::{Pipeline, Program},
        surface::{Panel, Position},
        Names, Phase,
    },
};
use ums_recovery::{query::Session, Scalar};

type Requests = BTreeMap<String, Request>;
type Proof = (String, usize, Vec<String>);

struct Request {
    maker: String,
    parent: String,
    slot: usize,
    callback: String,
    trigger: String,
    preset: String,
}

fn callbacks(triggers: &Value) -> HashMap<&str, &str> {
    let report = triggers["report"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut selected = HashMap::new();
    for row in triggers["fixed"].as_array().into_iter().flatten() {
        let (Some(trigger), Some(callback)) = (row[0].as_str(), row[1].as_str()) else {
            continue;
        };
        let prefix=format!("Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit.");
        if report
            .iter()
            .filter(|line| line.as_str().is_some_and(|s| s.starts_with(&prefix)))
            .count()
            == 1
        {
            selected
                .entry(callback)
                .and_modify(|v| *v = None)
                .or_insert(Some(trigger));
        }
    }
    selected
        .into_iter()
        .filter_map(|(k, v)| v.map(|trigger| (k, trigger)))
        .collect()
}

fn candidates(
    widgets: &Value,
    callbacks: &HashMap<&str, &str>,
    eligible: &BTreeMap<&str, &str>,
    fixed: &Value,
) -> Requests {
    let mut counts = HashMap::<_, usize>::new();
    for r in widgets["registrations"].as_array().into_iter().flatten() {
        if let Some(path) = r[0].as_str() {
            *counts.entry(path).or_default() += 1;
        }
    }
    let mut requests = Requests::new();
    for row in widgets["helperControls"].as_array().into_iter().flatten() {
        let (Some(field), Some(maker), Some(slot), Some(callback)) = (
            row[0].as_str(),
            row[1].as_str(),
            row[2]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .and_then(|n| n.checked_sub(1)),
            row[6].as_str(),
        ) else {
            continue;
        };
        let (Some(&parent), Some(&trigger)) = (eligible.get(field), callbacks.get(callback)) else {
            continue;
        };
        // The helper argument may be a local alias. The projected owner
        // is the canonical binding already checked by UMSF48_LiveOwner.
        if counts.get(field) != Some(&1) {
            continue;
        }
        let mut certificates = fixed
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r[0] == parent);
        let Some(cert) = certificates.next() else {
            continue;
        };
        if certificates.next().is_some() {
            continue;
        }
        // A preset constructor may be used in the very same callback.
        // Another startup handler must already have published its window.
        let preset = if cert[1][0] == callback && cert[1][1] == trigger {
            cert[2].as_str().unwrap_or_default()
        } else {
            ""
        };
        requests.insert(
            field.into(),
            Request {
                maker: maker.into(),
                parent: parent.into(),
                slot,
                callback: callback.into(),
                trigger: trigger.into(),
                preset: preset.into(),
            },
        );
    }
    requests
}

fn analyze(ast: &Analysis<'_>, source: &str, requests: &Requests) -> Result<Vec<Proof>, String> {
    let mut parser = Session::new(ast.frontend.bundle("native_panels")?, true);
    let source = if source.contains("/*") {
        mask(source, View::Recovery)
    } else {
        source.into()
    };
    let args = requests
        .iter()
        .map(|(field, r)| {
            json!([field, r.maker, r.slot, r.callback, r.trigger, r.parent, r.preset])
        })
        .collect::<Vec<_>>();
    let raw = parser
        .analyze(
            ast.cache,
            ast.policy,
            "umsNativePanels",
            &[
                Scalar::Text(source),
                Scalar::Text(Value::Array(args).to_string()),
            ],
        )
        .map_err(|e| format!("{e:?}"))?;
    match raw {
        Scalar::Text(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
        _ => Err("Invalid native panel ownership query".into()),
    }
}

fn pending(field: &str, parent: &str) -> String {
    format!("Partial\tControl\t{field}\tCheck parent {parent} on surviving handles. No independent control constructor proven.")
}

impl Projected {
    pub(in super::super) fn bind_native_panels(
        &mut self,
        module: &Module,
        ast: &Analysis<'_>,
    ) -> Result<Vec<String>, String> {
        let imports = &module.linking.imports;
        let mut eligible = BTreeMap::new();
        for (field, (owner, control)) in &self.controls {
            let parent = &owner.parent;
            if field.contains('[')
                || imports.contains(root(field))
                || owner.kind.is_some()
                || owner.displaced
                || control.panel.is_some()
                || control.position.is_some()
                || !self.windows.get(parent).is_some_and(|w| w.fixed)
            {
                continue;
            }
            if self.notes.contains(&pending(field, parent)) {
                eligible.insert(field.as_str(), parent.as_str());
            }
        }
        if eligible.is_empty() {
            return Ok(vec![]);
        }
        let callbacks = callbacks(&module.triggers);
        if callbacks.is_empty() {
            return Ok(vec![]);
        }
        let source = &module.linking.marker_origin;
        let tree = ast.project_tree(source).map_err(|e| format!("{e:?}"))?;
        if tree["errors"]
            .as_array()
            .is_none_or(|rows| !rows.is_empty())
        {
            return Ok(vec![]);
        }
        let fixed = &module.inventory.dialogs["live"]["startup"]["fixed"];
        let requests = candidates(&tree["widgets"], &callbacks, &eligible, fixed);
        if requests.is_empty() {
            return Ok(vec![]);
        }
        let proofs = analyze(ast, source, &requests)?;
        self.install_native_panels(requests, proofs, imports)
    }

    fn install_native_panels(
        &mut self,
        mut requests: Requests,
        proofs: Vec<Proof>,
        imports: &Names,
    ) -> Result<Vec<String>, String> {
        let mut records = vec![];
        for (field, writes, names) in proofs {
            let request = requests
                .remove(&field)
                .ok_or("Unknown or duplicate panel certificate")?;
            if names.iter().any(|name| imports.contains(name)) {
                continue;
            }
            let Request {
                parent,
                maker,
                callback,
                trigger,
                ..
            } = request;
            let position = format!("StockPosition\tControl\t{field}");
            let dependency = format!("FixedWindow49\tDialog\t{parent}\t");
            let parent_check = format!("LiveOwnerCheck\tControl\t{field}\t{parent}");
            let expected = pending(&field, &parent);
            let one = |key: &str| self.notes.iter().filter(|l| *l == key).count() == 1;
            if !one(&expected)
                || !one(&parent_check)
                || self.notes.contains(&position)
                || self
                    .notes
                    .iter()
                    .filter(|l| l.starts_with(&dependency))
                    .count()
                    != 1
            {
                return Err(format!("Conflicting native panel dependencies for {field}"));
            }
            let (_, control) = self
                .controls
                .get_mut(&field)
                .ok_or("Missing projected native panel")?;
            control.panel = Some(("\"\"".into(), Panel::Native));
            control.position = Some(Position::default());
            let record = format!(
                "NativePanel50\t{field}\t{parent}\t{maker}\t{callback}\t{trigger}\t{writes}"
            );
            let at = self
                .notes
                .iter()
                .position(|l| l == &expected)
                .ok_or("Missing native panel candidate")?;
            self.notes[at]=format!("Supported\tControl\t{field}\tFixed native panel under {parent}. Type, parent, presence and mapped dimensions and offsets checked.");
            self.notes.push(position);
            self.notes.push(record.clone());
            records.push(record);
        }
        if !records.is_empty() {
            self.modules.extend([
                include_str!("../../../../../../src/ums_scenario/galaxy/StartupPosition48.galaxy")
                    .into(),
                include_str!("../../../../../../src/ums_scenario/galaxy/StockPosition.galaxy")
                    .into(),
                include_str!("../../../../../../src/ums_scenario/galaxy/NativePanel50.galaxy")
                    .into(),
            ]);
        }
        Ok(records)
    }

    // An array slot is certified by StartupRoot50 and StartupPresence50
    // instead of the scalar FixedWindow49 record. Keep the two contracts
    // distinct, while using the same native panel checks in every phase.
    pub(in super::super) fn bind_startup_panel(
        &mut self,
        path: &str,
        root: &str,
    ) -> Result<(), String> {
        let parent = self
            .persistent_parent(path)
            .ok_or("Missing permanent panel owner")?
            .to_owned();
        let pending = pending(path, &parent);
        let live = format!("LiveOwnerCheck\tControl\t{path}\t{parent}");
        let mut sites = self
            .notes
            .iter()
            .enumerate()
            .filter(|(_, r)| **r == pending);
        let (i, _) = sites.next().ok_or("Missing permanent panel proposal")?;
        if sites.next().is_some()
            || self.notes.iter().filter(|r| **r == live).count() != 1
            || !self.pending_window(root)
            || path.contains('[')
        {
            return Err(format!("Conflicting permanent panel {path}"));
        }
        let (_, control) = self
            .controls
            .get_mut(path)
            .ok_or("Missing permanent panel")?;
        control.panel = Some(("\"\"".into(), Panel::Native));
        control.position = Some(Position::default());
        self.modules.extend([
            include_str!("../../../../../../src/ums_scenario/galaxy/StartupPosition48.galaxy")
                .into(),
            include_str!("../../../../../../src/ums_scenario/galaxy/StockPosition.galaxy").into(),
            include_str!("../../../../../../src/ums_scenario/galaxy/NativePanel50.galaxy").into(),
        ]);
        self.notes[i]=format!("Supported\tControl\t{path}\tStartup panel under {parent}. Type, parent, presence and mapped dimensions and offsets checked.");
        self.notes.push(format!("StockPosition\tControl\t{path}"));
        self.notes
            .push(format!("StartupPanel51\tControl\t{path}\t{parent}\t{root}"));
        Ok(())
    }

    /// Check the emitted owner test, mapped capture, prepare and readback
    /// together. A different UI route must not inherit a panel's verdict.
    pub(in super::super) fn verify_native_panels(
        &self,
        pipeline: &Pipeline<'_>,
        body: &Program,
    ) -> Result<(), String> {
        for path in self.retained.keys() {
            let mut fields = pipeline.schedule.fields.iter().filter(|f| f.path == *path);
            let field = fields.next().ok_or("Missing projected startup window")?;
            if fields.next().is_some() || field.kind != "Dialog" {
                return Err(format!("Ambiguous projected startup window {path}"));
            }
            for phase in [Phase::Save, Phase::Prepare, Phase::Restore] {
                let row = pipeline
                    .plan
                    .row(path, "Dialog", field.axes.clone(), phase)?;
                let expected = self.step(pipeline.plan, &row, pipeline.setup.index_controls)?;
                if !body.confirms(pipeline, &row, &expected)? {
                    return Err(format!("Incomplete projected {phase:?} for {path}"));
                }
            }
        }
        for (path, (_, control)) in &self.controls {
            let persistent = self.persistent.contains_key(path);
            if !persistent && !matches!(&control.panel, Some((_, Panel::Native))) {
                continue;
            }
            let mut fields = pipeline.schedule.fields.iter().filter(|f| f.path == *path);
            let Some(field) = fields.next() else {
                return Err(format!("Missing startup control {path}"));
            };
            if field.kind != "Control"
                || field.axes.len() != usize::from(persistent && path.ends_with("[i0]"))
                || fields.next().is_some()
            {
                return Err(format!("Missing or ambiguous panel {path}"));
            }
            for phase in [Phase::Save, Phase::Prepare] {
                let row = pipeline
                    .plan
                    .row(path, "Control", field.axes.clone(), phase)?;
                let out = self.step(pipeline.plan, &row, pipeline.setup.index_controls)?;
                if !body.confirms(pipeline, &row, &out)?
                    || (row.save() && !body.unique_guards(&out))
                {
                    return Err(format!(
                        "Incomplete native panel {phase:?} transfer for {path}"
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::transfer::{
        closing::Closing,
        owners::Owner,
        phases::Setup,
        pipeline::{Field, Schedule},
        router::Router,
        surface::Control,
        Plan,
    };

    #[test]
    fn ambiguous_publications_or_non_startup_events_cannot_prove_lifetime() {
        let mut triggers = json!({"fixed":[["boot","onBoot"]],"report":[
         "Supported\ttrigger\tboot\tSingle startup binding onBoot, TriggerAddEventMapInit. Checked."
        ]});
        let mut widgets = json!({"helperControls":[["panel","factory",1,"local",1,2,"onBoot"]],"registrations":[["panel"]]});
        let eligible = BTreeMap::from([("panel", "window")]);
        let fixed = json!([["window", ["onBoot", "boot"], "makeWindow"]]);
        let select = |data: &Value, t: &Value| candidates(data, &callbacks(t), &eligible, &fixed);
        let requests = select(&widgets, &triggers);
        assert_eq!(requests["panel"].preset, "makeWindow");
        assert_eq!(requests["panel"].slot, 0);
        widgets["registrations"] = json!([["panel"], ["panel"]]);
        assert!(select(&widgets, &triggers).is_empty());
        widgets["registrations"] = json!([["panel"]]);
        triggers["report"]=json!(["Supported\ttrigger\tboot\tSingle startup binding onBoot, TriggerAddEventTimePeriodic. Checked."]);
        assert!(select(&widgets, &triggers).is_empty());
    }

    fn request() -> Requests {
        BTreeMap::from([(
            "panel".into(),
            Request {
                maker: "factory".into(),
                slot: 0,
                callback: "onBoot".into(),
                trigger: "boot".into(),
                parent: "window".into(),
                preset: "".into(),
            },
        )])
    }
    fn projected() -> Projected {
        let mut ui = Projected {
            notes: vec![
                pending("panel", "window"),
                "FixedWindow49\tDialog\twindow\tpreset\tonBoot\tboot".into(),
                "LiveOwnerCheck\tControl\tpanel\twindow".into(),
            ],
            ..Default::default()
        };
        ui.controls.insert(
            "panel".into(),
            (
                Owner {
                    parent: "window".into(),
                    ..Default::default()
                },
                Control::default(),
            ),
        );
        ui
    }

    #[test]
    fn includes_and_missing_owner_guards_retain_the_original_verdict() {
        let mut ui = projected();
        let proofs = vec![("panel".into(), 1, vec!["factory".into()])];
        let imports = Names::from(["factory".into()]);
        assert!(ui
            .install_native_panels(request(), proofs.clone(), &imports)
            .unwrap()
            .is_empty());
        assert!(ui.controls["panel"].1.panel.is_none());
        ui.notes.pop();
        assert!(ui
            .install_native_panels(request(), proofs, &Names::new())
            .is_err());
    }

    #[test]
    fn panel_requires_preflight_restore_and_readback() {
        let mut ui = projected();
        ui.install_native_panels(request(), vec![("panel".into(), 2, vec![])], &Names::new())
            .unwrap();
        let schedule = Schedule {
            fields: vec![Field {
                path: "panel".into(),
                kind: "Control".into(),
                axes: vec![],
            }],
            common: vec![0],
            prepare: vec![0],
            bounds: Default::default(),
            branches: Default::default(),
            live: Default::default(),
            images: Default::default(),
        };
        let pipeline = Pipeline {
            plan: &Plan {
                expanded: true,
                ..Default::default()
            },
            schedule: &schedule,
            setup: &Setup::default(),
            closing: &Closing {
                labels: [("k".into(), "ums_key".into())].into(),
                ..Default::default()
            },
            router: &Router::default(),
        };
        let mut body = pipeline
            .compile(vec![], vec![], vec![], |site, _| {
                ui.step(pipeline.plan, site.row, false)
            })
            .unwrap();
        ui.verify_native_panels(&pipeline, &body).unwrap();
        assert!(body.lines.iter().any(|s| s.contains("UMSF50_NativePanel(")
            && s.contains("UMSX_StockPosition47(")
            && s.contains("UMSF48_LiveOwner(")));
        let checks = std::mem::take(&mut body.checks);
        assert!(ui.verify_native_panels(&pipeline, &body).is_err());
        body.checks = checks;
        let readback = std::mem::take(&mut body.readback);
        assert!(ui.verify_native_panels(&pipeline, &body).is_err());
        body.readback = readback;
        body.lines
            .retain(|l| !l.contains("UMSX_Control(ums_key,panel,false)"));
        assert!(ui.verify_native_panels(&pipeline, &body).is_err());
    }
}
