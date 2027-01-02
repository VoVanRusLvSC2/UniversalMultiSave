//! Native input-to-handler compilation. Only the private staging directory
//! receives startup edits. No checkpoint package is published at this stage.
use super::{engine, failed, frontend, Compiler};
use crate::{
    archive,
    components::invalid,
    dependencies,
    gui::{entry, expanded, inputs},
    project::Project,
    references::Manifest,
};
use serde_json::{json, Value};
use std::{fs, io, path::Path};
use ums_galaxy::{
    effects::{dependencies::Library, LIBRARY_WAITS},
    frames::entry::Catalog,
};
use ums_recovery::{
    analysis::{region_origins::Graph, Analysis},
    Failure,
};

pub mod native;
pub struct Module {
    linking: native::Linking,
    pub references: Manifest,
    pub vision: sight::Lifecycle,
    pub presentation: presentation::Plan,
    pub inventory: inventory::Inventory,
    pub triggers: Value,
    pub empty_ui: Value,
    pub layouts: Value,
    pub region_fields: Value,
    pub media: Value,
    pub countdowns: Value,
    pub values: Value,
    pub area_aliases: Value,
    pub camera_sites: usize,
    pub replay: ums_galaxy::transfer::listeners::Output,
    pub observers: observers::Journal,
    pub regions: ums_recovery::analysis::region_origins::Regions,
    pub panels: ums_recovery::analysis::panels::Panels,
    pub anonymous: ums_galaxy::inventory::widget_sites::slots::Plan,
    pub profile_aliases: Vec<String>,
    pub clock_ages: crate::library::widgets::ByName,
    pub library_state: Vec<String>,
    pub revision: String,
    pub pins: crate::gui::records::Bindings,
    pub fields: Vec<ums_galaxy::storage::Field>,
    pub state: crate::gui::storage::State,
    pub wait_sites: usize,
    pub entry: entry::Entry,
    pub clocks: std::collections::BTreeMap<String, Vec<String>>,
    pub cinema: Option<String>,
    pub phase: ums_galaxy::transfer::lifecycle::HandlerPhase,
    pub timers: ums_galaxy::events::clocks::Plan,
    pub event_runtime: String,
    pub event_report: String,
    pub includes: Vec<(String, String)>,
    pub output: expanded::Output,
}

impl Module {
    /// Summarize emitted transfers without duplicating generated Galaxy in
    /// the wizard payload. An emitted operation is not a gameplay verdict.
    pub fn transfer_summary(&self) -> Value {
        let xml = self.layouts["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s[0].as_str())
            .collect::<Vec<_>>();
        let mut xml_issues = self
            .library_state
            .iter()
            .filter_map(|line| {
                line.strip_prefix("ExternalLayoutDeferred\tControl\t")
                    .map(String::from)
            })
            .collect::<Vec<_>>();
        if let Some(reason) = self.layouts["reason"].as_str() {
            xml_issues.extend(
                self.layouts["deferred"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|key| format!("{key} · {reason}")),
            );
        }
        let count = |p: &Value| p["steps"].as_array().map_or(0, Vec::len);
        json!({
            "values":count(&self.values),"regions":areas::summary(&self.region_fields,&self.area_aliases),
            "triggers":count(&self.triggers),
            "emptyUI":count(&self.empty_ui),
            "xmlControls":xml,"xmlIssues":xml_issues,
            "media":self.media["types"],
            "countdowns":self.countdowns["types"],
            "registry":self.countdowns["registry"],
            "repaint":self.media["repaint"],
            "transferred":self.media["transferred"],
            "clockIssues":self.countdowns["deferred"],
            "mediaIssues":self.media["deferred"]
        })
    }

    /// Keep include order and worker identity in the interchange artifact.
    /// This is compiler output, not a playable map or a state-coverage claim.
    pub fn artifact(&self) -> Value {
        let out = &self.output;
        let receipts = out
            .receipts
            .iter()
            .map(|r| {
                json!({
                    "owner":r.owner,"handle":r.handle,"widths":r.widths
                })
            })
            .collect::<Vec<_>>();
        let notes = out
            .notes
            .iter()
            .chain(&out.runtime.frames.notes)
            .collect::<Vec<_>>();
        let plan = &self.state.plan;
        let refs = &self.references;
        let mut artifact = json!({
        "references":{
            "banks":refs.banks, "doodads":refs.doodads, "points":refs.points, "units":refs.units,
            "regions":refs.regions.ids, "labels":refs.regions.labels, "moving":refs.moving
        },
        "presentation": self.presentation.artifact(),
        "fieldInventory":self.inventory.artifact(),
        "xmlControls":self.layouts,
        "countdowns":self.countdowns,"media":self.media,"typedValues":self.values,"emptyUI":self.empty_ui,"triggerPlan":self.triggers,"areaAliases":self.area_aliases,
        "namedInputs":self.observers.named_inputs,"keyInputs":self.observers.key_inputs,"unitInputs":self.observers.unit_inputs,
        "regionOwnership":{
            "vision":self.vision.artifact(),"cameraSites":self.camera_sites,
            "replay":{"helpers":self.replay.lines,"checks":self.replay.checks,"report":self.replay.report},
            "circles":self.observers.circles,
            "observedBatches":self.observers.batches,
            "dispatch":self.triggers["dispatch"],
            "observedUnions":self.observers.unions,
            "eventBatches":self.regions.batches.batches.iter().map(|b|(&b.guard,&b.ops,&b.handlers)).collect::<Vec<_>>(),
            "registrations":self.regions.batches.records,
            "local":self.regions.listeners.local, "unions":self.regions.listeners.unions,
            "placed":self.regions.placed,"computed":self.regions.computed,"scope":self.regions.scope,
            "private":self.regions.private,"rectangles":self.regions.rectangles,
            "families":self.regions.families,"forwarded":self.regions.forwarded,"startup":self.regions.startup,
            "moving":self.regions.moving,"arguments":self.regions.arguments
        },
        "privatePanels":{
            "families":self.panels.families, "labels":self.panels.labels, "variants":self.panels.variants
        },
        "anonymousControls":{
            "owners": self.anonymous.anonymous,"recipes":self.anonymous.recipes,
            "effects":self.anonymous.effects,"images":self.anonymous.images,
            "transfers":self.anonymous.transfers
        },"profileAliases":self.profile_aliases,"clockAges":self.clock_ages,"libraryState":self.library_state,"editorStorage":{
            "revision":self.revision,"pins":self.pins,"fields":self.fields
        },"scriptStorage":{
            "scope":"map-custom-scripts-and-local-includes",
            "fields":plan.storage.fields,"handles":self.state.hints,
            "sizes":plan.storage.external_sizes,"bankDiagnostics":plan.banks,
            "warnings":plan.warnings
        },"stage":"expanded-handlers","map":self.entry.id,"slots":self.entry.slots,
            "triggers":out.xml,"source":out.code,"includes":self.includes,
            "libraryClocks":self.clocks,"libraryOwners":out.runtime.owners,"cinema":self.cinema,"handlerPhase":{"early":self.phase.early,"late":self.phase.late,"hooks":self.phase.hooks},"timerBindings":{"keys":self.timers.keys,"runtime":self.timers.output.runtime,"report":self.timers.output.diagnostics},"eventBindings":{"runtime":self.event_runtime,"report":self.event_report},"runtime":out.runtime.frames.script,"workers":out.runtime.frames.workers,"waitSites":self.wait_sites,"receipts":receipts,"notes":notes,
            "routes":out.routes,"controlSites":out.runtime.frames.sites,
            "screenCallback":out.runtime.frames.screen});
        let private = &self.panels.registered;
        artifact["privateFactories"] = json!({
            "borrowed":private.borrowed,"locals":private.locals,
            "code":private.factories.code,
            "notes":private.factories.notes,
            "layers":private.layers,
            "payloads":private.payloads,
            "links":private.links,
            "deferred":private.deferred,
            "delayed":private.delayed,
            "repairs":private.repairs
        });
        artifact["regionFields"] = self.region_fields.clone();
        artifact
    }
}

mod areas;
pub mod countdowns;
mod dialog_bindings;
mod dialog_families;
pub mod empty_ui;
mod imports;
mod indexed_ui;
mod inventory;
mod layouts;
mod live_builders;
mod live_properties;
mod live_providers;
mod live_ui;
mod live_windows;
mod loop_ui;
mod media;
mod observers;
mod presentation;
mod registered_ui;
mod retained_ui;
mod scalar_ui;
mod selected_ui;
mod shared_ui;
mod sight;
mod startup_windows;
mod timers;
mod triggers;
mod values;
pub use values::classify as classify_transfers;

/// Keep both the ordered source inventory and the sparse publish list current.
fn replace_include(
    includes: &mut [(String, String)],
    files: &mut Vec<(usize, String)>,
    index: usize,
    text: String,
) -> Result<(), Failure> {
    includes
        .get_mut(index)
        .ok_or_else(|| Failure::InvalidPlan("Missing observed include".into()))?
        .1 = text.clone();
    if let Some((_, body)) = files.iter_mut().find(|(i, _)| *i == index) {
        *body = text;
    } else {
        files.push((index, text));
    }
    Ok(())
}

impl Compiler<'_> {
    fn handlers(
        &mut self,
        project: &Project,
        folder: &Path,
        library: Library,
        events: &Catalog,
        adapter: &Path,
        roots: &[std::path::PathBuf],
    ) -> Result<Module, Failure> {
        let effects = engine(&library);
        let mut tree = Analysis {
            frontend: self.tools,
            worker: &mut self.syntax,
            cache: &self.cache,
            policy: self.queries.policy(),
        };
        let mut ast = Analysis {
            frontend: self.tools,
            worker: &mut self.worker,
            cache: &self.cache,
            policy: self.queries.policy(),
        };
        // Startup staging writes MapScript. Keep the same pre-edit identity as the packager.
        let revision =
            crate::sources::revision(folder).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
        let entry = entry::prepare(
            &ast,
            &effects,
            folder,
            Some((&project.id, &project.title)),
            project.players.as_deref(),
        )?;
        let inputs = inputs::collect(&ast, &effects, folder, &entry.document, &entry.source)?;
        let originals = inputs.locals.clone();
        let mut bodies = vec![inputs.published];
        let mut paths = Vec::new();
        for (path, body) in inputs.locals {
            paths.push(path);
            bodies.push(body);
        }
        let (registry, borrowed) = tree.control_transfers(&bodies)?;
        for (index, replacement) in inputs.changes {
            *bodies
                .get_mut(index)
                .ok_or_else(|| Failure::InvalidPlan("Unknown retained source".into()))? =
                replacement;
        }
        let references = Manifest::collect(&mut ast, &bodies, Some(folder))?;
        let scope = ast.script_scope(&bodies)?;
        let mut graph = Graph::default();
        for (name, kind, args, body, _, calls, waits, ..) in library.definitions {
            graph.add(&name, &kind, &args, &body, &calls, !waits.is_empty());
        }
        let dependencies = graph.definitions.clone();
        let shared: ums_galaxy::transfer::Names =
            scope.include.difference(&scope.private).cloned().collect();
        let mut regions = ast.project_regions(
            &bodies,
            &references.regions.ids,
            &references.regions.labels,
            &shared,
            &effects,
            graph,
        )?;
        let aliases = scope
            .aliases
            .into_iter()
            .map(|(name, (kind, dims))| (name, kind, dims))
            .collect();
        let mut dormant = tree.dormant_widgets(&bodies[0], &scope.include, &bodies[1..])?;
        let change = tree.project_dialogs(&bodies, &paths, &mut ast, &mut dormant)?;
        let mut files: Vec<_> = paths
            .iter()
            .zip(&bodies[1..])
            .enumerate()
            .map(|(i, (path, body))| {
                let updated = change
                    .as_ref()
                    .filter(|item| item.index == i + 1)
                    .map_or(body, |item| &item.body);
                (path, updated.clone())
            })
            .collect();
        files.sort_by_key(|(path, _)| *path);
        let published = files.into_iter().map(|(_, body)| body).collect();
        let mut imported = imports::Imports::resolve(
            &mut ast,
            &effects,
            adapter,
            folder,
            (roots, &project.mods),
            &bodies[0],
            paths.is_empty(),
        )?;
        let mut state = crate::gui::storage::collect(
            &ast,
            &entry.document,
            &bodies[0],
            published,
            imported.declarations,
            aliases,
            &bodies,
        )?;
        let (area_aliases, aliases) = imported.areas.compile(
            &mut ast,
            &bodies,
            &references.regions.ids,
            &state.plan.local,
        )?;
        let external_widgets = imported
            .widgets
            .into_iter()
            .filter(|(path, _)| {
                !state
                    .plan
                    .local
                    .contains(ums_galaxy::inventory::domains::root(path))
            })
            .collect::<ums_galaxy::transfer::Routes>();
        for (path, kind) in &external_widgets {
            match kind.as_str() {
                "Control" => {
                    state.hints.insert(path.clone(), "Control");
                }
                "Dialog" => {
                    state.hints.insert(path.clone(), "Dialog");
                }
                _ => {
                    return Err(Failure::InvalidPlan(format!(
                        "Invalid provider widget kind {kind}"
                    )))
                }
            }
        }
        let mut projected = imported
            .projected
            .into_iter()
            .filter(|path| {
                !state
                    .plan
                    .local
                    .contains(ums_galaxy::inventory::domains::root(path))
            })
            .map(|path| (path, "Control".to_string(), vec![]))
            .collect::<Vec<_>>();
        projected.append(&mut state.plan.storage.fields);
        state.plan.storage.fields = projected;
        // Keep the original registration sites. Script-only fields are
        // resolved below, after the editor's record declarations are known.
        let registration_sources = bodies
            .iter()
            .any(|body| body.contains("TriggerAddEventUnitRegion"))
            .then(|| bodies.clone());
        let mut controls = std::collections::HashMap::<_, std::collections::HashSet<_>>::new();
        for ((callback, local), _, _) in &borrowed {
            controls
                .entry(callback.clone())
                .or_default()
                .insert(local.clone());
        }
        let (anonymous, mut panels) = if let Some(item) = change {
            bodies[item.index] = item.body;
            let slots = item.slots;
            for (field, kind) in &item.panels.registered.fields {
                state.hints.insert(
                    field.clone(),
                    if kind == "Dialog" {
                        "Dialog"
                    } else {
                        "Control"
                    },
                );
            }
            for (field, parent, _, _) in &item.panels.families {
                state.hints.insert(
                    field.clone(),
                    if parent.is_empty() {
                        "Dialog"
                    } else {
                        "Control"
                    },
                );
            }
            // Restore a borrowed handle through the same codec as its
            // declaration, including after a wait in the callback.
            for field in &item.panels.registered.borrowed {
                state.hints.insert(field.clone(), "Control");
            }
            for (callback, locals) in &item.panels.registered.locals {
                controls
                    .entry(callback.clone())
                    .or_default()
                    .extend(locals.iter().cloned());
            }
            for (callback, local, _, _, _) in &item.panels.labels {
                controls
                    .entry(callback.clone())
                    .or_default()
                    .insert(local.clone());
            }

            for (name, parent, ..) in &slots.recipes {
                state
                    .hints
                    .entry(name.clone())
                    .or_insert(if parent.is_empty() {
                        "Dialog"
                    } else {
                        "Control"
                    });
            }
            for (callback, local) in &slots.transfers {
                controls
                    .entry(callback.clone())
                    .or_default()
                    .insert(local.clone());
            }
            (slots, item.panels)
        } else {
            Default::default()
        };
        let (retained, source) =
            crate::retention::paired(&ast, &entry.document, &bodies.remove(0))?;
        let document = retained.xml.as_deref().unwrap_or(&entry.document);
        let menu = crate::gui::document::menu::prepare(document, &source, &bodies, &effects)
            .map_err(Failure::InvalidPlan)?;
        let (document, source) = match &menu {
            Some(p) => (p.xml.as_str(), p.code.as_str()),
            None => (document, source.as_str()),
        };
        let once = crate::gui::document::oneshot::prepare(document, source, &bodies, &effects)
            .map_err(Failure::InvalidPlan)?;
        let (document, source) = match &once {
            Some(p) => (p.xml.as_str(), p.code.as_str()),
            None => (document, source),
        };
        let films =
            crate::gui::document::cinema::prepare(document, source, Some(&entry.id), &bodies, true)
                .map_err(Failure::InvalidPlan)?;
        let xml = films.edits.apply(document).map_err(Failure::InvalidPlan)?;
        let mut film = films.active;
        if !film && !library.cinema.is_empty() {
            let joined = format!("{source}\n{}", bodies.join("\n"));
            let syntax = tree.worker.syntax(tree.cache, tree.policy, &joined)?;
            film = ums_galaxy::effects::dependencies::reachable(
                &effects,
                &joined,
                syntax,
                &library.cinema,
            )
            .map_err(Failure::InvalidPlan)?;
        }
        let cinema = film.then(|| ums_galaxy::frames::cinema::module(films.campaign > 0));
        let code = films.code;
        let combined = format!("{code}\n{}", bodies.join("\n"));
        let (edits, pins) = crate::gui::records::document::bindings(
            &mut ast, folder, &xml, &code, &combined, &revision,
        )?;
        let xml = edits.apply(&xml).map_err(Failure::InvalidPlan)?;
        let mut sizes: Vec<_> = state
            .plan
            .storage
            .external_sizes
            .iter()
            .map(|(key, n)| (key.clone(), *n))
            .collect();
        sizes.sort();
        let mut fields = ast
            .declarations(&combined, sizes.clone(), false, true)?
            .ok_or_else(|| Failure::InvalidPlan("Missing editor declarations".into()))?;
        // A declaration exported by both the GUI and a script has one owner.
        fields.retain(|(path, kind, _)| {
            !state
                .plan
                .storage
                .roots
                .contains(ums_galaxy::inventory::domains::root(path))
                && !(kind == "trigger" && ums_galaxy::inventory::policy::runtime_trigger(path))
        });
        if let Some(sources) = registration_sources {
            let owners = state
                .plan
                .storage
                .fields
                .iter()
                .chain(&fields)
                .filter(|(_, kind, _)| matches!(kind.as_str(), "trigger" | "region" | "bool"))
                .cloned()
                .collect::<Vec<_>>();
            regions.bind(&mut ast, &sources, &owners)?;
        }
        let marker_origin = code.clone();
        let marker_plan = ast.marker_plan(&marker_origin)?;
        let (xml, mut timers) =
            crate::gui::document::clocks::bind(&mut ast, xml, code, &paths, &mut bodies)?;
        let (xml, bindings) = crate::gui::document::events::bind(
            &mut ast,
            xml,
            std::mem::take(&mut timers.output.code),
        )?;
        let code = bindings.code;
        let (timed, cleanup) = ast.visual_factories(&code, &imported.delays, &bodies)?;
        // Preserve the declaration for the inventory. Only a completed rewrite
        // transfers ownership of a cleanup parameter to its invocation frame.
        let mut transferred: ums_galaxy::transfer::Names =
            if let Some((index, updated, parameters)) = cleanup {
                bodies[index] = updated;
                parameters.into_iter().collect()
            } else {
                Default::default()
            };
        let (xml, code, visual) = if transferred.is_empty() {
            crate::gui::document::cleanup::prepare(&mut ast, &effects, xml, code, &bodies)?
        } else {
            (xml, code, None)
        };
        let mut includes: Vec<_> = paths.into_iter().zip(bodies).collect();
        let options = expanded::Options {
            markers: marker_plan
                .fields
                .iter()
                .map(|(name, _)| name.clone())
                .collect(),
            libraries: imported.candidates,
            timed,
            helpers: library.helpers,
            dependencies,
            startup_regions: regions.startup.clone(),
            waits: LIBRARY_WAITS
                .split_whitespace()
                .map(str::to_owned)
                .chain(library.waits)
                .collect(),
            records_checked: true,
            controls,
            registry: Some(&registry),
            claims: Some(inputs.labels.clone()),
            regions: references.regions.ids.clone(),
            doodads: references.doodads.iter().map(|&id| id as u32).collect(),
            closed: true,
            film,
            screens: true,
            ..Default::default()
        };
        let compiler = expanded::Compiler {
            effects: &effects,
            events,
            options,
        };
        let input = expanded::Project {
            xml,
            code,
            files: includes.clone(),
            local: String::new(),
        };
        let mut output = compiler.compile(&mut tree, &mut ast, input)?;
        if let Some(proof) = visual {
            let frames = &output.runtime.frames;
            if !frames.notes.iter().chain(&output.notes).any(|line| {
                line.starts_with("CustomWait\t")
                    && line.contains(&format!(" {} via ", proof.callback))
            }) || !frames.script.contains("uw47LastModel")
                || !frames.script.contains("uw47LastPlacement")
            {
                return Err(Failure::InvalidPlan(format!(
                    "Incomplete delayed actor transfer for {}",
                    proof.callback
                )));
            }
            output.notes.push(format!("TransientArgument\tactor\t{}\t{} paired model producers, private delayed cleanup {}",proof.parameter,proof.sites,proof.callback));
            transferred.insert(proof.parameter);
        }
        panels
            .registered
            .frame_windows
            .bind_with_workers(&output.runtime.frames.notes, &output.notes);
        output
            .notes
            .extend(crate::library::bindings::published_reports(
                imported.notes,
                &output.runtime,
            ));
        for (i, text) in &output.files {
            includes
                .get_mut(*i)
                .ok_or_else(|| Failure::InvalidPlan("Missing compiled include".into()))?
                .1 = text.clone();
        }
        let has_workers = !output.runtime.frames.script.is_empty();
        let sight = sight::Inputs {
            original: &combined,
            regions: &regions,
            references: &references,
            external: imported.vision,
            providers: &imported.cursor_sources,
            fields: &fields,
            stored: &state.plan.storage.fields,
        };
        let fixed = sight.fixed(&mut ast)?;
        let mut presentation = presentation::Plan::prepare(
            &mut ast,
            &mut output,
            film,
            !fixed.is_empty(),
            &references,
        )?;
        let worker_images = ast.worker_image_fallbacks(
            &mut output.runtime.frames.script,
            &output.code,
            &includes,
            &panels.registered.factories.code,
        )?;
        let media = media::Sources {
            original: &combined,
            fields: &state.plan.storage.fields,
            sizes,
            repaint: &presentation.repaint,
            transferred,
        }
        .observe(&mut ast, &mut output, &mut includes)?;
        let vision = sight.apply(&mut ast, fixed, &mut output, &mut includes)?;
        presentation.placements(&mut ast, &mut output, &references, folder)?;
        let camera_sites = sight::camera(&mut ast, &mut output, &mut includes)?;
        presentation.camera(camera_sites);
        let sources = includes
            .iter()
            .map(|(_, body)| body.clone())
            .collect::<Vec<_>>();
        let ids = references
            .regions
            .ids
            .iter()
            .copied()
            .map(i64::from)
            .collect::<Vec<_>>();
        let (code, runtime, key_inputs, unit_inputs) = ast.selectors_with_points(
            &combined,
            output.code,
            output.runtime.frames.script,
            &sources,
            &ids,
            Some(&references.points),
        )?;
        let (code, runtime, named_inputs) = ast.named_selectors(
            &combined,
            code,
            runtime,
            &sources,
            &ids,
            &references.regions.labels,
        )?;
        drop(sources);
        output.code = code;
        output.runtime.frames.script = runtime;
        let mut observers = observers::Sources {
            clocks: timers.keys.keys().cloned().collect(),
            original: &combined,
            regions: &regions,
            included: scope.include.clone(),
            private: scope.private,
            reserved: imported
                .references
                .into_iter()
                .chain(output.routes.keys().cloned())
                .collect(),
        }
        .instrument(&mut ast, &mut output, &mut includes)?;
        observers.named_inputs = named_inputs;
        observers.key_inputs = key_inputs;
        observers.unit_inputs = unit_inputs;
        let phase = ums_galaxy::transfer::lifecycle::handlers(
            &timers.output.runtime,
            !bindings.runtime.is_empty(),
            has_workers,
            camera_sites > 0,
            &output.runtime.frames.notes.join("\n"),
        )
        .map_err(Failure::InvalidPlan)?;
        presentation.finish(&mut ast, &mut output, &references)?;
        let screens = if output.runtime.frames.screen.is_none() {
            ums_galaxy::events::screens::plan(
                &combined,
                &mut output.code,
                &mut output.runtime.frames.script,
                &includes,
            )
        } else {
            None
        };
        let mut interval = ums_galaxy::events::countdown::plan(
            &combined,
            &output.code,
            &output.runtime.frames.script,
            &includes,
        );
        let mut inventory = inventory::Inputs {
            interval: &mut interval,
            labels: &inputs.labels,
            layouts: imported.layouts,
            folder,
            dormant,
            original: &combined,
            fields: &fields,
            state: &state,
            excluded: shared.clone(),
            included: &scope.include,
            actions: &scope.actions,
            refs: &references,
            placed: &presentation.placed,
            clocks: timers.keys.keys().cloned().collect(),
            screens: output
                .runtime
                .frames
                .screen
                .iter()
                .chain(screens.iter().flat_map(|s| s.owners.iter()))
                .cloned()
                .collect(),
        }
        .collect(&mut ast)?;
        if let Some(family) = &mut interval {
            output.code = std::mem::take(&mut family.code);
            output.runtime.frames.script = std::mem::take(&mut family.frames);
            family.source.clear();
        }
        crate::library::startup::attach(
            &mut output.code,
            &mut output.runtime,
            &mut imported.startup.handlers,
            &imported.bound,
        )?;
        imported.startup.register(&mut inventory.startup)?;
        observers.register(&regions, &mut inventory.startup)?;
        inventory.bind_timers(
            &scope.include,
            &imported.startup,
            &imported.clocks,
            &output.runtime.owners,
        )?;
        let declarations = inventory.declarations(&pins);
        let groups = classify_transfers(&inventory.domains.fields, &declarations)
            .map_err(Failure::InvalidPlan)?;
        let countdowns = countdowns::Clocks::from_inventory(&inventory)?
            .vacant_arrays(
                &groups.clocks,
                &combined,
                [output.code.as_str(), output.runtime.frames.script.as_str()]
                    .into_iter()
                    .chain(includes.iter().map(|(_, text)| text.as_str())),
            )
            .compile(
                groups.clocks,
                &declarations,
                [output.code.as_str(), output.runtime.frames.script.as_str()]
                    .into_iter()
                    .chain(includes.iter().map(|(_, text)| text.as_str())),
            )
            .map_err(Failure::InvalidPlan)?;
        let witnesses = areas::witnesses(
            &mut ast,
            &regions,
            &groups.areas,
            vision.capture.contains(&"UMSR47_SaveVision();"),
            &combined,
            &mut output,
            &mut includes,
        )?;
        let (vacant, invalid_calls, missing_lookups) = areas::vacant(
            &groups.areas,
            &combined,
            [output.code.as_str(), output.runtime.frames.script.as_str()]
                .into_iter()
                .chain(includes.iter().map(|(_, text)| text.as_str())),
            &references.regions.ids,
        );
        let cuts = areas::cuts::bind(
            &groups.areas,
            &references.regions.ids,
            &combined,
            &mut output.code,
            &mut output.runtime.frames.script,
            &includes,
        );
        let (mut region_fields, region_plan) = areas::Fields {
            cuts,
            invalid_calls,
            missing_lookups,
            witnesses,
            aliases,
            origins: &regions,
            placed: &references.regions.ids,
            unions: observers.unions.iter().cloned().collect(),
            includes: &scope.include,
            declarations: &declarations,
            lifetime: ums_galaxy::inventory::lifetime::Handles {
                empty: inventory.empty.clone(),
                reset: scope
                    .reset
                    .clone()
                    .into_iter()
                    .chain(inventory.reset.clone())
                    .chain(vacant)
                    .collect(),
                ..Default::default()
            },
        }
        .compile(groups.areas)
        .map_err(Failure::InvalidPlan)?;
        if vision.capture.contains(&"UMSR47_SaveVision();") {
            let report = region_fields["report"]
                .as_array_mut()
                .ok_or_else(|| Failure::InvalidPlan("Missing region inventory".into()))?;
            let linked =
                ums_galaxy::vision::rectangles::candidates(report.iter().filter_map(Value::as_str));
            ums_galaxy::vision::rectangles::attach(&mut output.runtime.frames.script, &linked)
                .map_err(Failure::InvalidPlan)?;
            let rows = linked
                .into_iter()
                .map(|path| json!(format!("VisionField54\t{path}")))
                .collect::<Vec<_>>();
            report.extend(rows);
        }
        let film_fields = film.then(|| {
            media::vacant(
                &groups.media,
                &combined,
                [output.code.as_str(), output.runtime.frames.script.as_str()]
                    .into_iter()
                    .chain(includes.iter().map(|(_, text)| text.as_str())),
            )
        });
        let empty_goals = media::objectives(
            &groups.media,
            &combined,
            [output.code.as_str(), output.runtime.frames.script.as_str()]
                .into_iter()
                .chain(includes.iter().map(|(_, text)| text.as_str())),
        );
        let media = media.compile(
            groups.media,
            &inventory,
            &declarations,
            &scope.include,
            scope.reset.into_iter().collect(),
            film_fields,
            empty_goals,
        )?;
        let controls: Vec<_> = groups
            .values
            .iter()
            .filter(|f| f.kind == "Control")
            .map(|f| ums_galaxy::inventory::policy::Field {
                path: f.path.clone(),
                kind: f.kind.clone(),
                axes: f.axes.clone(),
            })
            .collect();
        let (values, selections, sparse) = values::compile(
            &inventory,
            &imported.ages,
            groups.values,
            &scope.include,
            &combined,
            &mut ast,
        )?;
        let empty_ui =
            empty_ui::compile(&inventory, &declarations, &scope.include, external_widgets)?;
        let compiled = triggers::Sources {
            closed: crate::library::startup::confirmed(
                &output.runtime,
                &imported.bound,
                &inventory.domains,
                &values,
            ),
            inventory: &inventory,
            journal: &observers,
            imported: &imported.startup,
            owners: &output.runtime.owners,
            workers: &output.routes,
            clocks: &timers.keys,
            regions: &references.regions.ids,
            includes: &scope.include,
        }
        .compile(declarations)?;
        if let Some(p) = &menu {
            output.notes.push(format!(
                "RetainedMenu\t{}\t{}\t{}",
                p.menu.window,
                p.menu.handler,
                p.menu.buttons.len()
            ));
        }
        if let Some(p) = once {
            for name in p.owners {
                if compiled.events.fixed.get(&name) != Some(&format!("{name}_Func")) {
                    return Err(Failure::InvalidPlan(format!(
                        "Unverified one-shot subscription {name}"
                    )));
                }
                output.notes.push(format!(
                    "OneShotTrigger\t{name}\tPrivate terminal self-destruction stored as disabled"
                ));
            }
        }
        dialog_bindings::bind_borrowers(
            &mut inventory.dialogs["widgets"],
            &borrowed,
            &controls,
            &output.runtime.frames.notes,
            &mut output.notes,
        )?;
        // Retain the selected header/body pair, not a second resolution of
        // the dependency which could pick another version of the library.
        let provider_scripts = imported
            .cursor_sources
            .iter()
            .filter(|(_, script)| {
                script.contains("BankLastCreated") || script.contains("DialogCreate")
            })
            .map(|(_, script)| script.clone())
            .collect();
        let providers = live_providers::Providers::connect(
            &mut tree,
            &combined,
            &mut inventory.dialogs,
            imported.cursor_sources,
            &scope.include,
        )?;
        let anchors = inventory
            .layouts
            .rules
            .iter()
            .filter(|(p, r)| !p.contains('[') && r.len() == 1)
            .map(|(p, _)| p.clone())
            .collect();
        let startup = native::startup::compile(
            &inventory.dialogs,
            &compiled.artifact,
            &controls,
            &scope.include,
            &output.runtime.frames.workers,
        )?;
        let (dialogs, widgets) = dialog_families::compile(
            &mut ast,
            &mut tree,
            providers,
            live_ui::Executable {
                code: &mut output.code,
                workers: &mut output.runtime.frames.script,
                waits: &output.runtime.frames.sites,
                anchors,
            },
            dialog_families::Inputs {
                clocks: &timers.keys,
                selections: &selections,
                panels: inventory
                    .layouts
                    .rules
                    .iter()
                    .filter_map(|(p, r)| match r.as_slice() {
                        [(axes, kind, id)]
                            if axes.is_empty() && kind == "c_triggerControlTypePanel" =>
                        {
                            Some((p.clone(), id.clone()))
                        }
                        _ => None,
                    })
                    .collect(),
                worker_images: &worker_images,
                indexed: &anonymous,
                private: &panels.registered,
                projection: &inventory.dialogs,
                labels: &inputs.labels,
                source: &combined,
                receipts: &output.receipts,
                dialogs: groups.dialogs,
                controls: &controls,
                imports: &scope.include,
                shared: &shared,
                stock: &inventory.stock,
                triggers: &compiled.artifact,
            },
        )?;
        inventory.dialogs = dialogs;
        imported
            .xml
            .bind_transitions(&mut output.code, &mut output.runtime.frames.script)?;
        let (layouts, xml_owners) = std::mem::take(&mut inventory.layouts)
            .compile(
                controls,
                &compiled.artifact,
                shared,
                &scope.imports,
                &scope.include,
                folder,
                imported.xml,
            )
            .map_err(Failure::InvalidPlan)?;
        let mut replay = observers.replay(
            &regions,
            compiled.tables,
            &references.regions.ids,
            state.plan.storage.fields.iter().chain(&fields),
        )?;
        observers::publish(&mut ast, &mut replay)?;
        let profile_aliases = crate::gui::storage::profile_aliases(
            &fields,
            &output.code,
            &output.runtime.frames.script,
            &includes,
        )?;
        crate::library::startup::guard_dispatch(
            &mut output.runtime,
            &compiled.events,
            &imported.startup.aliases,
        )?;
        let wait_sites = ums_galaxy::frames::parking::verify(&output.runtime.frames.script)
            .map_err(Failure::InvalidPlan)?;
        Ok(Module {
            linking: native::Linking {
                interval,
                screens,
                menu: menu.map(|p| p.menu),
                provider_windows: imported.provider_windows,
                provider_scripts,
                imports: scope.include.clone(),
                private_phases: imported.private_phases,
                startup,
                xml_owners,
                region_plan,
                marker_origin,
                marker_plan,
                widgets,
                markers: Default::default(),
                originals,
                external: inputs.external,
                dispatched: compiled.dispatched,
                events: compiled.events,
                sparse,
                campaign: films.campaign > 0,
            },
            countdowns,
            media,
            values,
            empty_ui,
            layouts,
            triggers: compiled.artifact,
            area_aliases,
            region_fields,
            inventory,
            presentation,
            phase,
            camera_sites,
            replay,
            vision,
            observers,
            regions,
            references,
            panels,
            anonymous,
            profile_aliases,
            clock_ages: imported.ages,
            library_state: imported.diagnostics,
            revision,
            pins,
            fields,
            state,
            wait_sites,
            entry,
            clocks: imported.clocks,
            cinema,
            timers,
            event_runtime: bindings.runtime,
            event_report: bindings.diagnostics,
            includes,
            output,
        })
    }
}

/// Keep disk writes confined to a fresh staging copy even for raw component
/// projects. The script-only adapter may create a new include and GUI root.
pub fn compile(project: &Project, adapter: &Path, data: &Path, base: &Path) -> io::Result<Module> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("input.SC2Map");
    archive::stage(&project.source, &folder, adapter)?;
    compile_staged(project, &folder, adapter, data, base)
}

/// The wizard has already extracted a private copy for its source report.
pub(crate) fn compile_staged(
    project: &Project,
    folder: &Path,
    adapter: &Path,
    data: &Path,
    base: &Path,
) -> io::Result<Module> {
    let tools = frontend(data)?;
    let events = Catalog::from_json(&fs::read_to_string(data.join("catalog/signatures.json"))?)
        .map_err(invalid)?;
    let inputs = dependencies::load(
        base,
        std::env::var_os("UMS_GALAXY_SOURCES").as_deref(),
        project.source_roots.clone(),
    )?;
    let mut compiler = Compiler::new(&tools)?;
    let library = compiler.library(&inputs)?;
    compiler
        .handlers(project, folder, library, &events, adapter, &inputs.0)
        .map_err(failed)
}

#[cfg(test)]
mod tests;
