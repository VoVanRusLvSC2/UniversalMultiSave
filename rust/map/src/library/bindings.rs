//! Prove trigger ownership across the full reachable include closure.
//! Only a completed proof can export session gates or resume candidates.
use super::{
    closure::{self, Script},
    widgets::ByName,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};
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
    pub bound: BTreeMap<String, super::startup::Bound>,
    pub handlers: Vec<Handler>,
    pub modes: ByName,
    pub risks: ByName,
    pub reports: Vec<String>,
}

/// Keep the original suspension path for review. Only final assembly can
/// attest that every start/stop was rewritten and its worker was published.
pub(crate) fn published_reports(
    reports: Vec<String>,
    runtime: &crate::gui::assembly::ResultSet,
) -> Vec<String> {
    let mut reports = reports;
    for (name, owner) in &runtime.owners {
        let alias = format!("uwMap[{owner}]");
        if !runtime
            .frames
            .workers
            .iter()
            .any(|(id, handle, count)| id == owner && handle == &alias && *count > 0)
        {
            continue;
        }
        let prefix = format!("LibraryWait\ttrigger\t{name}\t");
        for line in &mut reports {
            if let Some(path) = line.strip_prefix(&prefix) {
                *line = format!("LibraryContinuation\ttrigger\t{name}\towner {owner}, {path}");
            }
        }
    }
    reports
}

/// A synchronous TriggerExecute only suspends its caller if the callee can
/// yield. Require a permanent startup binding and a fully inspected leaf.
/// Recovery sites carry line numbers, so ambiguous lines stay unresolved.
fn synchronous_leaves(
    functions: &mut [closure::Function],
    files: &[Script],
    owned: &serde_json::Value,
    natives: HashSet<&str>,
) -> Result<Vec<String>, Failure> {
    let names = functions
        .iter()
        .map(|f| f.1.as_str())
        .collect::<HashSet<_>>();
    if names.contains("TriggerExecute") {
        return Ok(vec![]);
    }
    let leaves = functions
        .iter()
        .filter_map(|(_, name, calls, waits)| {
            (waits.is_empty()
                && calls.iter().all(|(callee, _)| {
                    natives.contains(callee.as_str())
                        && !names.contains(callee.as_str())
                        && !callee.starts_with("Trigger")
                }))
            .then_some(name.as_str())
        })
        .collect::<HashSet<_>>();
    let mut resolved = BTreeMap::new();
    for (path, body) in files {
        if !functions.iter().any(|(file, _, _, waits)| {
            file == path && waits.iter().any(|(name, _)| name == "TriggerExecute")
        }) {
            continue;
        }
        let tokens = ums_galaxy::tokens(body)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| Failure::InvalidPlan(e.to_string()))?;
        let mut lines = BTreeMap::new();
        for (i, t) in tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == "TriggerExecute")
        {
            lines
                .entry(t.line)
                .and_modify(|site| *site = None)
                .or_insert(Some(i));
        }
        for (line, site) in lines {
            let Some(i) = site else { continue };
            let Some(call) = tokens.get(i..i + 8) else {
                continue;
            };
            let words = call.iter().map(|t| t.text).collect::<Vec<_>>();
            let ["TriggerExecute", "(", handle, ",", "true" | "false", ",", "true", ")"] =
                words.as_slice()
            else {
                continue;
            };
            let row = &owned["triggers"][*handle];
            let Some(callback) = row[0].as_str() else {
                continue;
            };
            if leaves.contains(callback)
                && row[1].as_array().is_some_and(Vec::is_empty)
                && owned["modes"].get(*handle).is_none()
            {
                resolved.insert((path.as_str(), line), ((*handle).to_owned(), callback));
            }
        }
    }
    let mut notes = Vec::new();
    for (path, caller, _, waits) in functions {
        waits.retain(|(name, line)| {
            if name == "TriggerExecute" {
                if let Some((handle, callback)) = resolved.get(&(path.as_str(), *line)) {
                    notes.push(format!("LibrarySynchronous\ttrigger\t{handle}\t{path}:{line} {caller} -> {callback}, non-suspending native calls"));
                    return false;
                }
            }
            true
        });
    }
    Ok(notes)
}

pub fn resolve(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    files: &[Script],
    code: &str,
    request: Request,
) -> Result<Bindings, Failure> {
    let mut functions = ast.library_functions(effects, files)?;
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
    let reports = synchronous_leaves(&mut functions, files, &owned, ast.native_names().collect())?;
    let risks =
        closure::paths(functions, request.callbacks.clone()).map_err(Failure::InvalidPlan)?;
    let mut result = Bindings {
        risks,
        reports,
        ..Default::default()
    };
    for (name, path) in &result.risks {
        result
            .reports
            .push(format!("LibraryWait\ttrigger\t{name}\t{path}"));
    }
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
    let mut result = resolve(ast, effects, &files, code, request)?;
    let mut plans = Default::default();
    if include_loops && !result.risks.is_empty() {
        let selected = super::loops::select(&result.handlers, &callbacks, &result.risks);
        if !selected.is_empty()
            || result
                .handlers
                .iter()
                .any(|(name, _, _)| result.risks.contains_key(name))
        {
            let library = files
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let pending = ast.in_project(|tree| {
                super::loops::Pending::discover(tree, effects, &library, code, selected)
            })?;
            plans = pending.resolve(ast, library.clone(), code)?;
            let remaining = result
                .handlers
                .iter()
                .filter(|(h, cb, _)| {
                    !plans.contains_key(h)
                        && result.risks.contains_key(h)
                        && callbacks.get(h) == Some(cb)
                })
                .cloned()
                .collect::<Vec<_>>();
            if !remaining.is_empty() {
                result.bound = ast.in_project(|tree| {
                    super::startup::discover(
                        tree,
                        effects,
                        &library,
                        code,
                        &remaining,
                        &mut result.reports,
                    )
                })?;
            }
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
    fn only_a_published_continuation_reclassifies_its_own_path() {
        use crate::gui::{assembly::ResultSet, runtime::Published};
        let runtime = ResultSet {
            owners: vec![("h".into(), 2), ("missing".into(), 3)],
            frames: Published {
                workers: vec![(2, "uwMap[2]".into(), 1), (3, "different".into(), 1)],
                script: String::new(),
                screen: None,
                notes: vec![],
                sites: Default::default(),
            },
        };
        let rows = ["h", "hh", "missing"].map(|h| format!("LibraryWait\ttrigger\t{h}\tpath"));
        let out = published_reports(rows.to_vec(), &runtime);
        assert_eq!(out[0], "LibraryContinuation\ttrigger\th\towner 2, path");
        assert_eq!(&out[1..], &rows[1..]);
    }

    #[test]
    fn synchronous_calls_require_a_unique_native_leaf_and_site() {
        let source = "TriggerExecute(ok,true,true);\nTriggerExecute(bad,true,true);\nTriggerExecute(ok,true,true); TriggerExecute(bad,true,true);\nTriggerExecute(dynamic(),true,true);\nTriggerExecute(unknown,true,true);";
        let owned = serde_json::json!({"triggers":{
            "ok":["Leaf",[]], "bad":["Sleep",[]], "unknown":["Indirect",[]]
        }});
        let files = vec![("lib".into(), source.into())];
        let mut functions: Vec<closure::Function> = vec![
            (
                "lib".into(),
                "Root".into(),
                vec![],
                [1, 2, 3, 3, 4, 5]
                    .map(|i| ("TriggerExecute".into(), i))
                    .to_vec(),
            ),
            (
                "lib".into(),
                "Leaf".into(),
                vec![("Read".into(), 7)],
                vec![],
            ),
            (
                "lib".into(),
                "Sleep".into(),
                vec![("Wait".into(), 8)],
                vec![("Wait".into(), 8)],
            ),
            (
                "lib".into(),
                "Indirect".into(),
                vec![("Helper".into(), 9)],
                vec![],
            ),
        ];
        let notes = synchronous_leaves(
            &mut functions,
            &files,
            &owned,
            HashSet::from(["Read", "Wait"]),
        )
        .unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(
            functions[0].3.iter().map(|s| s.1).collect::<Vec<_>>(),
            [2, 3, 3, 4, 5]
        );
    }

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
        let selected = BTreeMap::from([(
            "libA_gt_Job".into(),
            crate::library::lower::Target::Dispatch(candidate),
        )]);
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
