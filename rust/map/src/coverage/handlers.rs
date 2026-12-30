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

pub struct Module {
    pub references: Manifest,
    pub vision: sight::Lifecycle,
    pub presentation: presentation::Plan,
    pub inventory: inventory::Inventory,
    pub triggers: Value,
    pub empty_ui: Value,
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
        json!({
        "references":{
            "banks":refs.banks, "doodads":refs.doodads, "points":refs.points, "units":refs.units,
            "regions":refs.regions.ids, "labels":refs.regions.labels, "moving":refs.moving
        },
        "presentation": self.presentation.artifact(),
        "fieldInventory":self.inventory.artifact(),
        "typedValues":self.values,"emptyUI":self.empty_ui,"triggerPlan":self.triggers,"areaAliases":self.area_aliases,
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
            "screenCallback":out.runtime.frames.screen})
    }
}

mod areas;
pub mod empty_ui;
mod imports;
mod inventory;
mod observers;
mod presentation;
mod sight;
mod timers;
mod triggers;
mod values;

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
        let mut bodies = vec![inputs.published];
        let mut paths = Vec::new();
        for (path, body) in inputs.locals {
            paths.push(path);
            bodies.push(body);
        }
        let registry = tree.frame_controls(&bodies)?;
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
        let shared = scope.include.difference(&scope.private).cloned().collect();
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
        let imported = imports::Imports::resolve(
            &mut ast,
            &effects,
            adapter,
            folder,
            roots,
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
        let area_aliases = imported.areas.compile(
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
        regions.bind(&mut ast, &bodies, &state.plan.storage.fields)?;
        let mut controls = std::collections::HashMap::<_, std::collections::HashSet<_>>::new();
        let (anonymous, panels) = if let Some(item) = change {
            bodies[item.index] = item.body;
            let slots = item.slots;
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
            for (callback, local, _, _, _) in &item.panels.labels {
                controls
                    .entry(callback.clone())
                    .or_default()
                    .insert(local.clone());
            }

            for (name, _) in &slots.anonymous {
                state.hints.insert(name.clone(), "Control");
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
        let films = crate::gui::document::cinema::prepare(
            document,
            &source,
            Some(&entry.id),
            &bodies,
            true,
        )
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
            .declarations(&combined, sizes, false, true)?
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
        let (xml, mut timers) =
            crate::gui::document::clocks::bind(&mut ast, xml, code, &paths, &mut bodies)?;
        let (xml, bindings) = crate::gui::document::events::bind(
            &mut ast,
            xml,
            std::mem::take(&mut timers.output.code),
        )?;
        let code = bindings.code;
        let (timed, cleanup) = ast.visual_factories(&code, &imported.delays, &bodies)?;
        if let Some((index, updated, _)) = cleanup {
            bodies[index] = updated;
        }
        let mut includes: Vec<_> = paths.into_iter().zip(bodies).collect();
        let options = expanded::Options {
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
            claims: Some(inputs.labels),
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
        output.notes.extend(imported.notes);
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
        let vision = sight.apply(&mut ast, fixed, &mut output, &mut includes)?;
        let camera_sites = sight::camera(&mut ast, &mut output, &mut includes)?;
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
        let (code, runtime, key_inputs, unit_inputs) = ast.selectors(
            &combined,
            output.code,
            output.runtime.frames.script,
            &sources,
            &ids,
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
        let mut inventory = inventory::Inputs {
            layouts: imported.layouts,
            folder,
            dormant,
            original: &combined,
            fields: &fields,
            state: &state,
            excluded: shared,
            included: &scope.include,
            actions: &scope.actions,
            refs: &references,
            placed: &presentation.placed,
            clocks: timers.keys.keys().cloned().collect(),
            screens: output.runtime.frames.screen.iter().cloned().collect(),
        }
        .collect(&mut ast)?;
        imported.startup.register(&mut inventory.startup)?;
        observers.register(&regions, &mut inventory.startup)?;
        inventory.bind_timers(
            &scope.include,
            &imported.startup,
            &imported.clocks,
            &output.runtime.owners,
        )?;
        let declarations = inventory.declarations(&pins);
        let values = values::compile(
            &inventory,
            &imported.ages,
            &declarations,
            &scope.include,
            &combined,
            &mut ast,
        )?;
        let empty_ui =
            empty_ui::compile(&inventory, &declarations, &scope.include, external_widgets)?;
        let compiled = triggers::Sources {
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
        let wait_sites = ums_galaxy::frames::parking::verify(&output.runtime.frames.script)
            .map_err(Failure::InvalidPlan)?;
        Ok(Module {
            values,
            empty_ui,
            triggers: compiled.artifact,
            area_aliases,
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
        project.mods.clone(),
    )?;
    let mut compiler = Compiler::new(&tools)?;
    let library = compiler.library(&inputs)?;
    compiler
        .handlers(project, folder, library, &events, adapter, &inputs.0)
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_recovery::query::Policy;
    #[test]
    fn timer_parameters_are_captured_once_without_replacing_shared_inputs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let periodic = r#"/* 🕰 */ trigger gt_Wave;
bool gt_Wave_Func(bool testConds,bool runActions){return true;}
void gt_Wave_Init(){ gt_Wave=TriggerCreate("gt_Wave_Func"); TriggerAddEventTimePeriodic(gt_Wave, 5.0, c_timeGame); }
void umsSourceInit(){gt_Wave_Init();}"#;
        let clock = ast
            .project_clocks(periodic, Default::default(), Some("umsSourceInit".into()))
            .unwrap();
        assert!(
            clock.keys.contains_key("gt_Wave"),
            "{}",
            clock.output.diagnostics
        );
        assert!(!clock.output.code.contains("TriggerAddEventTimePeriodic("));
        assert!(!clock.output.runtime.is_empty());
        let xml = r#"<TriggerData><Root><Item Type="Trigger" Id="T"/></Root>
            <Element Type="Trigger" Id="T"><Identifier>Wave</Identifier><Event Type="FunctionCall" Id="C"/></Element>
            <Element Type="FunctionCall" Id="C"><FunctionDef Library="Ntve" Id="6D565EB4"/><Parameter Id="P"/><Parameter Id="Q"/></Element>
            <Element Type="Param" Id="P"><Value>old</Value></Element></TriggerData>"#;
        let bind = crate::gui::document::clocks::bind;
        let (trimmed, literal) = bind(&mut ast, xml.into(), periodic.into(), &[], &mut []).unwrap();
        assert!(!trimmed.contains("<Event "));
        assert_eq!(literal.keys, clock.keys);
        let dynamic = periodic.replace("5.0", "NextPeriod()");
        let (changed, computed) =
            bind(&mut ast, xml.into(), dynamic.clone(), &[], &mut []).unwrap();
        assert!(changed.contains(r#"Id="00000049""#), "{changed}");
        assert!(changed.contains("<Value>old</Value>"));
        assert_eq!(changed.matches("NextPeriod()").count(), 1);
        assert_eq!(computed.output.code.matches("NextPeriod()").count(), 1);
        assert!(!computed.output.runtime.contains("NextPeriod()"));
        let shared = xml.replace(
            "</TriggerData>",
            r#"<Library><Event Id="C"/></Library></TriggerData>"#,
        );
        let (same, skip) = bind(&mut ast, shared.clone(), dynamic.clone(), &[], &mut []).unwrap();
        assert_eq!(same, shared);
        assert_eq!(skip.output.code, dynamic);
        assert!(skip.keys.is_empty());
    }

    #[test]
    fn dormant_actions_require_an_unreferenced_callback_in_both_sources() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.syntax,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let source = "int gv_slot = c_invalidDialogControlId; void gf_show(int p){gv_slot=p;}";
        let live = "void InitMap(){gf_show(7);}";
        let names = Default::default();
        let unused = ast.dormant_widgets(source, &names, &[]).unwrap();
        assert!(unused.unused.contains("gf_show"));
        for (export, libraries) in [
            (format!("{source} {live}"), vec![]),
            (source.into(), vec![live.to_owned()]),
            (source.into(), vec!["void DialogDestroy(int id){}".into()]),
            (format!("{source} void broken("), vec![]),
        ] {
            let proof = ast.dormant_widgets(&export, &names, &libraries).unwrap();
            assert!(proof.unused.is_empty());
        }
    }

    #[test]
    fn linked_screen_action_can_invalidate_the_original_startup_proof() {
        use ums_recovery::analysis::triggers::Startup;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let source = r#"int gv_button=c_invalidDialogControlId; trigger button;
            bool handler(bool testConds,bool runActions){return true;}
            void gf_Show(int p){libNtve_gf_DisplayScreenButton(1,null,25,25,0,0,0,button);}
            void InitMap(){button=TriggerCreate("handler");}"#;
        for (extra, expected) in [("", true), ("void Enable(){gf_Show(1);}", false)] {
            let linked = format!("{source} {extra}");
            let tree = ast.project_tree(&linked).unwrap();
            let proof = Startup {
                unused: vec!["gf_Show".into()],
                linked_unused: serde_json::from_value(tree["widgets"]["unusedActions"].clone())
                    .unwrap(),
                ..Default::default()
            };
            let rows = ast.startup(linked, proof).unwrap();
            assert_eq!(rows["triggers"].get("button").is_some(), expected, "{rows}");
        }
    }

    #[test]
    fn editor_event_pairing_and_shadowing() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let call = "TriggerAddEventTimer(gt_Expired, gv_wave);";
        let action = format!(
            r#"<Element Type="FunctionCall" Id="A"><ScriptCode Flag="keep">{call}</ScriptCode></Element>"#
        );
        let library = format!("<Library>{action}</Library>");
        let source=format!("timer gv_wave; trigger gt_Expired; bool gt_Expired_Func(bool testConds,bool runActions){{return true;}} void Init(){{{call}}}");
        let xml = format!("<TriggerData>{library}{action}</TriggerData>");
        let (updated, events) =
            crate::gui::document::events::bind(&mut ast, xml.clone(), source.clone()).unwrap();
        assert!(updated.contains(&library));
        assert!(
            updated.contains(r#"<ScriptCode Flag="keep">UMSE_1Bind"#),
            "{updated}"
        );
        assert!(events.code.contains("UMSE_1Bind"));
        assert!(events.runtime.contains("UMSE_IO"));
        let duplicate = source.replace(call, &call.repeat(2));
        let (unchanged, events) =
            crate::gui::document::events::bind(&mut ast, xml.clone(), duplicate.clone()).unwrap();
        assert_eq!(xml, unchanged);
        assert_eq!(duplicate, events.code);
        assert!(events.runtime.is_empty());
        assert!(events.diagnostics.contains("ambiguous"));
    }

    #[test]
    fn compile_component_map_without_publishing_or_editing_author_sources() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("Campaign.SC2Map");
        fs::create_dir(&folder).unwrap();
        let xml = r#"<TriggerData><Root><Item Type="Trigger" Id="A"/><Item Type="Trigger" Id="B2"/><Item Type="Variable" Id="V"/></Root>
            <Element Type="Variable" Id="V"><VariableType><Type Value="int"/><ArraySize Value="1"/></VariableType></Element>
            <Element Type="CustomScript" Id="B"><ScriptCode>int[3] progress; int stale;</ScriptCode></Element>
            <Element Type="Trigger" Id="B2"><Identifier>Immediate</Identifier><Action Type="FunctionCall" Id="NOW"/></Element>
            <Element Type="FunctionCall" Id="NOW"><FunctionDef Library="Ntve" Id="00000123"/><ScriptCode>Respond();</ScriptCode></Element>
            <Element Type="Trigger" Id="A"><Identifier>Pay</Identifier>
            <Action Type="FunctionCall" Id="W"/></Element>
            <Element Type="FunctionCall" Id="W"><FunctionDef Library="Ntve" Id="00000242"/></Element></TriggerData>"#;
        let script = r#"include "TriggerLibs/NativeLib"
int[3] progress;
int[2] gv_abcdefghijklmnop;
timer gv_waveTimer;
trigger gt_Pay;
trigger gt_Immediate;
bool gt_Pay_Func(bool testConds, bool runActions) {
    doodad lv_prop;
    if (!runActions) {return true;}
    VisRevealerCreate(1,RegionEntireMap());
    lv_prop = DoodadFromId(5);
    Wait(1.0, c_timeGame);
    if (lv_prop == null) { return false; }
    Reward();
    return true;
}
bool gt_Immediate_Func(bool testConds, bool runActions) {
    // Actions
    if (!runActions) {return true;}
    Respond();
    return true;
}
void InitMap() {
    gt_Immediate=TriggerCreate("gt_Immediate_Func");
    BankLoad("LocalSave",1);
    UserDataSetInt("Shop","Item","Price",0,7);
    DoodadFromId(6);
    gt_Pay = TriggerCreate("gt_Pay_Func");
    TriggerAddEventUnitSelected(gt_Pay,UnitRefFromUnit(UnitFromId(2)),c_playerAny,true);
    TriggerAddEventUnitSelected(gt_Pay,UnitRefFromUnit(UnitFromId(99)),c_playerAny,true);
}
"#;
        for (path, text) in [
            ("MapInfo", ""),
            (
                "Regions",
                r#"<Regions><region id="9"><name value="Base"/></region></Regions>"#,
            ),
            (
                "Objects",
                r#"<Objects><ObjectDoodad Id="5"/><ObjectPoint Id="4"/><ObjectPoint Id="4"/><ObjectUnit Id="2"/></Objects>"#,
            ),
            ("ComponentList.SC2Components", "<Components/>"),
            ("DocumentInfo", "<DocInfo/>"),
            ("Triggers", xml),
            ("MapScript.galaxy", script),
        ] {
            fs::write(folder.join(path), text).unwrap();
        }
        let labels = folder.join("frFR.SC2Data/LocalizedData");
        fs::create_dir_all(&labels).unwrap();
        fs::write(
            labels.join("TriggerStrings.txt"),
            "\u{feff}Variable/Name/V=abcd efgh ijkl mnop",
        )
        .unwrap();
        let original_revision = crate::sources::revision(&folder).unwrap();
        let project = Project::plan(
            &folder,
            crate::project::Options {
                players: Some(vec![1]),
                ..Default::default()
            },
        )
        .unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let snapshot = || {
            crate::components::index(&folder)
                .unwrap()
                .into_iter()
                .map(|(key, path)| (key, crate::components::digest(&path).unwrap()))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let before = snapshot();
        let module = compile(&project, Path::new("unused"), &root, temp.path()).unwrap();
        assert_eq!(
            module.wait_sites, 1,
            "{:?} {:?} {:?}",
            module.references.doodads, module.output.notes, module.output.runtime.frames.notes
        );
        assert_eq!(module.revision, original_revision);
        assert!(module
            .fields
            .iter()
            .all(|(path, _, _)| path != "gt_UMSStart" && path != "progress[i0]"));
        assert_eq!(module.pins["gv_abcdefghijklmnop[i0]"], "V");
        assert!(module
            .fields
            .iter()
            .any(|(path, kind, _)| path == "gv_abcdefghijklmnop[i0]" && kind == "int"));
        let artifact = module.artifact();
        let user = &artifact["fieldInventory"]["userData"];
        assert_eq!(
            user["fields"],
            serde_json::json!([[r#""Shop""#, r#""Price""#, "Int", "Int"]])
        );
        for key in ["save", "check", "restore"] {
            assert_eq!(user[key].as_array().unwrap().len(), 1);
        }
        let refs = &artifact["references"];
        assert_eq!(refs["banks"], serde_json::json!(["LocalSave"]));
        assert_eq!(refs["doodads"], serde_json::json!([5]));
        assert_eq!(refs["points"], serde_json::json!([]));
        assert_eq!(refs["units"], serde_json::json!([2]));
        assert_eq!(refs["regions"], serde_json::json!([9]));
        assert_eq!(
            artifact["fieldInventory"]["timerFields"],
            serde_json::json!(["gv_waveTimer"])
        );
        assert!(artifact["fieldInventory"]["startup"]["triggers"].is_object());
        let placed = artifact["presentation"]["placedListeners"]
            .as_array()
            .unwrap();
        assert_eq!(placed.len(), 1, "{placed:?}");
        assert_eq!(placed[0][2], "2");
        assert_eq!(artifact["presentation"]["pauseGuards"], 1);
        assert!(module.output.xml.contains("UMSX_Held()"));
        assert!(module.output.code.contains("UMSX_Held()"));
        let fields = artifact["scriptStorage"]["fields"].as_array().unwrap();
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0][0], "progress[i0]");
        assert_eq!(module.output.runtime.frames.workers.len(), 1);
        let runtime = &module.output.runtime.frames.script;
        assert!(runtime.contains("if (value==DoodadFromId(5)) { return 1; }"));
        assert!(!runtime.contains("DoodadFromId(6)"));
        assert!(runtime.contains("void UMSR47_LoadVision()"));
        let calls = runtime
            .lines()
            .chain(module.output.code.lines())
            .chain(module.includes.iter().flat_map(|(_, body)| body.lines()))
            .filter(|line| line.contains("VisRevealerCreate(1,"))
            .collect::<Vec<_>>();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(
            calls[0].contains("UMSR47_VisRevealerCreate(1,UMSR47_RegionEntireMap())"),
            "{calls:?}"
        );
        assert!(module.vision.capture.contains(&"UMSR47_SaveVision();"));
        assert!(module.vision.restore.contains(&"UMSR47_LoadVision();"));
        assert_eq!(
            module
                .output
                .runtime
                .frames
                .script
                .matches("Reward();")
                .count(),
            1
        );
        assert_eq!(before, snapshot());
        assert!(!project.target.exists());
    }
}
