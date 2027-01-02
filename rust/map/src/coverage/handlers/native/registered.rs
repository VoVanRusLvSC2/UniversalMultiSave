//! Bind the AST-backed transfers to their exact storage projections. Registered
//! steps already own their loops, key generation, and per-cell preflight.
mod surfaces;

use super::{strings, Field, Hooks, Module, Names, Order, Output, Router, Setup, World};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::{factories::expand, policy},
    transfer::{registered::fades::Fades, registry::layout::declaration, Fields, Phase, Row},
};

#[derive(Default)]
pub(super) struct Registered {
    pub(super) indexed_borrows: Names,
    pub(super) control_callbacks: std::collections::BTreeSet<(String, String)>,
    fields: HashMap<String, Fields>,
    steps: HashMap<String, [String; 8]>,
    groups: Vec<Vec<String>>,
    siblings: Vec<(usize, Vec<String>)>,
    checks: Vec<String>,
    notes: Vec<String>,
    modules: Vec<String>,
    frame_members: bool,
    shells: Vec<String>,
    pub(super) surface_schema: ums_galaxy::field_schema::Schema,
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
                .filter(|s| s.starts_with("WaitControl48\t") || s.starts_with("IndexedBorrow99\t"))
                .cloned(),
        );
        for line in &out.notes {
            if let Some(row) = line.strip_prefix("IndexedBorrow99\t") {
                let parts = row.split('\t').collect::<Vec<_>>();
                let [_, callback, _, _, paths] = parts.as_slice() else {
                    return Err("Malformed indexed transfer".into());
                };
                for path in paths.split(',') {
                    out.indexed_borrows.insert(path.into());
                    out.control_callbacks
                        .insert((path.into(), (*callback).into()));
                }
            }
        }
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
        for (slot, image, selector) in &module.panels.image_routes {
            // A stable image ID alone cannot distinguish which publication
            // was current in a different game. Its scalar selector must be
            // in the same checkpoint and the same schema as the image.
            if !fades.factories.contains(image)
                || !module
                    .state
                    .plan
                    .storage
                    .fields
                    .iter()
                    .chain(&module.fields)
                    .any(|(path, kind, axes)| path == selector && kind == "bool" && axes.is_empty())
            {
                return Err(format!(
                    "Missing shared image storage for {slot} ({selector})"
                ));
            }
            out.notes.push(format!(
                "SharedImage50\tControl\t{slot}\t{image}\t{selector}"
            ));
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
        let frame = called.contains("UMSL50_FrameTransfer");
        if called.contains("UMSX_StockPosition47") || frame {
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
        if called.contains("UMSF49_SampleRecord") || frame {
            helper!("StockSample49");
        }
        if called.contains("UMSF50_ListCapture") {
            helper!("RegisteredList50");
        }
        if called.contains("UMSF49_Registered") || frame {
            helper!("GraphControl49");
        }
        if frame {
            helper!("WidgetPreflight");
            self.frame_members = true;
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
        } else if self
            .notes
            .iter()
            .any(|line| line.starts_with("TableShell51\t"))
        {
            helper!("PanelSeats50");
        }
        if !self.shells.is_empty() {
            let code = strings(&d["scalar"]["retained"]["surfaces"])?;
            self.surface_schema = surfaces::signature(&self.shells, &code)?;
            self.modules.extend(code);
        }
        surfaces::sign_cells(&mut self.surface_schema, &self.notes);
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

    // A GUI route can already own StockPosition or WidgetPreflight. Those
    // definitions arrive after the ordinary registration helpers. Emit this
    // consumer only after both routes and before the first transfer body.
    pub fn install_frame_members(&self, lines: &mut Vec<String>) {
        if self.frame_members {
            lines.push(
                include_str!("../../../../../../src/ums_scenario/galaxy/WindowMember50.galaxy")
                    .into(),
            );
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
    mod captions;
    mod reused;
    use super::*;
    use ums_galaxy::transfer::Plan;

    #[test]
    fn named_caption_and_following_cursor_writes_require_the_same_cell() {
        use ums_recovery::query::{Cache, Policy, Session};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut ast = Session::new(api.bundle("project").unwrap(), false);
        let mut evidence = |source: String| {
            let raw = ast.tree(&cache, Policy::Memory, source).unwrap();
            let tree: serde_json::Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(tree["errors"], serde_json::json!([]));
            tree["widgets"]["controlEffects"].clone()
        };
        let code = r#"int[4] gv_items;
int gv_window;
text gv_text;
void Open(int i) {
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_window,40,30,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,2.0);
    gv_items[1]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemText(gv_items[1],gv_text,PlayerGroupAll());
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),1.0,0.0);
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),5,PlayerGroupAll());
    DialogControlCreate(gv_window,c_triggerControlTypeLabel);
}"#;
        let facts = evidence(code.into());
        assert_eq!(facts[0][0], "gv_items[]");
        assert_eq!(
            facts[0][2],
            serde_json::json!([
                "DialogControlFadeTransparency",
                "libNtve_gf_SetDialogItemRenderPriority",
                "libNtve_gf_SetDialogItemText"
            ])
        );
        for invalid in [
            code.replace("[1]", "[i]"),
            code.replace("Text(gv_items[1]", "Text(gv_items[2]"),
            code.replace(",gv_text,", ",IntToText(DialogControlLastCreated()),"),
            code.replace(",gv_text,", ",MakeText(),"),
            code.replace(
                "libNtve_gf_SetDialogItemText",
                "if(i>0){ libNtve_gf_SetDialogItemText",
            )
            .replacen("All());", "All()); }", 1),
        ] {
            assert_eq!(evidence(invalid), serde_json::json!([]));
        }
    }

    #[test]
    fn registered_editor_requires_a_closed_dispatch_table() {
        use ums_recovery::query::{Cache, Policy, Session};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut ast = Session::new(api.bundle("project").unwrap(), false);
        let mut dispatch = |source: String| {
            let raw = ast.tree(&cache, Policy::Memory, source).unwrap();
            let tree: serde_json::Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(tree["errors"], serde_json::json!([]));
            tree["widgets"]["dispatchControls"].clone()
        };
        let code = r#"const int Slots=4;
trigger[Slots+1] callbacks;
trigger gt_update;
trigger gt_make;
int gv_item;
int gv_win;
void Remember(int i, trigger hook, bool b) {
    callbacks[i] = hook;
}
void Dispatch(int i) {
    TriggerExecute(callbacks[i],true,false);
}
bool Update(bool test,bool run) {
    return true;
}
bool Make(bool check, bool run) {
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_win=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
    libNtve_gf_SetDialogItemEditorValue(DialogControlLastCreated(),"sample",PlayerGroupAll());
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),20,40);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
    gv_item=DialogControlLastCreated();
    TriggerExecute(gt_update,true,false);
    DialogControlCreate(gv_win,c_triggerControlTypeLabel);
    return true;
}
void InitMap(){
    gt_update=TriggerCreate("Update");
    Remember(1,gt_update,false);
    gt_make=TriggerCreate("Make");
    TriggerAddEventMapInit(gt_make);
}"#;
        let result = dispatch(code.into());
        let symbols = result[0][1].as_array().unwrap();
        for symbol in [
            "Remember",
            "TriggerExecute",
            "Update",
            "callbacks",
            "gt_update",
        ] {
            assert!(symbols.iter().any(|name| name == symbol));
        }
        for invalid in [
            format!("{code} void Drop() {{ TriggerDestroy(callbacks[1]); }}"),
            format!("{code} void Change() {{ callbacks[1]=null; }}"),
            code.replace(
                "callbacks[i] = hook;",
                "callbacks[i]=hook; TriggerDestroy(hook);",
            ),
            code.replace("TriggerExecute(gt_update", "TriggerExecute(callbacks[1]"),
            code.replacen("return true;", "return DialogControlLastCreated()>0;", 1),
        ] {
            assert_eq!(dispatch(invalid), serde_json::json!([]));
        }
    }

    fn with_dialog_analysis(
        run: impl FnOnce(
            &mut ums_recovery::analysis::Analysis<'_>,
            &mut ums_recovery::analysis::Analysis<'_>,
        ),
    ) {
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
        run(&mut tree, &mut ast);
    }

    #[test]
    fn suspended_panel_rebuilds_only_published_slots_and_isolates_their_defaults() {
        let code = r#"int gv_window;
int[4] gv_art;
int gv_late;
void Open(playergroup seats) {
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window = DialogLastCreated();
    DialogSetVisible(gv_window,seats,true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),5,6,c_anchorTop,0,0,StringToText(""),"one.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_art[1]=DialogControlLastCreated();
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),2.0,100.0);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),5,6,c_anchorTop,0,0,StringToText(""),"two.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_art[2]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemDesaturated(DialogControlLastCreated(),true,PlayerGroupAll());
    libNtve_gf_SetDialogItemDesaturationColor(DialogControlLastCreated(),Color(0,0,10),PlayerGroupAll());
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.3,50.0);
    DialogControlCreate(gv_window,c_triggerControlTypeLabel);
    Wait(1.0,c_timeGame);
    DialogControlFadeTransparency(gv_art[1],PlayerGroupAll(),0.1,50.0);
    DialogDestroy(gv_window);
}
void Later() {
    Wait(0.1,c_timeGame);
    libNtve_gf_CreateDialogItemImage(gv_window,8,6,c_anchorTop,0,0,StringToText(""),"late.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_late=DialogControlLastCreated();
}"#;
        with_dialog_analysis(|tree, ast| {
            let mut rows = |source: String| {
                tree.private_dialogs(&[String::new(), source], &["Widgets.galaxy".into()], ast)
                    .unwrap()
                    .map(|r| r.panels.registered)
                    .unwrap_or_default()
            };
            let plan = rows(code.into());
            assert!(plan.cell_origins["gv_art[1]"].2.is_empty());
            assert!(plan.cell_origins["gv_art[2]"]
                .2
                .iter()
                .any(|op| op.ends_with("DesaturationColor")));
            let recipe = &plan.factories.code;
            let (_, (_, parent)) = recipe.iter().find(|r| r.0 == "gv_window").unwrap();
            assert!(!parent.contains("Wait(") && !parent.contains("DialogDestroy"));
            assert!(!parent.contains("late.dds") && !parent.contains("seats"));
            assert!(parent.contains("one.dds") && parent.contains("two.dds"));
            assert!(recipe.iter().any(|(name, (owner, s))| name == "gv_late"
                && owner == "gv_window"
                && s.contains("late.dds")));
            let linked = format!("{code}\nvoid umsSourceInitGlobals() {{int i=0;while(i<4){{gv_art[i]=c_invalidDialogControlId;i+=1;}}}}\nvoid umsSourceInit() {{umsSourceInitGlobals();}}");
            assert_eq!(rows(linked.clone()).cell_origins, plan.cell_origins);
            for bad in [
                linked.replace(
                    "umsSourceInitGlobals();",
                    "if (Ready()) {umsSourceInitGlobals();}",
                ),
                code.replace("gv_art[2]", "gv_art[1]"),
                code.replace("gv_art[2]", "gv_art[Next()]"),
                code.replace(
                    "DialogDestroy(gv_window);",
                    "if (Ready()) { DialogDestroy(gv_window); }",
                ),
                code.replace("Wait(1.0,", "Escape(gv_art[1]); Wait(1.0,"),
                code.replace("Wait(1.0,", "DialogDestroy(gv_window); Wait(1.0,"),
            ] {
                assert!(rows(bad).cell_origins.is_empty());
            }
        });
    }

    #[test]
    fn late_label_restores_a_journaled_caption_without_replaying_the_counter() {
        let code = include_str!("registered/late_caption.galaxy");
        with_dialog_analysis(|tree, ast| {
            let mut rows = |source: String| {
                tree.private_dialogs(&[String::new(), source], &["Widgets.galaxy".into()], ast)
                    .unwrap()
                    .map(|r| r.panels.registered)
                    .unwrap_or_default()
            };
            let plan = rows(code.into());
            let (_, (owner, factory)) = plan
                .factories
                .code
                .iter()
                .find(|r| r.0 == "gv_count")
                .unwrap();
            assert_eq!(owner, "gv_window");
            assert!(factory.contains("StringToText(\"\")") && factory.contains("\"Bold\""));
            assert!(!factory.contains("IntToText") && !factory.contains("Wait("));
            assert!(plan.subscriptions.origins["gv_count"]
                .1
                .iter()
                .any(|op| op.ends_with("ItemText")));
            for bad in [
                code.replace("IntToText(n)", "IntToText(Next())"),
                code.replace(
                    "gv_count = DialogControlLastCreated();",
                    "Wait(1.0,c_timeGame); gv_count = DialogControlLastCreated();",
                ),
                code.replace("Style(gv_count", "Style(gv_window"),
                code.replace(
                    "void Close()",
                    "void Clone() {gv_count=DialogControlLastCreated();} void Close()",
                ),
                code.replace(
                    "void Update(int n) {",
                    "void Update(int n) { Leak(gv_count);",
                ),
            ] {
                // Tracking a live handle is still valid. No rejected caption
                // may obtain a reconstruction recipe or repeat its expression.
                let rejected = rows(bad.clone());
                assert!(
                    !rejected.factories.code.iter().any(|r| r.0 == "gv_count"),
                    "{bad}"
                );
            }
        });
    }

    #[test]
    fn sparse_button_factory_does_not_repeat_game_conditions() {
        let code = r#"int gv_window;
int[9] gv_choices;
text[9] gv_names;
bool[9] gv_playable;
void Open() {
    int i=1;
    int x=5;
    DialogCreate(850,800,c_anchorCenter,0,100,true);
    gv_window = DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    while(i<=8) {
        if (gv_playable[i]) {
            libNtve_gf_CreateDialogItemButton(DialogLastCreated(),185,51,c_anchorTopLeft,x,0,StringToText(""),gv_names[i],"A.dds");
            gv_choices[i]=DialogControlLastCreated();
            libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Style",PlayerGroupAll());
            x+=200;
        }
        i+=1;
    }
}
void Close() { DialogDestroy(gv_window); }"#;
        with_dialog_analysis(|tree, ast| {
            let mut rows = |source: String| {
                tree.private_dialogs(&[String::new(), source], &["Widgets.galaxy".into()], ast)
                    .unwrap()
                    .map(|r| r.panels.registered)
                    .unwrap_or_default()
            };
            let plan = rows(code.into());
            assert!(plan.sparse_buttons.contains("gv_choices[]"));
            let (_, owner, low, high, recipe) = &plan.repairs[0];
            assert_eq!(owner, "gv_window");
            assert_eq!((*low, *high), (0, 9));
            assert!(recipe.contains("gv_choices[i0]=UMSL47_Claim("));
            assert!(recipe.contains("libNtve_gf_SetDialogItemStyle"));
            assert!(!recipe.contains("gv_playable") && !recipe.contains("gv_names"));
            for bad in [
                code.replace("gv_choices[i]", "gv_choices[x]"),
                code.replace("x+=200;", "i+=1;"),
                code.replace("x+=200;", "Poll();"),
                code.replace(
                    "x+=200;",
                    "DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);",
                ),
                code.replace("gv_playable[i]", "CanShow(i)"),
            ] {
                assert!(rows(bad).sparse_buttons.is_empty());
            }
        });
    }

    #[test]
    fn final_anonymous_label_proves_loop_exit_and_back_edge() {
        let code = r#"int[4] gv_windows;
void Open() {
    int i=0;
    while (i<3) {
        i+=1;
        DialogCreate(1,1,c_anchorCenter,0,0,true);
        gv_windows[i]=DialogLastCreated();
        libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),40,30,c_anchorTop,0,0,IntToText(i),Color(100,100,100),false,2.0);
        libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Style",PlayerGroupAll());
    }
    DialogControlCreate(gv_windows[1],c_triggerControlTypeLabel);
}
void Close(int i) { DialogDestroy(gv_windows[i]); }"#;
        with_dialog_analysis(|tree, ast| {
            let mut effects = |source: String, other: &str| {
                let result = tree
                    .private_dialogs(&[other.into(), source], &["Widgets.galaxy".into()], ast)
                    .unwrap()
                    .unwrap();
                assert_eq!(result.slots.anonymous.len(), 1);
                result.slots.effects
            };
            let proven = effects(code.into(), "");
            assert_eq!(proven.len(), 1);
            let (_, (_, writes, _)) = &proven[0];
            assert_eq!(writes.as_slice(), ["libNtve_gf_SetDialogItemStyle"]);
            assert!(effects(code.into(), "text IntToText(int i);").is_empty());
            for invalid in [
                code.replace("i+=1;", "if(i>0){DialogControlIsVisible(DialogControlLastCreated(),1);} i+=1;"),
                code.replace("DialogControlCreate(gv_windows[1]", "DialogControlIsVisible(DialogControlLastCreated(),1); DialogControlCreate(gv_windows[1]"),
                code.replace("DialogControlCreate(gv_windows[1]", "Poll(); DialogControlCreate(gv_windows[1]"),
            ] {
                assert!(effects(invalid, "").is_empty());
            }
        });
    }

    #[test]
    fn indexed_dialog_repairs_only_explicit_late_siblings() {
        with_dialog_analysis(check_indexed_dialog);
    }

    fn check_indexed_dialog(
        tree: &mut ums_recovery::analysis::Analysis<'_>,
        ast: &mut ums_recovery::analysis::Analysis<'_>,
    ) {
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
            .private_dialogs(&[String::new(), code.into()], &paths, ast)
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
        for id in &siblings {
            let (_, (owner, body)) = private
                .factories
                .code
                .iter()
                .find(|row| &row.0 == id)
                .unwrap();
            assert_eq!(owner, "gv_win[2]");
            assert!(body.contains("UMSL47_Claim("));
        }
        // A runtime caption outside the supported parent must retain its
        // own generation claim. Moving it onto the rebuilt window (or
        // using a runtime index) invalidates the whole late layer group.
        let windows = code
            .replace("int gv_disk;", "int gv_disk; int gv_back; int gv_caption;")
            .replace(
                "void Open() {",
                r#"void Open() {
DialogCreate(1,1,c_anchorCenter,0,0,true);
gv_win[1] = DialogLastCreated();
libNtve_gf_CreateDialogItemLabel(gv_win[1],44,32,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,2.0);
gv_back = DialogControlLastCreated();"#,
            );
        for (index, expected) in [("1", true), ("2", false), ("i", false)] {
            let source = format!(
                r#"{windows}
void Caption(int i) {{
libNtve_gf_CreateDialogItemLabel(gv_win[{index}],44,32,c_anchorTop,0,0,IntToText(i),Color(100,100,100),false,2.0);
gv_caption = DialogControlLastCreated();
}}"#
            );
            let result = tree
                .private_dialogs(&[String::new(), source], &paths, ast)
                .unwrap()
                .unwrap();
            let plan = result.panels.registered;
            assert!(!plan.factories.code.iter().any(|r| r.0 == "gv_caption"));
            assert_eq!(
                plan.siblings.iter().any(|s| s.as_slice() == siblings),
                expected,
                "caption owner {index}"
            );
        }
        let dynamic = code
            .replace("void Show()", "void Show(int i)")
            .replace("Button(gv_win[2]", "Button(gv_win[i]");
        let result = tree
            .private_dialogs(&[String::new(), dynamic], &paths, ast)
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
