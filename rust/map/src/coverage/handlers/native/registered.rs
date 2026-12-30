//! Bind the AST-backed transfers to their exact storage projections. Registered
//! steps already own their loops, key generation, and per-cell preflight.
use super::{strings, Field, Hooks, Module, Names, Order, Output, Router, Setup, World};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::{factories::expand, policy},
    transfer::{registered::fades::Fades, registry::layout::declaration, Fields, Phase, Row},
};

#[derive(Default)]
pub(super) struct Registered {
    fields: HashMap<String, Fields>,
    steps: HashMap<String, [String; 8]>,
    groups: Vec<Vec<String>>,
    siblings: Vec<(usize, Vec<String>)>,
    checks: Vec<String>,
    notes: Vec<String>,
    modules: Vec<String>,
    shells: Vec<String>,
    isolated: bool,
    observed: bool,
    reset: bool,
    fades: bool,
    pub links: Vec<String>,
    pub readback: Vec<String>,
}

impl Registered {
    pub fn new(module: &Module) -> Result<Self, String> {
        let d = &module.inventory.dialogs;
        let scalar = &d["scalar"];
        let retained = &scalar["retained"];
        let private = &module.panels.registered;
        let mut out = Self::default();
        let mut fades = Fades::default();
        let mut selected = Fields::new();
        let mut occupied = Names::new();
        out.notes.extend(
            module
                .output
                .notes
                .iter()
                .chain(&module.output.runtime.frames.notes)
                .filter(|s| s.starts_with("WaitControl48\t"))
                .cloned(),
        );
        if !retained.is_null() {
            fades.isolated =
                serde_json::from_value(retained["isolated"].clone()).map_err(|e| e.to_string())?;
            out.checks = strings(&retained["checks"])?;
            out.readback = strings(&retained["verification"])?;
            out.links = strings(&retained["links"])?;
            out.shells = retained["signatures"]
                .as_object()
                .ok_or("Missing panel signatures")?
                .keys()
                .cloned()
                .collect();
            out.shells.sort();
        }
        let mut families = Names::new();
        for (plan, retained) in [(scalar, false), (&d["indexed"], false), (retained, true)] {
            if plan.is_null() {
                continue;
            }
            let mut group = vec![];
            let steps: Vec<[String; 8]> =
                serde_json::from_value(plan["steps"].clone()).map_err(|e| e.to_string())?;
            for step in steps {
                let path = &step[0];
                families.insert(declaration(path));
                if path
                    .rsplit_once('[')
                    .is_some_and(|(_, x)| x.trim_end_matches(']').parse::<usize>().is_ok())
                {
                    occupied.insert(path.clone());
                }
                if retained {
                    if !fades.isolated.contains_key(path) {
                        fades.observed.insert(path.clone());
                    }
                } else {
                    fades.factories.insert(path.clone());
                }
                group.push(path.clone());
                if !step[6].is_empty() {
                    out.links.push(step[6].clone());
                }
                if out.steps.insert(path.clone(), step).is_some() {
                    return Err("Duplicate registered UI transfer".into());
                }
            }
            if group.len() > 1 {
                out.groups.push(group);
            }
            out.notes.extend(
                strings(&plan["report"])?
                    .into_iter()
                    .filter(|s| !s.starts_with("WidgetFadeHold\t")),
            );
        }
        if out.steps.is_empty() {
            return Ok(out);
        }
        let mut source = vec![];
        for f in &module.inventory.domains.fields {
            let key = declaration(&f.path);
            if !families.contains(&key) {
                continue;
            }
            let kind = module
                .inventory
                .handles
                .hints
                .get(&key)
                .map(|k| k.to_string())
                .unwrap_or_else(|| f.kind.clone());
            if !matches!(kind.as_str(), "Dialog" | "Control") {
                return Err(format!("Missing registered UI type for {}", f.path));
            }
            source.push(policy::Field {
                path: f.path.clone(),
                kind,
                axes: f.axes.clone(),
            });
        }
        let names = source.iter().map(|f| f.path.clone()).collect();
        let projection = expand(&source, &names, &occupied)?;
        fades.gaps = projection
            .fallback
            .keys()
            .filter(|p| !private.slots.evidence.direct.contains(&declaration(p)))
            .cloned()
            .collect();
        let mut seen = Names::new();
        let mut retained_fields = Fields::new();
        for (i, literal) in projection.cells {
            let f = &source[i];
            let axes = if literal.is_some() {
                vec![]
            } else {
                f.axes.clone()
            };
            let path = literal.unwrap_or_else(|| f.path.clone());
            if !out.steps.contains_key(&path) || !seen.insert(path.clone()) {
                return Err(format!("Incomplete registered UI projection for {path}"));
            }
            let field = (path.clone(), f.kind.clone(), axes);
            if !fades.factories.contains(&path) {
                retained_fields.push(field.clone());
            }
            out.fields
                .entry(f.path.clone())
                .or_default()
                .push(field.clone());
            selected.push(field);
        }
        if seen.len() != out.steps.len() {
            return Err("Registered UI transfer without storage".into());
        }
        out.isolated = !fades.isolated.is_empty();
        out.observed = !fades.observed.is_empty() || !fades.factories.is_empty();
        if !scalar.is_null() {
            let guards = strings(&scalar["guards"])?;
            out.reset = !guards.is_empty();
            out.checks.extend(guards);
            out.notes.extend_from_slice(&private.factories.notes);
            out.notes.extend_from_slice(&private.layers.0);
            for (name, owner) in &private.links {
                out.notes
                    .push(format!("RelativeWindow48\tDialog\t{name}\t{owner}"));
            }
            for (name, owner, low, high, _) in &private.repairs {
                let path = name.replace("[]", "[i0]");
                out.notes.push(format!(
                    "LoopRepair50\tControl\t{path}\t{owner}\t{low}\t{high}"
                ));
            }
            for (name, owner) in &private.delayed {
                out.notes
                    .push(format!("DelayedFactory48\tControl\t{name}\t{owner}"));
            }
            for (owner, _, _, children, _) in &module.panels.variants {
                for name in children {
                    out.notes
                        .push(format!("DelayedFactory48\tControl\t{name}\t{owner}"));
                }
            }
            for (callback, local, owner, name, calls) in &module.panels.labels {
                out.notes.push(format!(
                    "DelayedLabel50\t{owner}\t{name}\t{callback}\t{local}\t{}",
                    calls.join(",")
                ));
            }
            out.siblings = private
                .siblings
                .iter()
                .cloned()
                .enumerate()
                .filter(|(_, group)| group.iter().all(|p| fades.factories.contains(p)))
                .collect();
        }
        fades.slots = private
            .slots
            .evidence
            .plan(
                &retained_fields,
                &fades.observed,
                &fades.isolated,
                &fades.gaps,
                &Names::new(),
            )?
            .slots;
        if let Some((code, notes)) = fades.emit(&selected)? {
            out.modules.push(code);
            out.notes.extend(notes);
            out.fades = true;
        }
        out.verdicts(&source)?;
        out.dependencies(module)?;
        Ok(out)
    }
    // One verdict per original AST field. Literal cells only promote their
    // family when the verifier recognizes the matching guarded complement.
    fn verdicts(&mut self, source: &[policy::Field]) -> Result<(), String> {
        use ums_galaxy::transfer::registry::coverage::{self, Controls, Windows};
        let mut controls = Controls::new();
        let mut windows = Windows::new();
        for row in &self.notes {
            let mut fields = row.split('\t');
            let role = fields.next();
            if !matches!(role, Some("RegisteredControl49" | "RegisteredWindow49")) {
                continue;
            }
            let columns = fields.collect::<Vec<_>>();
            match columns.as_slice() {
                ["Control", path, parent, native, effects]
                    if role == Some("RegisteredControl49") && self.steps.contains_key(*path) =>
                {
                    if controls
                        .insert(
                            (*path).into(),
                            ((*native).into(), (*parent).into(), (*effects).into()),
                        )
                        .is_some()
                    {
                        return Err(format!("Repeated control ownership {path}"));
                    }
                }
                ["Dialog", path, effects]
                    if role == Some("RegisteredWindow49") && self.steps.contains_key(*path) =>
                {
                    if windows.insert((*path).into(), (*effects).into()).is_some() {
                        return Err(format!("Repeated dialog ownership {path}"));
                    }
                }
                _ => return Err(format!("Invalid registered UI contract {row}")),
            }
        }
        let mut slots = Vec::new();
        for field in source {
            slots.push((self.notes.len(), field.kind.clone(), field.path.clone()));
            self.notes.push(format!(
                "Partial\t{}\t{}\tRegistered UI",
                field.kind, field.path
            ));
        }
        let (updates, _) = coverage::finalize(&self.notes, &slots, &controls, &windows)?;
        for (i, row) in updates {
            self.notes[i] = row;
        }
        Ok(())
    }

    // Resolve helper dependencies from the transfer emitter's call sites.
    // Avoid re-installing modules shared with GUI controls or XML layouts.
    fn dependencies(&mut self, module: &Module) -> Result<(), String> {
        let d = &module.inventory.dialogs;
        let mut existing = strings(&d["modules"])?;
        existing.extend(strings(&module.layouts["modules"])?);
        let mut called = Names::new();
        for code in self.steps.values().flat_map(|s| &s[1..7]) {
            let mut last = "";
            for token in ums_galaxy::tokens(code) {
                let word = token.map_err(|e| e.to_string())?.text;
                if word == "(" && last.starts_with("UMS") {
                    called.insert(last.to_owned());
                }
                last = word;
            }
        }
        macro_rules! helper {
            ($name:literal) => {{
                let body = include_str!(concat!(
                    "../../../../../../src/ums_scenario/galaxy/",
                    $name,
                    ".galaxy"
                ));
                if !existing.iter().any(|m| m.trim() == body.trim()) {
                    self.modules.push(body.to_owned());
                }
            }};
        }
        if called.contains("UMSL48_OwnedReadback") {
            helper!("OwnedReadback48");
        }
        if called.contains("UMSX_StockPosition47") {
            helper!("StockPosition");
        }
        if called.contains("UMSL48_HasOffsets") {
            helper!("WidgetOffsets48");
        }
        if called.contains("UMSL48_CheckArtwork") {
            helper!("WidgetArtwork48");
        }
        if called.contains("UMSL48_CheckContent") {
            helper!("WidgetContent48");
        }
        if called.contains("UMSX_CheckStartupImage47") {
            helper!("CheckStartupImage");
        }
        if called.contains("UMSF49_SaveEmptyWindow") {
            helper!("RegisteredWindow49");
        }
        if called.contains("UMSF50_RelativeHost") {
            helper!("RelativeHost50");
        }
        if called.contains("UMSF49_SampleRecord") {
            helper!("StockSample49");
        }
        if called.contains("UMSF50_ListCapture") {
            helper!("RegisteredList50");
        }
        if called.contains("UMSF49_Registered") {
            helper!("GraphControl49");
        }
        if called.contains("UMSP49_Transfer") {
            // The GUI constructor pass may already own the implementation,
            // but panel repair is emitted before the constructors.
            if existing.iter().any(|m| {
                m.trim()
                    == include_str!(
                        "../../../../../../src/ums_scenario/galaxy/ForgetControl.galaxy"
                    )
                    .trim()
            }) {
                self.modules
                    .push("void UMSL47_ForgetControl(int id);".into());
            } else {
                helper!("ForgetControl");
            }
            helper!("PanelRepair49");
            helper!("PanelAudit50");
            helper!("PanelSeats50");
            self.modules
                .extend(strings(&d["scalar"]["retained"]["surfaces"])?);
        }
        Ok(())
    }

    pub fn owns(&self, path: &str) -> bool {
        self.fields.contains_key(path) || self.steps.contains_key(path)
    }

    pub fn project(&self, path: &str, fields: &mut Vec<Field>) -> Result<bool, String> {
        let Some(rows) = self.fields.get(path) else {
            return Ok(false);
        };
        for (path, kind, axes) in rows {
            fields.push(Field {
                path: path.clone(),
                kind: kind.clone(),
                axes: axes.clone(),
            });
        }
        Ok(true)
    }

    pub fn order(&self, order: &mut Order) {
        // Each emitter has already sorted its independent set of siblings.
        order.groups.extend_from_slice(&self.groups);
    }

    // World::emit declares the dialog epoch. Window verification needs it,
    // and the GUI constructors in turn need the registered payload helpers.
    pub fn install_modules(&self, lines: &mut Vec<String>) {
        for module in &self.modules {
            if !lines.contains(module) {
                lines.push(module.clone());
            }
        }
    }

    pub fn install(
        &self,
        world: &mut World,
        setup: &mut Setup,
        router: &mut Router,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
        hooks: &mut Hooks,
    ) -> Result<(), String> {
        world.isolated |= self.isolated;
        world.observed |= self.observed;
        world.reset_labels |= self.reset;
        setup.siblings.extend_from_slice(&self.siblings);
        setup.shells.extend_from_slice(&self.shells);
        // Shared routes supply complete phase bodies, including array loops.
        for path in self.steps.keys() {
            if !router.widgets.shared.insert(path.clone())
                || router.widgets.external.contains(&declaration(path))
            {
                return Err(format!("Conflicting registered UI ownership for {path}"));
            }
        }
        checks.extend_from_slice(&self.checks);
        report.extend_from_slice(&self.notes);
        if self.fades {
            let install = hooks.entry("install".into()).or_default();
            install.push(r#"UMSX_Bind(21,TriggerCreate("UMSF48_PauseFades"));"#.into());
            install.push(r#"UMSX_Bind(22,TriggerCreate("UMSF48_ResumeFades"));"#.into());
        }
        Ok(())
    }
    pub fn step(&self, row: &Row, index: bool) -> Option<Output> {
        let step = self.steps.get(&row.path)?;
        let mut out = Output::default();
        match row.phase {
            Phase::Save => {
                out.code = step[1].clone();
                if !step[4].is_empty() {
                    out.checks.push(step[4].clone());
                }
                if !step[5].is_empty() {
                    out.readback.push(step[5].clone());
                }
            }
            Phase::Prepare => out.code = step[2].clone(),
            Phase::Refresh if index => out.code = step[3].clone(),
            _ => {}
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::transfer::Plan;

    #[test]
    fn indexed_dialog_repairs_only_explicit_late_siblings() {
        use ums_recovery::{
            analysis::Analysis,
            query::{Cache, Policy, Session},
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut project = Session::new(api.bundle("project").unwrap(), false);
        let mut worker = Session::new(api.bundle("worker").unwrap(), false);
        let mut tree = Analysis {
            frontend: &api,
            worker: &mut project,
            cache: &cache,
            policy: Policy::Memory,
        };
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut worker,
            cache: &cache,
            policy: Policy::Memory,
        };
        let code = r#"int[3] gv_win;
int[5] gv_art;
int gv_hit;
int gv_disk;
void Open() {
DialogCreate(1,1,c_anchorCenter,0,0,true);
gv_win[2] = DialogLastCreated();
libNtve_gf_CreateDialogItemLabel(gv_win[2],44,32,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,2.0);
gv_disk = DialogControlLastCreated();
}
void Show() {
libNtve_gf_CreateDialogItemImage(gv_win[2],44,32,c_anchorTop,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
gv_art[1]=DialogControlLastCreated();
libNtve_gf_CreateDialogItemImage(gv_win[2],44,32,c_anchorTop,0,0,StringToText(""),"b.dds",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
gv_art[2]=DialogControlLastCreated();
libNtve_gf_CreateDialogItemButton(gv_win[2],44,32,c_anchorTop,0,0,StringToText(""),StringToText(""),"");
gv_hit=DialogControlLastCreated();
}
void Close() { DialogDestroy(gv_win[2]); }
void Overlay(int other){
libNtve_gf_CreateDialogItemImage(other,44,32,c_anchorTop,0,0,StringToText(""),"c.dds",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
gv_art[4]=DialogControlLastCreated();
}"#;
        let paths = ["Controls.galaxy".to_string()];
        let out = tree
            .private_dialogs(&[String::new(), code.into()], &paths, &mut ast)
            .unwrap()
            .unwrap();
        let private = out.panels.registered;
        assert!(private.direct.contains("gv_art[]"));
        let fallback =
            ums_galaxy::inventory::widget_sites::address("gv_art[]", "Control", &["4".into()]);
        assert!(out.body.contains(&fallback));
        let siblings = ["gv_art[1]", "gv_art[2]", "gv_hit"].map(str::to_owned);
        assert!(
            private.siblings.iter().any(|s| s.as_slice() == siblings),
            "{:?}",
            private.siblings
        );
        for id in siblings {
            let (_, (owner, body)) = private
                .factories
                .code
                .iter()
                .find(|row| row.0 == id)
                .unwrap();
            assert_eq!(owner, "gv_win[2]");
            assert!(body.contains("UMSL47_Claim("));
        }
        let dynamic = code
            .replace("void Show()", "void Show(int i)")
            .replace("Button(gv_win[2]", "Button(gv_win[i]");
        let result = tree
            .private_dialogs(&[String::new(), dynamic], &paths, &mut ast)
            .unwrap();
        assert!(result.is_none_or(|out| out.panels.registered.delayed.is_empty()));
    }

    #[test]
    fn window_helpers_follow_the_dialog_epoch() {
        let reg = Registered {
            observed: true,
            modules: vec![include_str!(
                "../../../../../../src/ums_scenario/galaxy/RegisteredWindow49.galaxy"
            )
            .into()],
            ..Default::default()
        };
        let mut world = World::default();
        reg.install(
            &mut world,
            &mut Setup::default(),
            &mut Router::default(),
            &mut vec![],
            &mut vec![],
            &mut Hooks::new(),
        )
        .unwrap();
        let mut lines = world.emit(vec![], vec![]).lines;
        reg.install_modules(&mut lines);
        let text = lines.join("\n");
        assert!(
            text.find("int umsl47DialogEpoch;").unwrap()
                < text.find("bool UMSF49_WindowSurface(").unwrap()
        );
    }

    #[test]
    fn only_a_fully_checked_family_gets_an_aggregate_verdict() {
        let fields = [policy::Field {
            path: "buttons[i0]".into(),
            kind: "Control".into(),
            axes: vec![("i0".into(), "4".into())],
        }];
        for (guard, expected) in [("i0!=1", "Supported"), ("i0!=1 && i0!=2", "Partial")] {
            let mut reg = Registered::default();
            reg.steps.insert("buttons[1]".into(), Default::default());
            reg.notes.push("RegisteredControl49\tControl\tbuttons[1]\tpanel\tc_triggerControlTypeButton\tconstructor".into());
            reg.notes
                .push(format!("VacantSlot48\tControl\tbuttons[i0]\t{guard}"));
            reg.verdicts(&fields).unwrap();
            assert!(reg
                .notes
                .last()
                .unwrap()
                .starts_with(&format!("{expected}\tControl\tbuttons[i0]\t")));
        }
    }

    #[test]
    fn registered_phases_keep_evidence_and_respect_worker_indexing() {
        let mut reg = Registered::default();
        reg.steps.insert(
            "button".into(),
            [
                "button", "capture", "create", "track", "guard", "verify", "link", "hold",
            ]
            .map(String::from),
        );
        let phase = |phase, index| {
            let row = Plan::default()
                .row("button", "Control", vec![], phase)
                .unwrap();
            reg.step(&row, index).unwrap()
        };
        let save = phase(Phase::Save, false);
        assert_eq!(save.code, "capture");
        assert_eq!(save.checks, ["guard"]);
        assert_eq!(save.readback, ["verify"]);
        assert_eq!(phase(Phase::Prepare, false).code, "create");
        assert_eq!(phase(Phase::Refresh, true).code, "track");
        assert!(phase(Phase::Refresh, false).code.is_empty());
        assert!(phase(Phase::Restore, false).code.is_empty());
    }
}
