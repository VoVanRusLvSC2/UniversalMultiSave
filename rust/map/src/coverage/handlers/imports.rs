//! Resolve external timer/model helpers and worker targets against the
//! same source provider. A higher-priority header shadows a lower body.
use crate::library::{bindings, lower::Candidates, reader::Reader};
use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};
use ums_galaxy::effects::Effects;
use ums_recovery::{analysis::Analysis, Failure};

#[derive(Default)]
pub(super) struct Imports {
    pub provider_windows: Vec<super::native::provider_windows::Recipe>,
    pub cursor_sources: ums_recovery::analysis::cursors::Sources,
    pub areas: super::areas::Candidates,
    pub startup: super::timers::Imported,
    pub vision: std::collections::HashMap<String, i32>,
    pub references: Vec<String>,
    pub declarations: ums_galaxy::inventory::project::Declarations,
    pub projected: Vec<String>,
    pub xml: super::layouts::External,
    pub layouts: ums_galaxy::transfer::Names,
    pub widgets: crate::library::widgets::ByName,
    pub ages: crate::library::widgets::ByName,
    pub private_phases: BTreeSet<String>,
    pub diagnostics: Vec<String>,
    pub delays: BTreeSet<String>,
    pub candidates: Candidates,
    pub bound: crate::library::startup::Manifest,
    pub notes: Vec<String>,
    pub clocks: std::collections::BTreeMap<String, Vec<String>>,
}

impl Imports {
    pub(super) fn resolve(
        ast: &mut Analysis<'_>,
        effects: &Effects,
        adapter: &Path,
        folder: &Path,
        sources: (&[PathBuf], &[PathBuf]),
        code: &str,
        project: bool,
    ) -> Result<Self, Failure> {
        let mut result = Self::default();
        let (libraries, names) =
            ums_galaxy::libraries::external(code).map_err(Failure::InvalidPlan)?;
        if libraries.is_empty() {
            return Ok(result);
        }
        let (roots, selected_mods) = sources;
        let mut roots = roots.to_vec();
        if let Some(base) = std::env::var_os("ProgramFiles(x86)") {
            roots.push(PathBuf::from(base).join("StarCraft II"));
        }
        let io = |e: io::Error| Failure::InvalidPlan(e.to_string());
        let info = crate::xml::read(&folder.join("DocumentInfo")).map_err(io)?;
        let mut mods = crate::library::dependencies(&info, &roots).map_err(io)?;
        // The build links selected mods into DocumentInfo only after compilation.
        // Query the same explicit providers here, including packed SC2Mod files.
        for provider in selected_mods {
            if !mods.contains(provider) {
                mods.push(provider.clone());
            }
        }
        let reader = Reader { adapter };
        let mut callbacks = std::collections::BTreeMap::new();
        let profiles = !crate::references::resolve(Some(folder), vec![])
            .0
            .is_empty();
        let mut known = std::collections::HashSet::new();
        let mut ages = crate::library::projection::Ages::default();
        let mut providers = vec![];
        for lib in libraries {
            let mut found = false;
            for provider in mods.iter().rev() {
                let body = reader
                    .member(provider, &format!("Base.SC2Data/{lib}.galaxy"))
                    .map_err(io)?;
                let header = reader
                    .member(provider, &format!("Base.SC2Data/{lib}_h.galaxy"))
                    .map_err(io)?;
                if body.is_empty() && header.is_empty() {
                    continue;
                }
                let script = format!("{header}\n{body}");
                let entries = ums_galaxy::declarations::declarations(&script)
                    .map_err(Failure::InvalidPlan)?;
                let (types, members) = reader.types(provider, &lib[3..]).map_err(io)?;
                let mut facts = crate::library::fields::Evidence {
                    library: lib.clone(),
                    provider: provider
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    rows: crate::library::fields::rows(&entries),
                    names: names.clone(),
                    known,
                    types,
                    members,
                    profiles,
                    project,
                    ..Default::default()
                };
                let source = crate::library::provider::Provider {
                    folder,
                    script: &script,
                    body: &body,
                    code,
                    references: true,
                    vision: true,
                    private: true,
                    timed: true,
                };
                let mut recipes = crate::library::projection::project(
                    ast, &source, &header, &mut facts, project, true,
                )?;
                if project {
                    ages.observe(ast, &facts, script.clone(), code)?;
                }
                let resolved = source.resolve(ast, facts)?;
                let plan = resolved.plan;
                result
                    .declarations
                    .append_selected(&script, entries, &plan.declarations)
                    .map_err(Failure::InvalidPlan)?;
                if project {
                    result.startup.clocks.extend(plan.clocks);
                }
                result.delays.extend(resolved.helpers);
                result.private_phases.extend(plan.private);
                result.diagnostics.extend(plan.reports);
                // Mixed records project only their UI members. Their XML
                // recipes are just as necessary as whole-record bindings.
                for field in plan.layouts.iter().chain(&plan.projected) {
                    let rules = recipes.remove(field).ok_or_else(|| {
                        Failure::InvalidPlan(format!("Missing XML recipe for {field}"))
                    })?;
                    if result.xml.rules.insert(field.clone(), rules).is_some() {
                        return Err(Failure::InvalidPlan(format!(
                            "Repeated XML provider for {field}"
                        )));
                    }
                }
                result.projected.extend(plan.projected);
                providers.push((lib.clone(), (header, body)));
                result.layouts.extend(plan.layouts);
                result.widgets.extend(plan.widgets);
                for name in plan.vision {
                    let id = resolved.regions.get(&name).ok_or_else(|| {
                        Failure::InvalidPlan(format!("Missing external region for {name}"))
                    })?;
                    result.vision.insert(name, *id);
                }
                // Retain the proven target set, not just its declaration. The
                // registry rechecks it against the complete dependency closure.
                for name in &plan.references {
                    if let Some(keys) = resolved
                        .targets
                        .triggers
                        .get(name)
                        .filter(|s| !s.is_empty())
                    {
                        result.startup.aliases.insert(name.clone(), keys.clone());
                    }
                }
                for (key, ids) in resolved.targets.areas {
                    if plan.references.contains(&key) {
                        result.areas.targets.insert(key, ids.into_iter().collect());
                    }
                }
                result.cursor_sources.push((lib.clone(), script.clone()));
                result.areas.providers.push(script);
                result.references.extend(plan.references);
                callbacks.extend(plan.callbacks);
                known = plan.known;
                found = true;
                break;
            }
            if !found {
                result.diagnostics.push(format!(
                    "ExternalSkipped\tlibrary\t{lib}\tSource unavailable"
                ));
            }
        }
        if project && code.contains("DialogDestroyAll") {
            let windows = result
                .widgets
                .iter()
                .filter(|(p, k)| {
                    matches!(k.as_str(), "Dialog" | "Control")
                        && p.contains('.')
                        && !p.contains('[')
                })
                .map(|(p, _)| p.clone())
                .collect::<Vec<_>>();
            if !windows.is_empty() {
                let proof = reader.scripts(code, &roots, &mods).and_then(|scripts| {
                    super::native::provider_windows::resolve(ast, code, scripts, windows)
                });
                match proof {
                    Ok(bindings) => result.provider_windows = bindings,
                    Err(error) => result.diagnostics.push(format!(
                        "ProviderWindowDeferred\tDialog\tclosure\t{}",
                        error.replace(['\r', '\n', '\t'], " ")
                    )),
                }
            }
        }
        if !result.xml.rules.is_empty() {
            let hooks = result
                .xml
                .rules
                .iter()
                .map(|(name, rules)| {
                    (
                        name.clone(),
                        rules
                            .iter()
                            .map(|(axes, ty, path)| (!axes.is_empty(), ty.clone(), path.clone()))
                            .collect(),
                    )
                })
                .collect();
            let mut descriptors = mods.clone();
            descriptors.push(folder.to_owned());
            match crate::library::layout::resolve(
                ast,
                &reader,
                &descriptors,
                hooks,
                code.to_owned(),
                providers,
                project,
            ) {
                Ok((verified, transitions, constants)) => {
                    result.xml.constants = constants;
                    result.xml.verified = verified;
                    result.xml.transitions = transitions;
                }
                // A missing descriptor cannot grant an inherited default.
                // Keep direct XML bindings and surface the missing proof.
                Err(Failure::InvalidPlan(reason)) => result.diagnostics.push(format!(
                    "ExternalLayoutDeferred\tControl\tXML defaults\t{}",
                    reason.replace(['\n', '\r', '\t'], " ")
                )),
                Err(other) => return Err(other),
            }
        }
        result.ages = ages.finish(
            &mut result.declarations,
            &mut result.diagnostics,
            &mut result.startup.provider,
        )?;
        if !callbacks.is_empty() {
            let deps = bindings::Dependencies {
                adapter,
                roots: &roots,
                mods: &mods,
            };
            let request = bindings::Request {
                callbacks,
                aliases: result.startup.aliases.clone(),
                modes: true,
                waits: true,
            };
            let (registry, eligible) = bindings::registry(ast, effects, code, deps, request, true)?;
            if project {
                result.startup.handlers = registry.handlers;
                result.startup.modes = registry.modes.into_iter().collect();
                result.startup.waits = registry.risks.into_iter().collect();
            }
            result.notes = registry.reports;
            for (handle, (candidate, clocks)) in eligible {
                result.clocks.insert(handle.clone(), clocks);
                result
                    .candidates
                    .insert(handle, crate::library::lower::Target::Dispatch(candidate));
            }
            if project {
                for (handle, candidate) in registry.bound {
                    result.bound.insert(
                        handle.clone(),
                        (candidate.clicks.clone(), candidate.proof.clone()),
                    );
                    result
                        .candidates
                        .insert(handle, crate::library::lower::Target::Registered(candidate));
                }
            }
        }
        Ok(result)
    }
}
