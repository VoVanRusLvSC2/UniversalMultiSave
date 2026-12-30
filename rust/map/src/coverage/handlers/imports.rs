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
    pub constants: Vec<ums_galaxy::inventory::Constant>,
    pub delays: BTreeSet<String>,
    pub candidates: Candidates,
    pub notes: Vec<String>,
    pub clocks: std::collections::BTreeMap<String, Vec<String>>,
}

impl Imports {
    pub(super) fn resolve(
        ast: &mut Analysis<'_>,
        effects: &Effects,
        adapter: &Path,
        folder: &Path,
        roots: &[PathBuf],
        code: &str,
    ) -> Result<Self, Failure> {
        let mut result = Self::default();
        let (libraries, names) =
            ums_galaxy::libraries::external(code).map_err(Failure::InvalidPlan)?;
        if libraries.is_empty() {
            return Ok(result);
        }
        let mut roots = roots.to_vec();
        if let Some(base) = std::env::var_os("ProgramFiles(x86)") {
            roots.push(PathBuf::from(base).join("StarCraft II"));
        }
        let io = |e: io::Error| Failure::InvalidPlan(e.to_string());
        let info = crate::xml::read(&folder.join("DocumentInfo")).map_err(io)?;
        let mods = crate::library::dependencies(&info, &roots).map_err(io)?;
        let reader = Reader { adapter };
        let mut callbacks = std::collections::BTreeMap::new();
        for lib in libraries {
            let prefix = format!("lib{}_gt_", &lib[3..]);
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
                result.delays.extend(ast.timed_helpers(&body, &lib)?);
                let script = format!("{header}\n{body}");
                result.constants.extend(
                    crate::library::fields::constants(&lib, &script)
                        .map_err(Failure::InvalidPlan)?,
                );
                if names.iter().any(|name| name.starts_with(&prefix)) {
                    let mut handles = ast.global_triggers(&script)?;
                    handles.retain(|name| name.starts_with(&prefix) && names.contains(name));
                    callbacks.extend(ast.imported_handlers(&format!("{script}\n{code}"), handles)?);
                }
                break;
            }
        }
        if !callbacks.is_empty() {
            let deps = bindings::Dependencies {
                adapter,
                roots: &roots,
                mods: &mods,
            };
            let request = bindings::Request {
                callbacks,
                aliases: Default::default(),
                modes: true,
                waits: true,
            };
            let (registry, eligible) = bindings::registry(ast, effects, code, deps, request, true)?;
            result.notes = registry.reports;
            for (handle, (candidate, clocks)) in eligible {
                result.clocks.insert(handle.clone(), clocks);
                result.candidates.insert(handle, candidate);
            }
        }
        Ok(result)
    }
}
