//! Assemble the same Recovery module used for inspection into a staged game.
//! An unresolved field is a compile error here. A world-only fallback would
//! silently publish a different checkpoint contract.
use super::{countdowns::Clocks, Module};
use crate::{
    build::Compiler as Build,
    components::invalid,
    project::Project,
    publication::{
        self,
        completion::{Expanded, Program},
    },
};
use std::{collections::HashSet, fs, io, path::Path};
use ums_galaxy::{
    field_schema::{Schema, Value},
    inventory::domains::root,
    transfer::{
        closing::Closing,
        events::Events,
        lifecycle::{self, Hooks},
        modules::{Helpers, World},
        names,
        order::Order,
        phases::Setup,
        pipeline::{Field, Pipeline, Schedule},
        router::Router,
        surface, Names, Output,
    },
};
use ums_recovery::analysis::{library_observers::Sources, Analysis};

/// Keep the first installation point so that shared declarations always
/// precede their consumers. Different modules defining the same symbol still
/// reach the normal duplicate-definition check.
fn install_helper(lines: &mut Vec<String>, helper: &str) {
    if !lines.iter().any(|line| line.trim() == helper.trim()) {
        lines.push(helper.to_owned());
    }
}

mod absent;
mod builders;
mod clicks;
mod control_proofs;
mod dialog_proofs;
mod existing;
mod external;
mod image_cells;
mod linked;
mod live_windows;
mod pairs;
mod pointers;
mod portraits;
mod projected;
pub(super) mod provider_windows;
mod receipts;
mod registered;
mod schedule;
mod shared;
mod sounds;
mod staged;
pub(super) mod startup;
mod ui;
mod widget_graph;
pub(super) struct Linking {
    pub interval: Option<ums_galaxy::events::countdown::Countdown>,
    pub screens: Option<ums_galaxy::events::screens::Screens>,
    pub menu: Option<crate::gui::document::menu::Menu>,
    pub provider_windows: Vec<provider_windows::Recipe>,
    pub provider_scripts: Vec<String>,
    pub startup: startup::Startup,
    pub dispatched: HashSet<String>,
    pub xml_owners: super::layouts::Linked,
    pub region_plan: ums_galaxy::transfer::Plan,
    pub marker_origin: String,
    pub marker_plan: ums_recovery::analysis::markers::Plan,
    pub widgets: std::collections::BTreeMap<String, surface::Control>,
    pub markers: pointers::Pointers,
    pub originals: Sources,
    pub external: Sources,
    pub events: Events,
    pub sparse: Names,
    pub campaign: bool,
    pub imports: Names,
    pub private_phases: std::collections::BTreeSet<String>,
}

pub struct Native<'a> {
    pub adapter: &'a Path,
    pub data: &'a Path,
    pub base: &'a Path,
}

impl Build for Native<'_> {
    fn progress(&self, stage: &str) -> io::Result<()> {
        eprintln!("{stage}");
        Ok(())
    }
    fn compile(
        &self,
        project: &Project,
        input: &Path,
        output: &Path,
        revision: &str,
    ) -> io::Result<()> {
        self.progress("Compiling Expanded handlers and field dependencies")?;
        let tools = super::frontend(self.data)?;
        let catalog = super::Catalog::from_json(&fs::read_to_string(
            self.data.join("catalog/signatures.json"),
        )?)
        .map_err(invalid)?;
        let inputs = super::dependencies::load(
            self.base,
            std::env::var_os("UMS_GALAXY_SOURCES").as_deref(),
            project.source_roots.clone(),
        )?;
        let mut compiler = super::Compiler::new(&tools)?;
        let library = compiler.library(&inputs)?;
        let effects = super::engine(&library);
        let helpers = library
            .helpers
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        let mut m = compiler
            .handlers(project, input, library, &catalog, self.adapter, &inputs.0)
            .map_err(super::failed)?;
        if revision != m.revision {
            return Err(invalid("Map changed during compilation"));
        }
        self.progress("Linking scenario state, workers and editor triggers")?;
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: compiler.queries.policy(),
        };
        m.bind_pointers(&mut ast).map_err(super::failed)?;
        let (adapter, review, hooks) = m.adapter(&mut ast).map_err(invalid)?;
        let id = m.entry.id.clone();
        let slots = m.entry.slots.clone();
        let counts = (m.presentation.conditions, m.presentation.guards);
        let verify_batches = !m.regions.batches.batches.is_empty();
        let verify_placements = !m.presentation.placement_report.is_empty();
        let program = m
            .program(adapter, review, hooks, helpers)
            .map_err(invalid)?;
        let (xml, compiled) = program
            .link(&mut ast, &effects, &id, Some(counts))
            .map_err(super::failed)?;
        linked::verify(&mut ast, &compiled, verify_placements, verify_batches)?;
        publication::publish_linked(input, output, &id, &slots, &xml, &compiled)
    }
}

fn transfer_paths(artifact: &serde_json::Value) -> Result<HashSet<&str>, String> {
    artifact["steps"]
        .as_array()
        .ok_or("Missing field transfers")?
        .iter()
        .map(|s| s[0].as_str().ok_or_else(|| "Invalid transfer path".into()))
        .collect()
}

fn strings(value: &serde_json::Value) -> Result<Vec<String>, String> {
    serde_json::from_value(value.clone()).map_err(|e| e.to_string())
}

impl Module {
    /// Borrow each pass's current scripts, including edits to resumed workers.
    fn effect_sources(&self) -> impl Iterator<Item = &str> {
        [
            self.output.code.as_str(),
            self.output.runtime.frames.script.as_str(),
        ]
        .into_iter()
        .chain(self.includes.iter().map(|(_, code)| code.as_str()))
    }

    fn program(
        self,
        adapter: String,
        review: String,
        hooks: Hooks,
        helpers: HashSet<String>,
    ) -> Result<Program, String> {
        let doc = roxmltree::Document::parse(&self.entry.document).map_err(|e| e.to_string())?;
        let load = doc
            .root_element()
            .children()
            .filter(|n| n.is_element())
            .nth(self.entry.trigger)
            .and_then(|n| {
                n.children()
                    .filter(|c| c.is_element())
                    .nth(self.entry.action)
            })
            .filter(|n| n.has_tag_name("Action"))
            .and_then(|n| n.attribute("Id"))
            .ok_or("Missing staged load action")?
            .to_owned();
        let mut wait_report = String::new();
        for row in self
            .output
            .notes
            .iter()
            .chain(&self.output.runtime.frames.notes)
        {
            wait_report.push_str(row);
            wait_report.push('\n');
        }
        // The frame plan knows which steps retain the label. Only the
        // completed field review can certify its child key for preflight.
        let workers =
            ums_galaxy::frames::scroll(&self.output.runtime.frames.script, &wait_report, &review)?;
        let expanded = Expanded {
            phase: self.phase,
            hooks,
            panels: self.linking.startup.panels,
            facts: self.presentation.facts,
            required: self.presentation.placed,
            modes: self.linking.events.modes,
            repaint: self.presentation.repaint,
            visual_report: self.presentation.report,
            event_report: self.event_report,
            wait_report,
        };
        Ok(Program {
            xml: self.output.xml,
            code: self.output.code,
            load,
            adapter,
            workers,
            events: self.event_runtime,
            cinema: self.cinema.as_ref().map(|_| self.linking.campaign),
            films: self.linking.campaign,
            required: self.state.plan.scripts.into_iter().flatten().collect(),
            external: self.linking.external,
            review,
            bank_review: self.entry.review,
            locals: self.includes,
            originals: self.linking.originals,
            helpers,
            strict: true,
            expanded: Some(expanded),
        })
    }

    fn adapter(&mut self, ast: &mut Analysis<'_>) -> Result<(String, String, Hooks), String> {
        let (prime, diagnostics) = schedule::catalog(ast, &self.linking.marker_origin)?;
        let mut ui = ui::Routes::collect(self, ast)?;
        let (mut schedule, mut ownership) = self.schedule(&ui, ast)?;
        let graph = widget_graph::select(self, &mut ui, &mut schedule);
        let panel_proofs = ui.projected.bind_native_panels(self, ast)?;
        let registered = &ui.registered;
        let cleanup = {
            let tracked = strings(&self.media["actors"])?;
            let mut docs = vec![
                &mut self.output.code,
                &mut self.output.runtime.frames.script,
            ];
            docs.extend(self.includes.iter_mut().map(|(_, code)| code));
            let conditional = strings(&self.media["conditional"])?;
            ums_galaxy::transfer::cleanup::lower(
                &schedule.fields,
                &tracked,
                &conditional,
                &mut docs,
            )?
        };
        let branches = ui.builders.bind_branches(self, &mut schedule)?;
        let dialogs = if graph.is_some() {
            Default::default()
        } else {
            dialog_proofs::Dialogs::collect(self, ast, &ui, &schedule)?
        };
        dialogs.order_roots(&mut schedule)?;
        if graph.is_none() {
            ui.existing.bind_startup(
                self,
                ast,
                &mut ui.builders,
                &mut ui.projected,
                &dialogs,
                &schedule,
            )?;
        }
        {
            let mut docs = vec![
                &mut self.output.code,
                &mut self.output.runtime.frames.script,
            ];
            docs.extend(self.includes.iter_mut().map(|(_, code)| code));
            ui.existing.observe_rosters(&mut docs)?;
        }
        // This lowering changes worker body lengths. Finish it before
        // ordered UI publications retain insertion offsets into those bodies.
        let sound_cursors = {
            let silent = strings(&self.media["absent"])?.into_iter().collect();
            let mut docs = vec![
                &mut self.output.code,
                &mut self.output.runtime.frames.script,
            ];
            docs.extend(self.includes.iter_mut().map(|(_, code)| code));
            ums_galaxy::transfer::voices::cursor::lower(&schedule.fields, &silent, &mut docs)?
        };
        if !sound_cursors.is_empty() {
            self.output
                .runtime
                .frames
                .script
                .insert_str(0, ums_galaxy::transfer::voices::cursor::CODE);
        }
        let mut ordered = ui.projected.ordered(
            self,
            ast,
            &schedule,
            &mut ui.existing,
            &mut ui.builders,
            &dialogs,
        )?;
        // Apply both sets of offsets against the same source revision.
        // Wait cursors and UI observers may prepend new worker functions.
        ordered.mark_layouts(
            &mut self.output.code,
            &mut self.output.runtime.frames.script,
        )?;
        let provider = provider_windows::Linked::bind(self, &schedule, &ui)?;
        let inv = &self.inventory;
        let mut clocks = Clocks::from_inventory(inv).map_err(|e| format!("{e:?}"))?;
        let plan = &mut clocks.plan;
        if let Some(p) = &self.linking.interval {
            if !p.clocks.iter().all(|c| plan.startup_timers.contains(c)) {
                return Err("Lost countdown clock".into());
            }
            plan.windows.remove(&p.window);
            plan.window_clocks.remove(&p.window);
            plan.owned_windows.remove(&p.window);
        }
        plan.sparse = std::mem::take(&mut self.linking.sparse);
        let external_notes = external::diagnostics(self);
        let placements = ums_galaxy::presentation::doodads::fields::collect(
            &schedule.fields,
            &self.presentation.placement_report,
            self.effect_sources(),
        );
        let mut placement_helpers = Vec::new();
        for field in placements.keys() {
            plan.sparse.remove(field);
        }
        let absent = absent::Absent::bind(self, plan, &schedule.fields)?;
        if self.cinema.is_some() {
            let mut docs = vec![
                &mut self.output.code,
                &mut self.output.runtime.frames.script,
            ];
            docs.extend(self.includes.iter_mut().map(|(_, code)| code));
            plan.owned_films =
                ums_galaxy::transfer::films::lower(&schedule.fields, &plan.absent, &mut docs)?
                    .into_iter()
                    .collect();
        }
        plan.static_refs = serde_json::from_value(self.triggers["staticRefs"].clone())
            .map_err(|e| e.to_string())?;
        plan.clock_ages = self.clock_ages.clone().into_iter().collect();
        plan.goals = inv.lifetime.objectives.clone();
        plan.boards = inv.handles.boards.clone();
        plan.checked_boards = inv.checked_boards.clone();
        plan.destroyed_all = inv
            .lifetime
            .destroyed_all
            .iter()
            .map(|t| t.to_string())
            .collect();
        let labels = names::labels(
            &schedule
                .fields
                .iter()
                .map(|f| root(&f.path).to_owned())
                .collect(),
            &self.output.code,
        )?;
        plan.conflicts = labels.keys().cloned().collect();
        let events = std::mem::take(&mut self.linking.events);
        self.linking.events.modes = events.modes.clone();
        for row in inv
            .member_goals
            .as_array()
            .ok_or("Missing member objectives")?
        {
            plan.member_goals
                .insert(row[0].as_str().ok_or("Invalid member objective")?.into());
        }
        // Candidate ownership alone does not grant the single-goal codec.
        // A global reset invalidates that codec for the entire family.
        if plan.member_goals.is_empty()
            && (plan.goals.is_empty() || plan.destroyed_all.contains("Objective"))
        {
            plan.ordered_goals = ums_galaxy::transfer::objectives::Journal::lower(
                &schedule.fields,
                &plan.absent,
                &self.entry.source,
                self.includes.iter().map(|(_, code)| code.as_str()),
                &mut self.output.code,
                &mut self.output.runtime.frames.script,
            )?;
        }
        let mut regions = std::mem::take(&mut self.linking.region_plan);
        plan.absent.extend(regions.absent.drain());
        plan.geometries = regions.geometries;
        plan.region_args = regions.region_args;
        plan.startup_fields = regions.startup_fields;
        plan.placed_fields = regions.placed_fields;
        let has_regions = !transfer_paths(&self.region_fields)?.is_empty();
        if has_regions {
            plan.bindings.insert("region".into());
        }
        for (path, ids) in self.area_aliases["staticRefs"]
            .as_object()
            .ok_or("Missing region identities")?
        {
            if plan
                .static_refs
                .insert(path.clone(), strings(ids)?)
                .is_some()
            {
                return Err(format!("Conflicting region reference {path}"));
            }
            plan.area_aliases.insert(path.clone());
        }
        plan.visual_paths.extend(strings(&self.media["actors"])?);
        plan.visual_paths
            .extend(strings(&self.media["conditional"])?);
        // A library may own the only table writer. Use the same evidence that
        // installed its hooks, regardless of which source received them.
        let table_visuals = self.media["actorTable"].as_bool().unwrap_or(false);
        let cinema = self.cinema.is_some();
        let mut router = Router {
            cinema,
            visuals: table_visuals || !plan.visual_paths.is_empty(),
            events,
            ..Default::default()
        };
        ui.projected.configure(&mut router);
        provider.configure(&mut router);
        ui.existing.configure(&mut router);
        ui.builders.configure(&mut router);
        dialogs.configure(&mut router);
        ui.staged.configure(&mut router);
        ui.portraits.configure(&mut router);
        ui.images.configure(&mut router);
        ui.clicks.configure(&mut router);
        router
            .widgets
            .dialogs
            .extend(ui.pairs.members.keys().cloned());
        router.widgets.external.extend(
            self.empty_ui["external"]
                .as_object()
                .ok_or("Missing external UI ownership")?
                .keys()
                .cloned(),
        );
        router.widgets.dormant =
            serde_json::from_value(self.empty_ui["dormant"].clone()).map_err(|e| e.to_string())?;
        plan.empty_controls
            .extend(strings(&self.empty_ui["empty"])?);
        plan.sparse.extend(strings(&self.empty_ui["sparse"])?);
        let mut report = strings(&self.triggers["report"])?;
        report.append(&mut ownership);
        report.extend_from_slice(&self.profile_aliases);
        for path in strings(&self.countdowns["registry"])? {
            report.push(format!(
                "TimerRegistry\tTimerWindow\t{path}\tCountdown recreates and rebinds the window"
            ));
        }
        let startup = &self.linking.startup;
        report.extend(startup.output.notes.iter().cloned());
        report.extend(startup.output.verdicts.iter().map(|(_, v)| v.clone()));
        for data in [&self.area_aliases, &self.region_fields, &self.empty_ui] {
            report.extend(strings(&data["report"])?);
        }
        let mut checks = strings(&self.triggers["callbackChecks"])?;
        let mut hooks = Hooks::new();
        let mut schema = Schema::default();
        if !plan.checked_boards.is_empty() {
            schema.add("board-layout-v2", &[]);
            // Rebuilding a board may change the native cursor. In the sole
            // permanent family its published slot is the durable reference.
            if plan.checked_boards.len() == 1
                && plan.boards.len() == 1
                && !self.entry.source.contains("BoardDestroy")
            {
                let path = plan.checked_boards.iter().next().unwrap();
                if !path.contains(['[', '.'])
                    && self.entry.source.matches("BoardCreate(").count() == 1
                {
                    for part in [
                        &mut self.output.code,
                        &mut self.output.runtime.frames.script,
                    ] {
                        let ast = ums_galaxy::calls::Syntax::parse(part)?;
                        let edits = ast
                            .calls("BoardLastCreated")
                            .filter(|c| {
                                c.name == "BoardLastCreated"
                                    && c.index >= 2
                                    && ast.items[c.index - 1].text == "("
                                    && (ast.items[c.index - 2].text.contains("Board")
                                        || ast.items[c.index - 2]
                                            .text
                                            .ends_with("ShowHideLeaderboard"))
                            })
                            .map(|c| (c.start, c.end, path.clone()))
                            .collect();
                        *part = ums_galaxy::frames::registrations::patch(part, edits)?;
                    }
                }
            }
        }
        if !router.events.units.is_empty() || !router.events.ranges.is_empty() {
            schema.add("startup-selectors-v2", &[]);
        }
        if let Some(p) = &self.linking.interval {
            schema.add("interval-window-v1", &[Value::Text(p.body.clone())]);
            report.push(format!(
                "IntervalWindow\t{}\t{} clocks",
                p.window,
                p.clocks.len()
            ));
            checks.push("if (!UMS_IntervalIO(0)) { return false; }".into());
            hooks
                .entry("capture".into())
                .or_default()
                .push("if (!UMS_IntervalIO(1)) { return false; }".into());
            if p.window.is_empty() {
                hooks
                    .entry("restore".into())
                    .or_default()
                    .push("if (!UMS_IntervalIO(2)) { return false; }".into());
            }
        }
        if let Some(s) = &self.linking.screens {
            schema.add("screen-variants-v1", &[Value::Text(s.code.clone())]);
            report.push(format!(
                "ScreenVariants\t{}\tLast display recipe, hidden state and callback",
                s.owners.len()
            ));
            hooks
                .entry("capture".into())
                .or_default()
                .push("if (!UMS_ButtonSlots(1)) { return false; }".into());
            hooks
                .entry("restore".into())
                .or_default()
                .push("if (!UMS_ButtonSlots(2)) { return false; }".into());
            checks.push("if (!UMS_ButtonSlots(0)) { return false; }".into());
        }
        if let Some(g) = &graph {
            schema.add(
                "widget-graph-v1",
                &[Value::Text(g.receipt()), Value::Text(g.rule())],
            );
            report.push(g.receipt());
            hooks
                .entry("install".into())
                .or_default()
                .push(r#"UMSX_Bind(17,TriggerCreate("UMSJ_Rebuild"));"#.into());
            hooks
                .entry("capture".into())
                .or_default()
                .push("if (!UMSJ_Capture()) { return false; }".into());
            hooks
                .entry("restore".into())
                .or_default()
                .push("if (!UMSJ_Verify()) { return false; }".into());
            checks.push("if (!UMSJ_Check()) { return false; }".into());
        }
        ums_galaxy::events::players::install(
            &mut self.output.code,
            &mut self.event_runtime,
            &report,
            &mut schema,
        )?;
        if !self.timers.ai_clocks.is_empty() {
            // GuiHold pauses AI for IO. Save its pre-hold value and let
            // GuiHold(false) release the domain only after all timers load.
            for (owner, key) in &self.timers.ai_clocks {
                schema.add(
                    "ai-clock-v1",
                    &[Value::Text(owner.clone()), Value::Text(key.clone())],
                );
            }
            hooks.entry("capture".into()).or_default().push(
                r#"if ((libA55E0401_gv_ums_holdActive && libA55E0401_gv_ums_aiHeld) || (!libA55E0401_gv_ums_holdActive && AITimeIsPaused())) { UMS_SaveInt("AiPause1",2); } else { UMS_SaveInt("AiPause1",1); }"#.into());
            checks.push(r#"if (UMS_LoadInt("AiPause1")<1 || UMS_LoadInt("AiPause1")>2) { DataTableSetString(true,"UMS.Block","Invalid AI clock pause state"); return false; }"#.into());
            hooks.entry("restore".into()).or_default().push(
                r#"if (libA55E0401_gv_ums_holdActive) { libA55E0401_gv_ums_aiHeld=UMS_LoadInt("AiPause1")==2; } else { AITimePause(UMS_LoadInt("AiPause1")==2); }"#.into());
        }
        let terrain = if self.camera_sites > 0
            && self.vision.restore.contains(&"UMSR47_LoadVision();")
            && !self
                .includes
                .iter()
                .any(|(_, s)| s.contains("TerrainShowRegion"))
        {
            ums_galaxy::transfer::region_helpers::effects::install(
                &mut self.output.code,
                &mut self.output.runtime.frames.script,
                &mut self.presentation.repaint,
                &mut report,
                &mut schema,
                &mut checks,
                &mut hooks,
            )?
        } else {
            None
        };
        let speed = ums_galaxy::transfer::speed::plan(
            self.effect_sources(),
            &mut schema,
            &mut checks,
            &mut hooks,
            &mut report,
        )?;
        let point_actors = ums_galaxy::transfer::point_actors::plan(
            self.effect_sources(),
            &self.presentation.repaint,
            &mut report,
            &mut schema,
            &mut checks,
            &mut hooks,
        )?;
        // Bind wait cursors only to windows whose existing-handle codec
        // validates the per-session generation before the frames are resumed.
        let frames = &mut self.output.runtime.frames.script;
        let cursor_windows: Vec<_> = schedule
            .fields
            .iter()
            .filter(|f| ui.existing.kind(&f.path) == Some("Dialog"))
            .collect();
        let cursors = if !cursor_windows.is_empty()
            && frames.contains("DialogLastCreated")
            && frames.contains("UMSL47_HideDialog")
        {
            let tree = ast
                .project_tree(&self.linking.marker_origin)
                .map_err(|e| format!("Wait dialog publication tree: {e:?}"))?;
            ums_galaxy::frames::dialog_cursor::install(frames, &tree, &cursor_windows)?
        } else {
            vec![]
        };
        let excluded = &self.linking.imports | &plan.conflicts;
        for entry in ui.existing.panel_workers(
            frames,
            &self.linking.marker_origin,
            &cursors,
            &schedule,
            &excluded,
        )? {
            schema.add("panel-children-75", &[Value::Text(entry.clone())]);
            report.push(entry);
        }
        for entry in ui.existing.panel_variants(
            &mut self.output.code,
            frames,
            &self.entry.source,
            &excluded,
        )? {
            schema.add("panel-variants-76", &[Value::Text(entry.clone())]);
            report.push(entry);
        }
        for entry in ui.existing.panel_grids(
            &mut self.output.code,
            frames,
            &self.entry.source,
            &schedule,
            &excluded,
            &mut ui.projected,
            &mut ui.builders,
            &dialogs,
            &registered.control_callbacks,
        )? {
            schema.add("panel-grid-77", &[Value::Text(entry.clone())]);
            report.push(entry);
        }
        for entry in
            ui.builders
                .sequences(frames, &self.entry.source, &schedule, &excluded, &dialogs)?
        {
            schema.add("window-sequence-111", &[Value::Text(entry.clone())]);
            report.push(entry);
        }
        let drawings = ui.builders.streams(
            &self.entry.source,
            &self.output.code,
            frames,
            &self.linking,
            &ui.shared.notes,
            &mut ui.existing,
            &mut ui.projected,
            &schedule,
            &excluded,
            &dialogs,
        )?;
        let dynamic = drawings.iter().map(|s| s.owner.clone()).collect();
        ordered.extend_drawings(drawings, &mut self.output.code, frames)?;
        let stable = schedule
            .fields
            .iter()
            .filter(|f| {
                f.kind == "Dialog"
                    && (ui.projected.retained_owner(&f.path) || ui.existing.retained_owner(&f.path))
            })
            .map(|f| f.path.clone())
            .collect();
        let pins = schedule
            .fields
            .iter()
            .filter(|f| {
                let p = &f.path;
                f.kind == "Control"
                    && ui.existing.kind(p) == Some("Control")
                    && ui.existing.drawing_candidate(p)
                    && ui.existing.codec(p) == "existing-v1"
                    && !excluded.contains(p.split(['[', '.']).next().unwrap())
                    && !schedule.branches.contains_key(p)
                    && !self.linking.sparse.contains(p)
            })
            .map(|f| f.path.clone())
            .collect();
        ui.existing.pinned = ums_galaxy::transfer::seat_windows::stream::pin::install(
            &mut self.output.code,
            frames,
            &pins,
            &stable,
            &dynamic,
            &schedule
                .fields
                .iter()
                .filter_map(|f| {
                    let [(a, n), (b, m)] = f.axes.as_slice() else {
                        return None;
                    };
                    if a != "i0" || b != "i1" {
                        return None;
                    }
                    Some((f.path.clone(), (n.parse().ok()?, m.parse().ok()?)))
                })
                .collect(),
        )?;
        if std::env::var_os("UMS_WINDOW_PROOF_TRACE").is_some() {
            eprintln!("cell owners: {stable:?}, dynamic={dynamic:?}, candidates={pins:?}");
        }
        for pin in ui.existing.pinned.values() {
            schema.add(
                "startup-cells-128",
                &[Value::Text(pin.note()), Value::Text(pin.code())],
            );
        }
        let eligible = schedule
            .fields
            .iter()
            .filter_map(|f| {
                let [(a, n)] = f.axes.as_slice() else {
                    return None;
                };
                let p = &f.path;
                if a != "i0"
                    || f.kind != "Dialog"
                    || ui.existing.kind(p) != Some("Dialog")
                    || !ui.existing.drawing_candidate(p)
                    || excluded.contains(p.split(['[', '.']).next()?)
                    || dialogs.get(p).is_some()
                    || schedule.branches.contains_key(p)
                    || self.linking.sparse.contains(p)
                {
                    return None;
                }
                let width = n.parse().ok()?;
                (1..=64).contains(&width).then_some((p.clone(), width))
            })
            .collect();
        ordered.episodes(
            &self.entry.source,
            &mut self.output.code,
            frames,
            &eligible,
            &mut ui.existing,
        )?;
        let stable_portraits =
            ui.projected
                .pinned_portraits(&self.entry.source, &self.output.code, frames)?;
        for p in &stable_portraits {
            schema.add(
                "portrait-binding-129",
                &[Value::Text(p.note()), Value::Text(p.code())],
            );
        }
        for link in ui.existing.references.values() {
            schema.add(
                "draw-reference-125",
                &[Value::Text(link.note()), Value::Text(link.code())],
            );
        }
        ui.existing.bind_mirrors(plan, &mut ui.projected)?;
        ui.projected.bind_mirrors(plan)?;
        for cursor in cursors {
            schema.add("wait-dialog-cursor-70", &[Value::Text(cursor)]);
        }
        for family in dialogs.anchor_signatures() {
            schema.add("relative-root-71", &[Value::Text(family)]);
        }
        ui.clicks.sign_delayed(&mut schema);
        schema.append(&registered.surface_schema);
        ui.projected.sign_owners(&mut schema);
        if router.visuals {
            // Older journals omitted vacant slots. A missing key now fails preflight.
            schema.add("actor-record-v3", &[]);
            if table_visuals {
                schema.add("actor-table-v2", &[]);
            }
        }
        for signature in &provider.signatures {
            schema.add("provider-window-52", &[Value::Text(signature.clone())]);
        }
        if provider
            .signatures
            .iter()
            .any(|s| s.starts_with("Published131\t"))
        {
            schema.add(
                "private-modal-132",
                &[Value::Text(ums_galaxy::keys::fingerprint(
                    &self.output.runtime.frames.script,
                ))],
            );
        }
        for signature in ordered.signatures() {
            schema.add("ordered-widgets-50", &[Value::Text(signature)]);
        }
        // These slots now require Hook49. Include the immutable recipe so
        // earlier banks fail the schema gate before any XML handle is touched.
        for (path, recipe) in &self.linking.xml_owners.initial_frames {
            schema.add(
                "xml-initial-69",
                &[
                    Value::Text(path.clone()),
                    Value::Text(recipe.kind.clone()),
                    Value::Text(recipe.layout.clone()),
                    Value::Text(recipe.caption.clone().unwrap_or_default()),
                ],
            );
        }
        for (path, control) in &self.linking.xml_owners.controls {
            if control.transition {
                schema.add("xml-transition-50", &[Value::Text(path.clone())]);
            }
        }
        for (path, (period, domain)) in &plan.provider_clocks {
            schema.add(
                "provider-clock50",
                &[
                    Value::Text(path.clone()),
                    Value::Text(period.clone()),
                    Value::Text(domain.clone()),
                ],
            );
        }
        let mut ages = plan.clock_ages.iter().collect::<Vec<_>>();
        ages.sort_unstable();
        for (stamp, timer) in ages {
            schema.add(
                "external-clock-age50",
                &[Value::Text(stamp.clone()), Value::Text(timer.clone())],
            );
        }
        if !self.presentation.placement_report.is_empty() {
            // Previous native builds stored handles without a journal.
            // An absent override in an old bank is not a map default.
            schema.add(
                "placement-journal-v1",
                &[Value::Text(self.presentation.placement_report.clone())],
            );
            hooks
                .entry("capture".into())
                .or_default()
                .push("UMSD47_IO(true);".into());
            hooks
                .entry("restore".into())
                .or_default()
                .push("UMSD47_IO(false);".into());
        }
        for note in panel_proofs {
            schema.add("native-panel50", &[Value::Text(note)]);
        }
        for note in &branches {
            schema.add("branch-order49", &[Value::Text(note.clone())]);
        }
        if let Some(signature) = self.linking.markers.array_signature() {
            schema.add("timed-marker-array-v1", &[Value::Text(signature)]);
        }
        for name in &self.references.banks {
            schema.add("bank", &[Value::Text(name.clone())]);
        }
        for id in &self.references.doodads {
            schema.add("doodad", &[Value::Integer(*id as i128)]);
        }
        schema.add("native-expanded-v1", &[Value::Text(self.revision.clone())]);
        // Only persist the proven provider phase. Its configuration string must
        // never leave the library, including during emergency rollback.
        for (index, path) in self.linking.private_phases.iter().enumerate() {
            if self.state.plan.local.contains(path)
                || self.includes.iter().any(|(_, src)| src.contains(path))
            {
                continue;
            }
            let key = format!("umsConfig47_{index}");
            let observed = ums_galaxy::transfer::private_phase::observe(
                &mut self.output.runtime.frames.script,
                &self.output.code,
                &mut report,
                path,
                &key,
            )?;
            let code = ums_galaxy::transfer::private_phase::template(&key, path);
            self.output.runtime.frames.script.push('\n');
            self.output.runtime.frames.script.push_str(&code);
            schema.add(
                if observed {
                    "provider-phase-118"
                } else {
                    "private-phase"
                },
                &[Value::Text(path.clone()), Value::Text(key.clone())],
            );
            hooks.entry("install".into()).or_default().extend([
                format!("{key}Base={path};"),
                format!(r#"UMSX_Bind(24,TriggerCreate("{key}Check"));"#),
            ]);
            hooks
                .entry("capture".into())
                .or_default()
                .push(format!("{key}IO(true);"));
            hooks
                .entry("restore".into())
                .or_default()
                .push(format!("{key}IO(false);"));
        }
        let vision = self.vision.restore.contains(&"UMSR47_LoadVision();");
        for (path, axes, offset) in &self.vision.entries {
            let shape = axes
                .iter()
                .map(|(_, n)| n.to_string())
                .collect::<Vec<_>>()
                .join(",");
            if let Some(ums_galaxy::vision::codec::Rule::Adopted { recipe, id }) =
                self.vision.recipes.get(path)
            {
                schema.add(
                    "vision-player-v1",
                    &[
                        Value::Text(path.clone()),
                        Value::Integer(*recipe as i128),
                        Value::Integer(*id as i128),
                    ],
                );
            }
            schema.add(
                "vision-grid",
                &[
                    Value::Text(path.clone()),
                    Value::Text(shape.clone()),
                    Value::Integer(*offset as i128),
                ],
            );
        }
        report.extend(ums_galaxy::vision::codec::describe(
            &self.vision.entries,
            &self.vision.recipes,
        ));
        for f in &inv.domains.fields {
            if f.kind == "revealer" && self.vision_owns(&f.path) {
                use ums_galaxy::{
                    inventory::lifetime::{vision_label, Vision},
                    vision::codec::Rule,
                };
                let recipe = match self.vision.recipes.get(&f.path) {
                    Some(Rule::Owned) => Some(Vision::Owned),
                    Some(Rule::Empty) => Some(Vision::Empty),
                    Some(Rule::Entire) => Some(Vision::World),
                    Some(Rule::Placed(_) | Rule::Adopted { .. }) => Some(Vision::Fixed),
                    _ => None,
                };
                let grid = self
                    .vision
                    .entries
                    .iter()
                    .any(|(path, _, n)| path == &f.path && *n > 0);
                let (status, detail) = vision_label(recipe.as_ref(), grid)
                    .map(|label| ("Supported", label))
                    .unwrap_or(("Partial", "Managed vision lifecycle"));
                report.push(format!("{status}\trevealer\t{}\t{detail}", f.path));
            }
        }
        if vision {
            if self.vision.capture.contains(&"UMSR50_SaveDurations();") {
                report.push("VisionDuration50\trevealer\tPrivate revealers, permanent or timed, without cliff checks".into());
            }
            if self.vision.capture.contains(&"UMSR47_SaveTableSight();") {
                report.push("VisionTable\trevealer\tDataTableSetRevealer".into());
            }
            report.push(
                "VisionCursor50\trevealer\tLast live source, including staged rollback".into(),
            );
            report.push(
                "VisionPreflight50\trevealer\tSparse bindings, geometry, owner and shared table"
                    .into(),
            );
        }
        report.extend(self.timers.output.diagnostics.lines().map(String::from));
        let vacancies = transfer_paths(&self.empty_ui)?;
        let mut defaults = Vec::new();
        let voices = ums_galaxy::transfer::voices::collect(
            &schedule.fields,
            &plan.absent,
            self.effect_sources(),
        );
        let profiles = ums_galaxy::transfer::banks::inspect(
            &schedule.fields,
            &self.references.banks,
            self.effect_sources(),
        )?;
        let session = ums_galaxy::transfer::banks::session::Session::collect(
            &profiles,
            &schedule.fields,
            self.references.banks.len(),
            self.effect_sources(),
            &self.linking.provider_scripts,
        )?;
        if let Some(signature) = session.signature() {
            schema.add("bank-session-122", &[Value::Text(signature)]);
        }
        let receipts = receipts::Receipts::new(
            plan,
            inv,
            cinema,
            strings(&self.media["conditional"])?.into_iter().collect(),
        );
        for f in &schedule.fields {
            schema.add(
                &f.path,
                &[
                    Value::Text(f.kind.clone()),
                    Value::List(f.axes.iter().map(|(_, n)| Value::Text(n.clone())).collect()),
                ],
            );
            if matches!(f.kind.as_str(), "Control" | "Dialog") {
                let codec = if graph.is_some() && !vacancies.contains(f.path.as_str()) {
                    "widget-graph-v1"
                } else {
                    ui.codec(self, &f.path)
                };
                schema.add("ui-codec", &[Value::Text(codec.into())]);
                if let Some(tag) = dialogs.codec(&f.path) {
                    schema.add("dialog-proof", &[Value::Text(tag.into())]);
                }
            }
            if matches!(
                f.kind.as_str(),
                "sound" | "TimerWindow" | "Cutscene" | "Objective"
            ) && plan.absent.contains(&f.path)
            {
                schema.add("empty-handle", &[Value::Text(f.path.clone())]);
            }
            if !matches!(f.kind.as_str(), "trigger" | "region")
                && !startup.fields.contains(&f.path)
                && !registered.owns(&f.path)
                && !ui.shared.derived(&f.path)
                && !vacancies.contains(f.path.as_str())
            {
                if let Some(receipt) = placements.get(&f.path) {
                    report.push(receipt.clone());
                    if let Some(code) =
                        ums_galaxy::presentation::doodads::fields::record_code(receipt)?
                    {
                        let animation = receipt
                            .starts_with(ums_galaxy::presentation::doodads::fields::ANIMATION);
                        schema.add(
                            if animation {
                                "animation-field-56"
                            } else {
                                "tint-field-52"
                            },
                            &[Value::Text(receipt.clone())],
                        );
                        placement_helpers.push(code.body);
                        checks.push(code.check);
                        hooks
                            .entry("capture".into())
                            .or_default()
                            .push(code.capture);
                        hooks
                            .entry("restore".into())
                            .or_default()
                            .push(code.restore);
                        if animation {
                            defaults.push(format!("Supported\tdoodad\t{}\tPlaced animation. Nullable identity, command, explicit absence and default-channel journal checked. Playback phase estimated. No native rendered-state readback.", f.path));
                            continue;
                        }
                        let opacity = if receipt.split('\t').count() == 8 {
                            " Active opacity tokens and replay dispatch checked."
                        } else {
                            ""
                        };
                        defaults.push(format!("Supported\tdoodad\t{}\tPlaced tint. Nullable identity, bound placement IDs and immediate color/HDR journal checked.{opacity} No native rendered-color readback.", f.path));
                        continue;
                    }
                    defaults.push(format!("Supported\tdoodad\t{}\tPlaced height. Identity, original Z and override journal checked. Rendered height has no native readback.", f.path));
                    continue;
                }
                if f.kind == "bank" {
                    let profile = &profiles[&f.path];
                    if let Some(id) = profile.ordinal() {
                        plan.bank_ordinals.insert(f.path.clone(), id);
                        schema.add(
                            "profile-reference-52",
                            &[Value::Text(f.path.clone()), Value::Integer(id as i128)],
                        );
                    }
                    defaults.push(profile.verdict(&f.path));
                    continue;
                }
                if f.kind == "doodad" {
                    defaults.push(format!("Partial\t{}\t{}\tReference by map identity only. External state stays live.",f.kind,f.path));
                    continue;
                }
                if let Some((kind, receipt)) = cleanup.get(&f.path) {
                    plan.cleanup_actors.insert(f.path.clone(), *kind);
                    schema.add("cleanup-actor-58", &[Value::Text(receipt.clone())]);
                    report.push(receipt.clone());
                    if matches!(
                        *kind,
                        ums_galaxy::transfer::cleanup::POINT_HISTORY
                            | ums_galaxy::transfer::cleanup::CHOICE
                    ) {
                        use ums_galaxy::transfer::cleanup::{
                            CHOICE, CHOICE_VERDICT, POINT_ESTIMATE, POINT_VERDICT,
                        };
                        let verdict = if *kind == CHOICE {
                            CHOICE_VERDICT
                        } else {
                            POINT_VERDICT
                        };
                        defaults.push(format!("Supported\tactor\t{}\t{verdict}", f.path));
                        report.push(format!(
                            "EstimatedVisual\tactor\t{}\t{POINT_ESTIMATE}",
                            f.path
                        ));
                    } else if matches!(
                        *kind,
                        ums_galaxy::transfer::cleanup::MASK_POINT
                            | ums_galaxy::transfer::cleanup::MASK_MODEL
                    ) {
                        use ums_galaxy::transfer::cleanup::{MASK_ESTIMATE, MASK_VERDICT};
                        defaults.push(format!("Supported\tactor\t{}\t{MASK_VERDICT}", f.path));
                        report.push(format!(
                            "EstimatedVisual\tactor\t{}\t{MASK_ESTIMATE}",
                            f.path
                        ));
                    } else if *kind == ums_galaxy::transfer::cleanup::POOL {
                        use ums_galaxy::transfer::cleanup::{POINT_ESTIMATE, POOL_VERDICT};
                        defaults.push(format!("Supported\tactor\t{}\t{POOL_VERDICT}", f.path));
                        report.push(format!(
                            "EstimatedVisual\tactor\t{}\t{POINT_ESTIMATE}",
                            f.path
                        ));
                    } else if *kind == ums_galaxy::transfer::cleanup::ATTACHED {
                        defaults.push(format!("Supported\tactor\t{}\tAttached model. Live generations, host, socket, transforms and current binding checked. Expired hosts omitted.", f.path));
                    } else {
                        defaults.push(format!("Supported\tactor\t{}\tCleanup-only actor. Factory, host or point, transform journal, removal and replay handle checked. Rendered animation phase estimated.", f.path));
                    }
                    continue;
                }
                if let Some(film) = plan.owned_films.get(&f.path) {
                    let receipt = film.receipt(&f.path);
                    schema.add("film-binding-61", &[Value::Text(receipt.clone())]);
                    report.push(receipt);
                    report.push(format!("EstimatedVisual\tCutscene\t{}\tNumeric seek from mission clock. No native playhead readback.",f.path));
                    defaults.push(format!("Supported\tCutscene\t{}\tOwned film reference. Origin, generation, retirement, audience, visibility, play state and requested seek checked. Playback cursor estimated.",f.path));
                    continue;
                }
                if let Some(receipt) = voices.get(&f.path) {
                    plan.owned_sounds.insert(f.path.clone());
                    if sound_cursors.contains(&f.path) {
                        let writes = receipt.split('\t').nth(4).ok_or("Missing voice writes")?;
                        let entry = format!(
                            "{}{}\t{writes}",
                            ums_galaxy::transfer::voices::cursor::TAG,
                            f.path
                        );
                        schema.add("last-voice-73", &[Value::Text(entry.clone())]);
                        report.push(entry);
                    }
                    schema.add("owned-sound-57", &[Value::Text(receipt.clone())]);
                    report.push(receipt.clone());
                    defaults.push(format!("Supported\tsound\t{}\tOwned playback. Publication, retirement, mapped audience, link, pause and volume checked. Playback cursor estimated.",f.path));
                    continue;
                }
                if let Some(note) = plan.ordered_goals.receipt(&f.path) {
                    schema.add("ordered-objective-v1", &[Value::Text(note.clone())]);
                    report.push(note);
                    defaults.push(format!("Supported\tObjective\t{}\tOrdered live generations, retirement and binding. Text, state, priority, audience and visibility transferred.",f.path));
                    continue;
                }
                if let Some(notes) = absent.describe(&f.path) {
                    defaults.extend_from_slice(notes);
                    continue;
                }
                if f.kind == "TimerWindow"
                    && self
                        .linking
                        .interval
                        .as_ref()
                        .is_some_and(|p| p.window == f.path)
                {
                    defaults.push(format!("Supported\tTimerWindow\t{}\tCountdown constructor, observed clock switches, localized title, style and per-seat visibility",f.path));
                    continue;
                }
                if let Some(notes) = receipts.describe(plan, f)? {
                    defaults.extend(notes);
                    continue;
                }
                if matches!(f.kind.as_str(), "Control" | "Dialog")
                    && ui.codec(self, &f.path) == "external"
                {
                    let family = ums_galaxy::transfer::registry::layout::declaration(&f.path);
                    if self.empty_ui["external"].get(&family).is_some() {
                        let note = external_notes
                            .get(&family)
                            .map(|s| format!(" Conflicting receiver. {s}."))
                            .unwrap_or_default();
                        defaults.push(format!("Partial\t{}\t{}\tLibrary-owned widget. Saved flags require a surviving provider instance.{note}", f.kind,f.path));
                        continue;
                    }
                }
                let status = if self.values["types"].get(&f.path).is_some() {
                    "Supported"
                } else {
                    "Partial"
                };
                defaults.push(format!(
                    "{status}\t{}\t{}\tNative field transfer",
                    f.kind, f.path
                ));
            }
        }
        let has = |kind: &str| schedule.fields.iter().any(|f| f.kind == kind);
        if absent.playback {
            schema.add("sound-audience-v1", &[]);
        }
        for note in &startup.output.notes {
            schema.add("startup-array", &[Value::Text(note.clone())]);
        }
        checks.extend_from_slice(&startup.output.checks);
        checks.extend_from_slice(&self.linking.xml_owners.checks);
        let mut setup = Setup {
            branches: !branches.is_empty(),
            startup_arrays: !startup.fields.is_empty(),
            hosts: startup.hosts.clone(),
            cinema,
            visuals: router.visuals,
            table_visuals,
            revision: self.revision.clone(),
            schema: schema.key(),
            axes: schedule
                .fields
                .iter()
                .map(|f| f.axes.len())
                .max()
                .unwrap_or(0),
            boards: !plan.boards.is_empty() || inv.handles.creates_board,
            motion: !self.references.moving.is_empty(),
            sparse: !plan.sparse.is_empty(),
            color_runs: has("color"),
            sound_link: has("soundlink"),
            index_controls: self
                .output
                .runtime
                .frames
                .script
                .contains("void UMSW_Track("),
            ..Default::default()
        };
        setup.retired = ui.shared.retired();
        setup.slots = setup.slots.max(ui.portraits.slots);
        setup.family_history = ui.pairs.history;
        let mut closing = Closing {
            copies: ui.staged.copies.clone(),
            units: serde_json::from_value(self.triggers["unitTargets"].clone())
                .map_err(|e| e.to_string())?,
            labels,
            ..Default::default()
        };
        let mut helpers = Helpers {
            boards: setup.boards,
            motion: self
                .references
                .moving
                .iter()
                .map(|&id| u32::try_from(id).map_err(|_| format!("Invalid placed region {id}")))
                .collect::<Result<_, _>>()?,
            sounds: absent.playback,
            timer_windows: has("TimerWindow"),
            private_windows: !plan.checked_windows.is_empty(),
            reconnect: !router.events.reconnect.is_empty(),
            ..Default::default()
        };
        helpers.user =
            serde_json::from_value(inv.user_data["fields"].clone()).map_err(|e| e.to_string())?;
        closing.fields = helpers.user.clone();
        checks.extend(strings(&inv.user_data["check"])?);
        helpers.families =
            serde_json::from_value(inv.tables["families"].clone()).map_err(|e| e.to_string())?;
        for key in ["capture", "install"] {
            hooks
                .entry(key.into())
                .or_default()
                .extend(strings(&inv.tables[key])?);
        }
        report.extend(strings(&inv.tables["report"])?);
        let generated = helpers.emit();
        let mut lines = startup.output.lines.clone();
        lines.extend(generated.lines);
        lines.extend(speed);
        lines.extend(point_actors);
        if !plan.clock_ages.is_empty() || !plan.provider_clocks.is_empty() {
            lines.push(ums_galaxy::transfer::PROVIDER_TIME.into());
        }
        if !plan.clock_ages.is_empty() {
            lines.push(
                include_str!("../../../../../src/ums_scenario/galaxy/ClockAge50.galaxy").into(),
            );
        }
        if !plan.empty_controls.is_empty() {
            lines.push(
                include_str!("../../../../../src/ums_scenario/galaxy/EmptyControl50.galaxy").into(),
            );
        }
        if !plan.member_goals.is_empty() || plan.ordered_goals.first().is_some() {
            lines.push(
                include_str!("../../../../../src/ums_scenario/galaxy/ObjectiveMember50.galaxy")
                    .into(),
            );
            if plan.ordered_goals.first().is_some() {
                lines.push(ums_galaxy::transfer::objectives::helpers().into());
            }
        }
        report.extend(generated.report);
        lines.append(&mut self.replay.lines);
        checks.append(&mut self.replay.checks);
        // A replay references its original sequence of operations. Preserve
        // source order and all candidates so ambiguity fails packed validation.
        for (index, line, owner, recipe) in &self.regions.batches.records {
            let path = if *index == 0 {
                "MapScript.galaxy"
            } else {
                self.includes
                    .get(*index - 1)
                    .ok_or("Missing batch source file")?
                    .0
                    .as_str()
            };
            report.push(format!("RegionBatch49\t{path}:{line}\t{owner}\t{recipe}"));
        }
        report.append(&mut self.replay.report);
        setup.tables = self.triggers["dispatch"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t[0].as_str().map(String::from))
            .collect();
        closing.local = self
            .regions
            .listeners
            .local
            .iter()
            .map(|(guard, _)| guard.clone())
            .collect();
        closing.unions = self.observers.unions.iter().cloned().collect();
        closing.batches = self.regions.batches.batches.len();
        closing.circles = self
            .observers
            .circles
            .iter()
            .map(|(p, c)| (p.clone(), c.0.to_string()))
            .collect();
        if self.camera_sites > 0 {
            checks.push(r#"    if (!UMS49_CameraIO(false)) { DataTableSetString(true,"UMS.Block","Invalid camera bounds"); return false; }"#.into());
        }
        // The linker inserts the full campaign variant before the workers.
        // Emitting the base template here as well defines every film API twice.
        let mut world = World {
            actors: router.visuals,
            actor_table: table_visuals,
            external: !router.widgets.external.is_empty(),
            campaign: ums_galaxy::transfer::modules::campaign::used(&self.linking.marker_origin)?,
            camera: self.camera_sites > 0,
            mask: has("bitmask"),
            ..Default::default()
        };
        setup.ai = world.campaign;
        registered.install(
            &mut world,
            &mut setup,
            &mut router,
            &mut checks,
            &mut report,
            &mut hooks,
        )?;
        setup.isolated_io = world.isolated_io();
        let mut bindings = if has_regions {
            vec![self.region_fields["fields"]
                .as_str()
                .ok_or("Missing region codec")?
                .into()]
        } else {
            vec![]
        };
        // A bank reference restores only the map's handle, never the contents of
        // a player's external profile. Keep the order used by its ordinal codec.
        for (kind, template, keys) in [
            (
                "bank",
                include_str!("../../../../../src/ums_scenario/galaxy/BankReference.galaxy"),
                self.references.banks.clone(),
            ),
            (
                "doodad",
                include_str!("../../../../../src/ums_scenario/galaxy/DoodadReference.galaxy"),
                self.references
                    .doodads
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            ),
        ] {
            if has(kind) {
                plan.bindings.insert(kind.into());
                bindings.push(crate::references::definition(template, kind, &keys)?);
            }
        }
        let modules = world.emit(bindings, strings(&self.region_fields["helpers"])?);
        report.extend(modules.report);
        lines.extend(modules.lines);
        lines.extend(terrain);
        if !plan.cleanup_actors.is_empty() {
            lines.push(ums_galaxy::transfer::cleanup::CODE.into());
            if plan
                .cleanup_actors
                .values()
                .any(|&v| v == ums_galaxy::transfer::cleanup::POINT_HISTORY)
            {
                lines.push(ums_galaxy::transfer::cleanup::POINT_CODE.into());
            }
            if plan.cleanup_actors.values().any(|&v| {
                matches!(
                    v,
                    ums_galaxy::transfer::cleanup::MASK_POINT
                        | ums_galaxy::transfer::cleanup::MASK_MODEL
                )
            }) {
                lines.push(ums_galaxy::transfer::cleanup::MASK_CODE.into());
            }
            if plan
                .cleanup_actors
                .values()
                .any(|&v| v == ums_galaxy::transfer::cleanup::ATTACHED)
            {
                lines.push(ums_galaxy::transfer::cleanup::ATTACHED_CODE.into());
            }
            if self.output.runtime.frames.script.contains("UMSV63_Owner(") {
                lines.push(ums_galaxy::transfer::cleanup::SHARED_CODE.into());
            }
        }
        lines.extend(placement_helpers);
        if let Some(p) = &self.linking.interval {
            lines.push(p.body.clone());
        }
        if let Some(s) = &self.linking.screens {
            lines.push(s.code.clone());
        }
        registered.install_modules(&mut lines);
        if self.event_runtime.is_empty() && self.output.runtime.frames.script.is_empty() {
            lines.extend(self.cinema.iter().cloned());
        }
        let count = self
            .panels
            .families
            .iter()
            .filter(|(p, ..)| !registered.owns(p))
            .count();
        if count > 0 {
            return Err(format!(
                "Expanded needs lifecycle bindings for {count} panel families"
            ));
        }
        self.linking
            .markers
            .install(&mut lines, &mut hooks, &mut report);
        hooks
            .entry("capture".into())
            .or_default()
            .extend(self.vision.capture.iter().copied().map(String::from));
        hooks
            .entry("restore".into())
            .or_default()
            .extend(self.vision.restore.iter().copied().map(String::from));
        if let Some(g) = &graph {
            for helper in ums_galaxy::transfer::widget_graph::HELPERS {
                install_helper(&mut lines, helper);
            }
            lines.push(g.rule());
            lines.push(ums_galaxy::transfer::widget_graph::JOURNAL.into());
        } else {
            self.install_widgets(&schedule, &ui, &mut lines, &mut report)?;
        }
        ui.shared
            .install(&mut router, &mut lines, &mut checks, &mut report)?;
        ui.projected.install(&mut lines, &mut checks, &mut report)?;
        if !stable_portraits.is_empty() {
            install_helper(
                &mut lines,
                ums_galaxy::transfer::seat_windows::stream::portrait::RUNTIME,
            );
            for p in &stable_portraits {
                lines.push(p.code());
                report.push(p.note());
                checks.push(p.call(1));
                hooks.entry("capture".into()).or_default().push(p.call(0));
                hooks.entry("restore".into()).or_default().push(p.call(2));
            }
        }
        ordered.install(
            &mut lines,
            &mut checks,
            &mut hooks,
            &mut report,
            &mut self.output.runtime.frames.script,
        )?;
        ui.builders.install(&mut lines, &mut checks, &mut report)?;
        ui.staged.install(
            &mut lines,
            &mut checks,
            &mut report,
            &mut self.output.runtime.frames.script,
        )?;
        ui.images.install(&mut lines, &mut checks, &mut report)?;
        ui.portraits.install(&mut lines, &mut checks, &mut report)?;
        ui.pairs.install(&mut lines, &mut checks, &mut report);
        ui.existing
            .install(plan, &schedule, &mut lines, &mut checks)?;
        ui.clicks.install(&mut lines, &mut checks, &mut report)?;
        dialogs.install(
            &mut setup,
            &ui.pairs.members,
            &mut lines,
            &mut checks,
            &mut report,
        )?;
        registered.install_frame_members(&mut lines);
        let pipeline = Pipeline {
            schedule: &schedule,
            setup: &setup,
            plan,
            router: &router,
            closing: &closing,
        };
        let mut body =
            pipeline.compile(registered.links.clone(), prime, diagnostics, |site, _| {
                let row = site.row;
                if matches!(row.kind.as_str(), "Control" | "Dialog") {
                    if let Some(g) = &graph {
                        if !vacancies.contains(row.path.as_str()) {
                            return g.step(row, setup.index_controls);
                        }
                    }
                    if let Some(window) = dialogs.get(&row.path) {
                        return window.emit(plan, row);
                    }
                    let mut out =
                        dialogs.child(row, ui.step(self, plan, row, setup.index_controls)?)?;
                    // UMSW48_ValidControl checks this presence before the
                    // worker may resolve its key, including non-clickable art.
                    if row.phase == ums_galaxy::transfer::Phase::Save
                        && registered.indexed_borrows.contains(&row.path)
                    {
                        out.code.insert_str(
                            0,
                            &format!(r#"UMS_SaveBool(k+"UILive",{}>0); "#, row.field),
                        );
                    }
                    return Ok(out);
                }
                let code = match row.kind.as_str() {
                    "timer" => surface::timer(plan, row, clocks.private.contains(&row.path)),
                    "TimerWindow"
                        if self
                            .linking
                            .interval
                            .as_ref()
                            .is_some_and(|p| p.window == row.path) =>
                    {
                        "if (!UMS_IntervalIO(2)) { return; }".to_owned()
                    }
                    "TimerWindow" => {
                        surface::countdown(plan, row, clocks.direct.get(&row.path).cloned())?
                    }
                    other => return Err(format!("Unresolved {other} {}", row.path)),
                };
                Ok(Output {
                    code,
                    ..Default::default()
                })
            })?;
        absent.verify_films(&pipeline, &body)?;
        ui.projected.verify_native_panels(&pipeline, &body)?;
        ui.existing.verify(&pipeline, &body)?;
        report.extend(provider.verify(&pipeline, &body)?);
        dialogs.verify(&pipeline, &body)?;
        sounds::install(&pipeline, &mut body, &mut lines, &mut hooks)?;
        if !sound_cursors.is_empty() {
            use ums_galaxy::transfer::voices::cursor;
            if !sound_cursors.iter().all(|p| plan.owned_sounds.contains(p)) {
                return Err("Lost last sound ownership".into());
            }
            // Some library functions appear before the generated workers.
            // Declare the getter before includes, preserving a possible BOM.
            let prefix = if self.output.code.starts_with('\u{feff}') {
                '\u{feff}'.len_utf8()
            } else {
                0
            };
            self.output.code.insert_str(prefix, cursor::DECLARATION);
            lines.push(cursor::BIND.into());
            hooks
                .entry("capture".into())
                .or_default()
                .push(cursor::CAPTURE.into());
            body.checks.push(cursor::CHECK.into());
            hooks
                .entry("restore".into())
                .or_default()
                .push(cursor::RESTORE.into());
        }
        report.extend(ui.staged.verify_slots(&pipeline, &body, &checks)?);
        report.extend(control_proofs::verified(self, &ui, &pipeline, &body)?);
        ui.certify_delayed(self, &dialogs, &pipeline, &mut body, &mut report)?;
        for line in &mut body.lines {
            if line == "void UMS_AutoPrepare() {" {
                *line = "void UMS_AutoPrepareFields() {".into();
            }
        }
        lines.extend(body.lines);
        checks.extend(body.checks);
        ui::append_transfers(&mut report, body.report);
        schedule::append_defaults(&mut report, defaults);
        ums_galaxy::transfer::banks::link(
            &profiles,
            &schedule.fields,
            &mut report,
            &mut lines,
            &mut hooks,
        );
        session.link(&profiles, &mut report, &mut lines, &mut hooks, &mut checks);
        ums_galaxy::transfer::provider_clock::install(
            &mut self.output.runtime.frames.script,
            &mut report,
            &provider.captions,
        )?;
        ums_galaxy::transfer::provider_clock::sheets::install(
            &mut self.output.runtime.frames.script,
            &mut report,
            &self.linking.provider_scripts,
            &self.output.notes,
            &self.output.runtime.frames.notes,
        )?;
        let mut readback = std::mem::take(&mut self.linking.xml_owners.readback);
        readback.extend(ui.registered.readback);
        readback.extend(provider.readback);
        readback.extend(ui.staged.readback);
        readback.extend(body.readback);
        readback.extend(ui.clicks.readback);
        lines.push(setup.prepare_with_graph(
            &readback,
            ui.shared.stock(),
            &closing.labels,
            graph.is_some(),
        )?);
        lines.extend(setup.validation(
            checks,
            &closing.labels,
            !ui.shared.is_empty(),
            !plan.static_refs.is_empty(),
            vision,
        )?);
        hooks
            .entry("install".into())
            .or_default()
            .push(r#"UMSX_Bind(24,TriggerCreate("UMS_AutoCheckFields"));"#.into());
        if cinema {
            let install = hooks.entry("install".into()).or_default();
            for (id, name) in [
                (21, "UMS_FilmHold"),
                (22, "UMS_FilmReleaseHold"),
                (20, "UMS_FilmResume"),
            ] {
                install.push(format!(r#"UMSX_Bind({id},TriggerCreate("{name}"));"#));
            }
        }
        let (adapter, mut review) = lifecycle::finish(lines, report, None)?;
        live_windows::explain(self, ast, &mut review);
        Ok((adapter, review, hooks))
    }
}
