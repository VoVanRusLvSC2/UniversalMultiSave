//! Prove trigger ownership across the full reachable include closure.
//! Only a completed proof can export session gates or resume candidates.
use super::{
    closure::{self, Script},
    widgets::ByName,
};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::effects::Effects;
use ums_recovery::{
    analysis::{triggers::Startup, Analysis},
    Failure,
};

pub type Aliases = BTreeMap<String, BTreeSet<String>>;
pub type Handler = (String, String, Vec<String>);
pub struct Request {
    pub callbacks: ByName,
    pub aliases: Aliases,
    pub modes: bool,
    pub waits: bool,
}
#[derive(Default)]
pub struct Bindings {
    pub handlers: Vec<Handler>,
    pub modes: ByName,
    pub risks: ByName,
    pub reports: Vec<String>,
}

pub fn resolve(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    files: &[Script],
    code: &str,
    request: Request,
) -> Result<Bindings, Failure> {
    let functions = ast.library_functions(effects, files)?;
    let risks =
        closure::paths(functions, request.callbacks.clone()).map_err(Failure::InvalidPlan)?;
    let mut result = Bindings {
        risks,
        ..Default::default()
    };
    for (name, path) in &result.risks {
        result
            .reports
            .push(format!("LibraryWait\ttrigger\t{name}\t{path}"));
    }
    let mut source = String::new();
    for (_, body) in files {
        source.push_str(body);
        source.push('\n');
    }
    source.push_str(code);
    let facts = Startup {
        library: true,
        modes: request.modes,
        ..Default::default()
    };
    let owned = ast.startup(source.clone(), facts)?;
    let aliases = request
        .aliases
        .keys()
        .map(|name| (name.clone(), "trigger".to_owned()))
        .collect();
    let proven = ast.reference_targets(&source, &aliases, &[])?;
    let targets = proven
        .triggers
        .into_iter()
        .filter(|(alias, targets)| request.aliases.get(alias) == Some(targets))
        .flat_map(|(_, targets)| targets)
        .collect::<BTreeSet<_>>();
    let map = if request.modes && owned["modes"].is_object() {
        ast.global_triggers(code)?
    } else {
        BTreeSet::new()
    };
    let bad = || Failure::Query("Invalid imported trigger evidence".into());
    for (key, row) in owned["triggers"].as_object().ok_or_else(bad)? {
        if result.risks.contains_key(key) && !request.waits {
            continue;
        }
        let callback = row[0].as_str().ok_or_else(bad)?;
        let events: Vec<String> = serde_json::from_value(row[1].clone()).map_err(|_| bad())?;
        // Periodic events have a separate clock. Never publish a session
        // predicate for a trigger whose clock registration was rejected.
        if events.iter().any(|e| {
            matches!(
                e.as_str(),
                "TriggerAddEventTimeElapsed" | "TriggerAddEventTimePeriodic"
            )
        }) {
            continue;
        }
        if let Some(gate) = owned["modes"].get(key) {
            if targets.contains(key) || request.callbacks.contains_key(key) || !map.contains(key) {
                continue;
            }
            result
                .modes
                .insert(key.clone(), gate.as_str().ok_or_else(bad)?.into());
        } else if request.callbacks.get(key).map(String::as_str) != Some(callback)
            && !targets.contains(key)
        {
            continue;
        }
        result.handlers.push((key.clone(), callback.into(), events));
        result.reports.push(format!(
            "LibraryStartup\ttrigger\t{key}\t{callback} through {} scripts",
            files.len()
        ));
    }
    Ok(result)
}

/// Keep the dependency snapshot inside the compiler. Candidate registration,
/// timer ownership and startup checks must all see the same version of a file.
pub fn registry(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    code: &str,
    dependencies: Dependencies<'_>,
    request: Request,
    include_loops: bool,
) -> Result<(Bindings, super::loops::Eligible), Failure> {
    let files = super::reader::Reader {
        adapter: dependencies.adapter,
    }
    .scripts(code, dependencies.roots, dependencies.mods)
    .map_err(Failure::InvalidPlan)?;
    let callbacks = request.callbacks.clone();
    let result = resolve(ast, effects, &files, code, request)?;
    let mut plans = Default::default();
    if include_loops && !result.risks.is_empty() {
        let selected = super::loops::select(&result.handlers, &callbacks, &result.risks);
        if !selected.is_empty() {
            let library = files
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let pending = ast.in_project(|tree| {
                super::loops::Pending::discover(tree, effects, &library, code, selected)
            })?;
            plans = pending.resolve(ast, library, code)?;
        }
    }
    Ok((result, plans))
}

pub struct Dependencies<'a> {
    pub adapter: &'a std::path::Path,
    pub roots: &'a [std::path::PathBuf],
    pub mods: &'a [std::path::PathBuf],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::lower::{Compiler, Plan};
    use std::{fs, path::Path};
    use ums_galaxy::frames::entry::Catalog;
    use ums_recovery::analysis::compile::Source;
    use ums_recovery::query::{Cache, Policy, Session};

    #[test]
    fn dependency_to_resumable_worker_without_host_callbacks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut vm = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut vm,
            cache: &cache,
            policy: Policy::Memory,
        };
        let effects = Effects::catalog();
        let events =
            Catalog::from_json(&fs::read_to_string(root.join("catalog/signatures.json")).unwrap())
                .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let library = folder.path().join("Clock.SC2Mod");
        fs::create_dir(&library).unwrap();
        fs::write(
            library.join("Clock.galaxy"),
            r#"
trigger libA_gt_Job;
timer watch;
bool Run(bool testConds,bool runActions){
    int tick;
    if(!runActions){return true;}
    while(true){
        tick=FixedToInt(TimerGetElapsed(watch));
        Wait(1.0,c_timeGame);
    }
    return true;
}
void Register(){
    watch=TimerCreate();
    libA_gt_Job=TriggerCreate("Run");
    TriggerEnable(libA_gt_Job,false);
}
"#,
        )
        .unwrap();
        let code = r#"include "Clock"
void InitMap(){Register();}
void Start(){TriggerExecute(libA_gt_Job,true,false);}
void Cancel(){TriggerStop(libA_gt_Job);}"#;
        let deps = Dependencies {
            adapter: Path::new(""),
            roots: &[],
            mods: &[library],
        };
        let request = Request {
            callbacks: ByName::from([("libA_gt_Job".into(), "Run".into())]),
            aliases: Aliases::new(),
            modes: false,
            waits: true,
        };
        let (bindings, mut plans) =
            registry(&mut ast, &effects, code, deps, request, true).unwrap();
        let (candidate, clocks) = plans
            .remove("libA_gt_Job")
            .unwrap_or_else(|| panic!("{:?}", bindings.reports));
        assert_eq!(clocks, ["watch"]);
        let selected = BTreeMap::from([("libA_gt_Job".into(), candidate)]);
        let workers = vec![(1, code.to_string())];
        let proof = ast
            .in_project(|tree| Plan::discover(tree, "", &workers, &selected))
            .unwrap();
        let compiler = Compiler {
            source: &Source::new(code.into()),
            effects: &effects,
            events: &events,
            timed: Default::default(),
        };
        let result = compiler
            .lower(&mut ast, &workers, 2, selected, proof)
            .unwrap();
        assert_eq!(
            result.owners,
            [("libA_gt_Job".into(), 2)],
            "{:?}",
            result.notes
        );
        assert_eq!(result.edits[0].1.matches("UMSW_Library2()").count(), 2);
        assert_eq!(result.workers[0].3, 1);
    }
}
