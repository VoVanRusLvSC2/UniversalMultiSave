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

mod pointers;
pub(super) mod startup;
mod ui;
pub(super) struct Linking {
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
            project.mods.clone(),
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
        let (adapter, review, hooks) = m.adapter().map_err(invalid)?;
        let id = m.entry.id.clone();
        let slots = m.entry.slots.clone();
        let counts = (m.presentation.conditions, m.presentation.guards);
        let program = m
            .program(adapter, review, hooks, helpers)
            .map_err(invalid)?;
        let (xml, compiled) = program
            .link(&mut ast, &effects, &id, Some(counts))
            .map_err(super::failed)?;
        // A vision claim must match the phase bodies that actually ship.
        let rows = compiled
            .review
            .lines()
            .map(String::from)
            .collect::<Vec<_>>();
        let words = ums_galaxy::tokens(compiled.code.trim_start_matches('\u{feff}'))
            .map(|t| t.map(|t| t.text).map_err(|e| invalid(e.to_string())))
            .collect::<io::Result<Vec<_>>>()?;
        ums_galaxy::vision::packed::transaction(&words, &rows).map_err(invalid)?;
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
            workers: self.output.runtime.frames.script,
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

    fn vision_owns(&self, path: &str) -> bool {
        let family = ums_galaxy::transfer::registry::layout::declaration(path);
        !self.vision.capture.is_empty()
            && !self.vision.restore.is_empty()
            && self.vision.owners.iter().any(|owner| owner == &family)
            && (self.vision.entries.is_empty()
                || self.vision.entries.iter().any(|(name, _, _)| name == path))
    }

    fn schedule(&self) -> Result<Schedule, String> {
        let mut fields = vec![];
        let mut missing = vec![];
        let mut seen = HashSet::new();
        let regions = transfer_paths(&self.region_fields)?;
        let vacancies = transfer_paths(&self.empty_ui)?;
        let triggers: HashSet<_> = self.triggers["steps"]
            .as_array()
            .ok_or("Missing trigger transfers")?
            .iter()
            .filter_map(|s| s[0].as_str())
            .collect();
        for f in &self.inventory.domains.fields {
            let path = &f.path;
            if !seen.insert(path) {
                return Err(format!("Duplicate field {path}"));
            }
            if f.kind == "revealer" && self.vision_owns(path) {
                continue;
            }
            if f.kind == "int"
                && self.countdowns["registry"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|name| name == path))
            {
                continue;
            }
            if self.linking.markers.owns(path) {
                continue;
            }
            let family = ums_galaxy::transfer::registry::layout::declaration(path);
            // Dispatch tables and invocation-owned actors already have one writer.
            if (f.kind == "trigger" && self.linking.dispatched.contains(path))
                || (f.kind == "actor"
                    && ["transferred", "repaint"].iter().any(|k| {
                        self.media[*k]
                            .as_array()
                            .is_some_and(|v| v.iter().any(|p| p == path))
                    }))
            {
                continue;
            }
            // Match the exact AST field, never every bank in the same record.
            if f.kind == "bank"
                && self
                    .profile_aliases
                    .iter()
                    .any(|r| r.split('\t').nth(2) == Some(path))
            {
                continue;
            }
            let kind = if (f.kind == "bank" && !self.references.banks.is_empty())
                || (f.kind == "doodad" && !self.references.doodads.is_empty())
            {
                f.kind.as_str()
            } else if regions.contains(path.as_str())
                || self.area_aliases["staticRefs"].get(path).is_some()
            {
                "region"
            } else if vacancies.contains(path.as_str()) {
                "int"
            } else if let Some(t) = self.empty_ui["external"]
                .get(&family)
                .and_then(|v| v.as_str())
                .filter(|t| matches!(*t, "Control" | "Dialog") && f.kind == "int")
            {
                t
            } else if self.linking.xml_owners.controls.contains_key(path)
                || self.linking.startup.fields.contains(path)
                || (self.linking.widgets.contains_key(path) && f.axes.is_empty())
            {
                "Control"
            } else if self.private_window(path) && f.axes.is_empty() {
                "Dialog"
            } else if f.kind == "int"
                && self
                    .inventory
                    .handles
                    .boards
                    .contains(&ums_galaxy::transfer::registry::layout::declaration(path))
            {
                "int"
            } else if triggers.contains(path.as_str()) {
                "trigger"
            } else if let Some(t) = self.values["types"][path].as_str() {
                t
            } else if let Some(t) = self.countdowns["types"][path].as_str() {
                t
            } else if let Some(t) = self.media["types"][path]
                .as_str()
                .filter(|k| matches!(*k, "sound" | "Objective" | "Cutscene" | "actor"))
            {
                t
            } else {
                let hint = self
                    .inventory
                    .handles
                    .hints
                    .get(&family)
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| f.kind.clone());
                missing.push(format!("{hint} {path}"));
                continue;
            };
            fields.push(Field {
                path: path.clone(),
                kind: kind.into(),
                axes: f.axes.clone(),
            });
        }
        if !missing.is_empty() {
            return Err(format!(
                "Expanded needs additional field transfers ({}): {}",
                missing.len(),
                missing[..missing.len().min(12)].join(", ")
            ));
        }
        let order = Order {
            rows: fields
                .iter()
                .map(|f| (f.path.clone(), f.kind.clone()))
                .collect(),
            ..Default::default()
        };
        let (common, _) = order.indices(false)?;
        let (prepare, bounds) = order.indices(true)?;
        Ok(Schedule {
            fields,
            common,
            prepare,
            bounds,
            branches: Default::default(),
            live: Names::new(),
            images: Names::new(),
        })
    }

    fn adapter(&mut self) -> Result<(String, String, Hooks), String> {
        let schedule = self.schedule()?;
        let inv = &self.inventory;
        let mut clocks = Clocks::from_inventory(inv).map_err(|e| format!("{e:?}"))?;
        let plan = &mut clocks.plan;
        plan.sparse = std::mem::take(&mut self.linking.sparse);
        plan.absent.extend(strings(&self.countdowns["absent"])?);
        plan.absent.extend(strings(&self.media["absent"])?);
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
        let table_visuals = self.output.code.contains("void UMSV47_DataTableSetActor(");
        let cinema = self.cinema.is_some();
        let mut router = Router {
            cinema,
            visuals: table_visuals || !plan.visual_paths.is_empty(),
            events,
            ..Default::default()
        };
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
        for name in &self.references.banks {
            schema.add("bank", &[Value::Text(name.clone())]);
        }
        for id in &self.references.doodads {
            schema.add("doodad", &[Value::Integer(*id as i128)]);
        }
        schema.add("native-expanded-v1", &[Value::Text(self.revision.clone())]);
        let vision = self.vision.restore.contains(&"UMSR47_LoadVision();");
        for (path, axes, offset) in &self.vision.entries {
            let shape = axes
                .iter()
                .map(|(_, n)| n.to_string())
                .collect::<Vec<_>>()
                .join(",");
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
                    Some(Rule::Empty) => Some(Vision::Empty),
                    Some(Rule::Entire) => Some(Vision::World),
                    Some(Rule::Placed(_)) => Some(Vision::Fixed),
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
        for f in &schedule.fields {
            schema.add(
                &f.path,
                &[
                    Value::Text(f.kind.clone()),
                    Value::List(f.axes.iter().map(|(_, n)| Value::Text(n.clone())).collect()),
                ],
            );
            if !matches!(f.kind.as_str(), "trigger" | "region")
                && !startup.fields.contains(&f.path)
                && !vacancies.contains(f.path.as_str())
            {
                if matches!(f.kind.as_str(), "bank" | "doodad") {
                    report.push(format!("Partial\t{}\t{}\tReference by map identity only. External state stays live.",f.kind,f.path));
                    continue;
                }
                let status = if self.values["types"].get(&f.path).is_some() {
                    "Supported"
                } else {
                    "Partial"
                };
                report.push(format!(
                    "{status}\t{}\t{}\tNative field transfer",
                    f.kind, f.path
                ));
            }
        }
        let has = |kind: &str| schedule.fields.iter().any(|f| f.kind == kind);
        for note in &startup.output.notes {
            schema.add("startup-array", &[Value::Text(note.clone())]);
        }
        checks.extend_from_slice(&startup.output.checks);
        checks.extend_from_slice(&self.linking.xml_owners.checks);
        let mut setup = Setup {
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
        let mut closing = Closing {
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
            sounds: has("sound"),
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
            hooks.insert(key.into(), strings(&inv.tables[key])?);
        }
        report.extend(strings(&inv.tables["report"])?);
        let generated = helpers.emit();
        let mut lines = startup.output.lines.clone();
        lines.extend(generated.lines);
        report.extend(generated.report);
        lines.append(&mut self.replay.lines);
        checks.append(&mut self.replay.checks);
        report.append(&mut self.replay.report);
        setup.tables = self.triggers["dispatch"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t[0].as_str().map(String::from))
            .collect();
        closing.circles = self
            .observers
            .circles
            .iter()
            .map(|(p, c)| (p.clone(), c.0.to_string()))
            .collect();
        if self.camera_sites > 0 {
            checks.push(r#"    if (!UMS49_CameraIO(false)) { DataTableSetString(true,"UMS.Block","Invalid camera bounds"); return false; }"#.into());
        }
        let world = World {
            cinema,
            actors: router.visuals,
            actor_table: table_visuals,
            external: !router.widgets.external.is_empty(),
            campaign: ums_galaxy::transfer::modules::campaign::used(&self.linking.marker_origin)?,
            camera: self.camera_sites > 0,
            mask: has("bitmask"),
            ..Default::default()
        };
        setup.ai = world.campaign;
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
        for (kind, count) in [
            ("panel families", self.panels.families.len()),
            ("region batches", self.observers.batches.len()),
            ("region unions", self.observers.unions.len()),
            ("local listeners", self.regions.listeners.local.len()),
        ] {
            if count != 0 {
                return Err(format!(
                    "Expanded needs lifecycle bindings for {count} {kind}"
                ));
            }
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
        self.install_widgets(&schedule, &mut lines, &mut report)?;
        let pipeline = Pipeline {
            schedule: &schedule,
            setup: &setup,
            plan,
            router: &router,
            closing: &closing,
        };
        let mut body = pipeline.compile(vec![], vec![], vec![], |site, _| {
            let row = site.row;
            if matches!(row.kind.as_str(), "Control" | "Dialog") {
                return self.widget_step(plan, row, setup.index_controls);
            }
            let code = match row.kind.as_str() {
                "timer" => surface::timer(plan, row, clocks.private.contains(&row.path)),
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
        for line in &mut body.lines {
            if line == "void UMS_AutoPrepare() {" {
                *line = "void UMS_AutoPrepareFields() {".into();
            }
        }
        lines.extend(body.lines);
        checks.extend(body.checks);
        report.extend(body.report);
        let mut readback = std::mem::take(&mut self.linking.xml_owners.readback);
        readback.extend(body.readback);
        lines.push(setup.prepare(&readback, false, &closing.labels)?);
        lines.extend(setup.validation(
            checks,
            &closing.labels,
            false,
            !plan.static_refs.is_empty(),
            vision,
        )?);
        hooks
            .entry("install".into())
            .or_default()
            .push(r#"UMSX_Bind(24,TriggerCreate("UMS_AutoCheckFields"));"#.into());
        let (adapter, review) = lifecycle::finish(lines, report, None)?;
        Ok((adapter, review, hooks))
    }
}
