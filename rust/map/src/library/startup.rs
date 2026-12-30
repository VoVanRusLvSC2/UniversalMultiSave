//! Preserve the provider's public handle when calls originate inside an
//! installed mod or from an engine event. The dependency is read-only. Only a
//! unique startup assignment with a closed set of uses can be rebound.
use super::{
    bindings::Handler,
    loops::{Call, Source},
    lower::Output,
};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::{
    effects::Effects,
    frames::{
        recursive::inventory::Graph,
        registrations::{invokes, local::Local},
    },
    inline,
};
use ums_recovery::{analysis::Analysis, library_projection::Library, Failure};

mod closed;
mod dispatch;
pub(crate) use closed::confirmed;
pub(crate) use dispatch::guard_dispatch;
pub(crate) type Manifest = BTreeMap<String, (Vec<String>, Option<closed::Proof>)>;

#[derive(Clone)]
pub struct Bound {
    pub(super) body: String,
    pub(crate) clicks: Vec<String>,
    pub(crate) proof: Option<closed::Proof>,
    callback: String,
    registrations: Vec<String>,
}

impl Bound {
    pub(super) fn emit(&self, out: &mut Output, handle: &str, owner: u32, steps: usize) {
        let setup = format!("UMSW_Adopt{owner}()");
        out.declarations.push(format!("void {setup};"));
        // Also installed by the editor export if Galaxy is regenerated.
        out.install.push(format!("    {setup};"));
        out.callbacks.push(
            include_str!("../../../../src/ums_scenario/galaxy/LibraryBinding.galaxy")
                .replace("\r\n", "\n")
                .replace("@owner", &owner.to_string())
                .replace("@source", handle)
                .replace("@callback", &self.callback)
                .replace("@registrations", &self.registrations.join("\n")),
        );
        out.notes.push(format!(
            "LibraryBinding\ttrigger\t{handle}\towner {owner}, {steps} sites, {} subscriptions",
            self.registrations.len()
        ));
    }
}

/// Replay only constant wildcard subscriptions. A runtime expression could
/// allocate a second object or resolve to a different unit on a later call.
fn uses(
    source: &Source<'_>,
    rows: &[Call],
    handle: &str,
    creation: Option<isize>,
) -> Result<Vec<(String, String)>, String> {
    let mut found = HashSet::new();
    let mut events = vec![];
    for row in rows {
        let Some(tokens) = source.span(row) else {
            continue;
        };
        if tokens.get(2).is_none_or(|t| t.text != handle) {
            continue;
        }
        let words = tokens.iter().map(|t| t.text).collect::<Vec<_>>();
        match (words.as_slice(), row.4) {
            (["TriggerExecute", "(", _, ",", "true" | "false", ",", "false", ")"], 3)
            | (["TriggerStop" | "TriggerIsEnabled", "(", _, ")"], 1)
            | (["TriggerEnable", "(", _, ",", "true" | "false", ")"], 2) => {}
            (["TriggerAddEventUnitClick", "(", _, ",", "null", ",", "c_playerAny", ")"], 3)
            | (
                ["TriggerAddEventDialogControl", "(", _, ",", "c_playerAny", ",", "c_invalidDialogControlId", ",", "c_triggerControlEventTypeClick", ")"],
                4,
            ) if creation == Some(row.2) => {
                events.push((row.3.clone(), format!("    {};", words.concat())));
            }
            _ => return Err(format!("unresolved use of {handle} at {}", tokens[0].line)),
        }
        if !found.insert(tokens[2].start) {
            return Err("duplicate reference span".into());
        }
    }
    // The header declaration and unique startup assignment are independently
    // verified by Recovery. Every other token needs a distinct direct call.
    let reserved = if creation.is_some() { 2 } else { 0 };
    if source.count(handle) != found.len() + reserved {
        return Err("trigger reference escapes the registered binding".into());
    }
    Ok(events)
}

struct Project<'a> {
    provider: Source<'a>,
    map: Source<'a>,
    facts: Library,
    graph: Graph,
}

/// An event comparison alone does not prove that the right hand side is
/// a control. Require a matching constructor write in the same provider.
fn click_cells(
    checks: &str,
    provider: &Source<'_>,
    facts: &Library,
) -> Result<Vec<String>, String> {
    let guard = Source::new(checks)?;
    let mut matched = std::collections::BTreeSet::new();
    for window in guard.items.windows(8) {
        let names = window.iter().map(|t| t.text).collect::<Vec<_>>();
        let ["EventDialogControl", "(", ")", "==", name, "[", index, "]"] = names.as_slice() else {
            continue;
        };
        if !facts.int_arrays.contains(*name) || !index.bytes().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let assignments = provider
            .items
            .windows(9)
            .filter(|site| {
                facts.control_writes.contains(&site[5].start)
                    && site.iter().map(|t| t.text).eq([
                        *name,
                        "[",
                        *index,
                        "]",
                        "=",
                        "DialogControlLastCreated",
                        "(",
                        ")",
                        ";",
                    ])
            })
            .count();
        if assignments == 1 {
            matched.insert(format!("{name}[{index}]"));
        }
    }
    Ok(matched.into_iter().collect())
}

impl Project<'_> {
    fn prepare(
        &self,
        effects: &Effects,
        handler: &Handler,
        local: &Local,
    ) -> Result<Bound, String> {
        let (handle, callback, events) = handler;
        if self.facts.opaque.contains(callback) {
            return Err("unresolved call in external callback closure".into());
        }
        let name = format!("\"{callback}\"");
        let mut assignments = self.facts.creation.iter().filter(|(h, _)| h == handle);
        let Some((_, owner)) = assignments.next() else {
            return Err("missing startup assignment".into());
        };
        if *owner < 0
            || assignments.next().is_some()
            || self.provider.count(callback) != 1
            || self.provider.count(&name) != 1
            || self.map.count(callback) != 0
            || self.map.count(&name) != 0
            || self.provider.count("TriggerFind") != 0
            || self.map.count("TriggerFind") != 0
            || local.handles.as_slice() != std::slice::from_ref(handle)
            || local.private
        {
            return Err("ambiguous trigger identity or dynamic lookup".into());
        }
        let registrations = uses(
            &self.provider,
            &self.facts.registrations,
            handle,
            Some(*owner),
        )?;
        uses(&self.map, &self.facts.host_registrations, handle, None)?;
        // A provider can call another trigger directly while InitMap is still
        // constructing the library. Such a frame would predate our handoff.
        for (src, rows, functions) in [
            (
                &self.provider,
                &self.facts.registrations,
                &self.facts.functions,
            ),
            (
                &self.map,
                &self.facts.host_registrations,
                &self.facts.host_functions,
            ),
        ] {
            for row in rows.iter().filter(|row| row.3 == "TriggerExecute") {
                if src
                    .span(row)
                    .and_then(|ts| ts.get(2))
                    .is_some_and(|t| t.text == handle)
                    && functions
                        .get(row.2 as usize)
                        .is_none_or(|name| self.facts.initializing.contains(name))
                {
                    return Err("trigger can start before MapInit handoff".into());
                }
            }
        }
        if !events.iter().eq(registrations.iter().map(|(name, _)| name)) {
            return Err("startup subscriptions disagree with Recovery".into());
        }
        let (_, body, checks) = local
            .separate(&Default::default())?
            .ok_or("unresolved callback condition")?;
        let blocked = &self.graph.blocked;
        if !effects.wait_calls(&checks)?.is_empty() || invokes(&checks, blocked)? {
            return Err("condition can suspend".into());
        }
        let body = if invokes(&body, blocked)? {
            inline::expand(&body, self.graph.index.definitions(false), |_, _, _, _| {
                Ok(None)
            })?
            .0
        } else {
            body
        };
        // Reject unexpanded calls (including recursion) and non-suspending
        // helpers that would read stale engine event data after a resume.
        if invokes(&body, blocked)?
            || invokes(&body, self.graph.index.contextual())?
            || effects
                .wait_calls(&body)?
                .iter()
                .any(|(name, _)| name != "Wait")
        {
            return Err("unresolved helper, event reader or wait".into());
        }
        Ok(Bound {
            proof: closed::analyze(&self.provider, &self.facts, callback, events),
            clicks: if events.iter().any(|e| e == "TriggerAddEventDialogControl") {
                click_cells(&checks, &self.provider, &self.facts)?
            } else {
                vec![]
            },
            body,
            callback: callback.clone(),
            registrations: registrations.into_iter().map(|(_, code)| code).collect(),
        })
    }
}

pub(super) fn discover(
    tree: &mut Analysis<'_>,
    effects: &Effects,
    library: &str,
    code: &str,
    handlers: &[Handler],
    reports: &mut Vec<String>,
) -> Result<BTreeMap<String, Bound>, Failure> {
    let selected = handlers
        .iter()
        .map(|(h, cb, _)| (h.clone(), cb.clone()))
        .collect();
    let mut plans = BTreeMap::new();
    let Some(facts) = tree.library_dispatch(effects, library, code, &selected)? else {
        return Ok(plans);
    };
    let callbacks = tree.local_callbacks(
        effects,
        vec![(library.to_owned(), false)],
        handlers
            .iter()
            .map(|(h, cb, _)| (Some(h.clone()), cb.clone(), 0))
            .collect(),
        code,
        Default::default(),
    )?;
    let project = Project {
        provider: Source::new(library).map_err(Failure::InvalidPlan)?,
        map: Source::new(code).map_err(Failure::InvalidPlan)?,
        facts,
        graph: tree.helper_graph(effects, "", library, vec![])?,
    };
    for handler in handlers {
        let (h, cb, _) = handler;
        let result = callbacks
            .targets
            .iter()
            .find(|f| f.name == *cb)
            .ok_or_else(|| "missing unique callback body".to_string())
            .and_then(|local| project.prepare(effects, handler, local));
        match result {
            Ok(bound) => {
                plans.insert(h.clone(), bound);
            }
            Err(reason) => reports.push(format!("LibraryBindingDeferred\ttrigger\t{h}\t{reason}")),
        }
    }
    Ok(plans)
}

/// Prefer the gap after the editor's library initializer so library events
/// still precede map events. Handwritten entry points can only guarantee
/// complete initialization at the end of InitMap.
fn install_offset(code: &str) -> Result<usize, Failure> {
    let (begin, end) =
        crate::startup::entry(code).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let start = code
        .char_indices()
        .nth(begin)
        .ok_or_else(|| Failure::InvalidPlan("Missing InitMap declaration".into()))?
        .0;
    let body = &code[start..];
    let head = ums_galaxy::tokens(body)
        .take(17)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let canonical = [
        "void",
        "InitMap",
        "(",
        ")",
        "{",
        "InitLibs",
        "(",
        ")",
        ";",
        "InitGlobals",
        "(",
        ")",
        ";",
        "InitTriggers",
        "(",
        ")",
        ";",
    ];
    let at = if head.iter().map(|t| t.text).eq(canonical) {
        head[9].start
    } else {
        end - begin
    };
    body.char_indices()
        .nth(at)
        .map(|(i, _)| start + i)
        .ok_or_else(|| Failure::InvalidPlan("Missing InitMap terminator".into()))
}

/// Run before any MapInit event can start the original worker. The public
/// variable and callback checked by the transfer registry must agree.
pub(crate) fn attach(
    code: &mut String,
    runtime: &mut crate::gui::assembly::ResultSet,
    handlers: &mut [Handler],
    bindings: &Manifest,
) -> Result<(), Failure> {
    let mut setup = String::new();
    let mut refresh = String::new();
    for (name, owner) in &runtime.owners {
        let Some((cells, _)) = bindings.get(name) else {
            continue;
        };
        let prefix = format!("LibraryBinding\ttrigger\t{name}\towner {owner},");
        if !runtime
            .frames
            .notes
            .iter()
            .any(|row| row.starts_with(&prefix))
        {
            return Err(Failure::InvalidPlan(format!(
                "Missing external binding receipt for {name}"
            )));
        }
        let entry = format!("UMSW_LibraryEntry{owner}");
        let Some((_, callback, _)) = handlers.iter_mut().find(|(h, _, _)| h == name) else {
            return Err(Failure::InvalidPlan(format!(
                "Missing startup callback {name}"
            )));
        };
        if !runtime.frames.script.contains(&format!("bool {entry}("))
            || !runtime
                .frames
                .workers
                .iter()
                .any(|(n, h, steps)| n == owner && *h == format!("uwMap[{owner}]") && *steps > 0)
        {
            return Err(Failure::InvalidPlan(format!(
                "Incomplete external worker {name}"
            )));
        }
        *callback = entry;
        setup.push_str(&format!("    UMSW_Adopt{owner}();\n"));
        refresh.push_str(&closed::witness(name, *owner));
        if runtime.frames.script.contains("void UMSW_Track(") {
            for (index, cell) in cells.iter().enumerate() {
                refresh.push_str(
                    &include_str!("../../../../src/ums_scenario/galaxy/LibraryClick.galaxy")
                        .replace("\r\n", "\n")
                        .replace("@owner", &owner.to_string())
                        .replace("@cell", cell)
                        .replace("@key", &format!("UMS.ext.{owner}.{index}")),
                );
                runtime
                    .frames
                    .notes
                    .push(format!("LibraryClick\t{owner}\t{name}\t{cell}"));
            }
        }
    }
    inject_fields(&mut runtime.frames.script, &refresh)?;
    if !setup.is_empty() {
        let pos = install_offset(code)?;
        code.insert_str(pos, &setup);
    }
    Ok(())
}

fn inject_fields(script: &mut String, refresh: &str) -> Result<(), Failure> {
    if !refresh.is_empty() {
        let marker = include_str!("../../../../src/ums_scenario/galaxy/FrameTransfers.galaxy")
            .replace("\r\n", "\n");
        let head = marker
            .split_once("// @fields\n")
            .and_then(|(_, part)| part.split_once("// @cursor\n"))
            .map(|(part, _)| part.trim_end())
            .ok_or_else(|| Failure::InvalidPlan("Missing field transfer template".into()))?;
        if script.matches(head).count() != 1 {
            return Err(Failure::InvalidPlan("Missing field transfer entry".into()));
        }
        *script = script.replacen(head, &format!("{head}\n{refresh}"), 1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::lower::{Compiler, Plan, Target};
    use ums_galaxy::frames::entry::Catalog;
    use ums_recovery::{
        analysis::compile::Source as FrameSource,
        query::{Cache, Policy, Session},
    };

    #[test]
    fn constant_filters_and_all_references_are_required() {
        let line = "TriggerAddEventUnitClick(h,null,c_playerAny)";
        let pre = "trigger h; h=TriggerCreate(\"Job\");";
        let project = format!("{pre}{line};");
        let offset = pre.len();
        let event = (
            offset,
            offset + line.len(),
            7,
            "TriggerAddEventUnitClick".into(),
            3,
        );
        let calls = [event];
        let source = Source::new(&project).unwrap();
        assert_eq!(
            uses(&source, &calls, "h", Some(7)).unwrap()[0].1.trim(),
            format!("{line};")
        );
        assert!(uses(&source, &calls, "h", Some(8)).is_err());
        for unsafe_code in [
            project.replace("null", "hero"),
            format!("{project} copy=h;"),
            format!("{project} TriggerDestroy(h);"),
        ] {
            assert!(uses(&Source::new(&unsafe_code).unwrap(), &calls, "h", Some(7)).is_err());
        }
    }

    #[test]
    fn registered_click_preserves_checks_event_and_nested_continuation() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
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
        let provider = r#"
trigger libM_gt_Job;
int completed;
int[2] menu;
bool[4] readyByPlayer;
void Pause(fixed seconds, int clock){ Wait(seconds,clock); }
bool Option(int player,int button){
    Pause(0.1,c_timeReal);
    if(player<1 || !readyByPlayer[player]){return false;}
    Pause(0.2,c_timeGame);
    completed=button;
    return true;
}
bool libM_gt_Job_Func(bool testConds,bool runActions){
    int click;
    bool ready;
    ready=true;
    if(testConds){if(!(EventDialogControl()==menu[0])){return false;}}
    if(!runActions){return true;}
    click=EventDialogControl();
    if(ready){Option(EventPlayer(),click);}
    return true;
}
void Register(){
    menu[0]=DialogControlLastCreated();
    libM_gt_Job=TriggerCreate("libM_gt_Job_Func");
    TriggerAddEventDialogControl(libM_gt_Job,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
void Cancel(){TriggerStop(libM_gt_Job);}
"#;
        let mut code = "// 🌐\nvoid InitMap(){ Register(); }\nvoid Disable(){ TriggerEnable(libM_gt_Job,false); }".to_string();
        let mut handlers = vec![(
            "libM_gt_Job".to_string(),
            "libM_gt_Job_Func".to_string(),
            vec!["TriggerAddEventDialogControl".to_string()],
        )];
        let mut notes = vec![];
        let state = ums_recovery::library_projection::worker_state(
            &ast.project_tree(provider).unwrap(),
            provider,
            &HashSet::from(["libM_gt_Job".to_string()]),
            &HashSet::from(["readyByPlayer".into(), "notReferenced".into()]),
        )
        .unwrap();
        assert_eq!(state, HashSet::from(["readyByPlayer".into()]));
        let plans = ast
            .in_project(|tree| discover(tree, &effects, provider, &code, &handlers, &mut notes))
            .unwrap();
        assert_eq!(plans.len(), 1, "{notes:?}");
        assert_eq!(plans["libM_gt_Job"].clicks, ["menu[0]"]);
        let unsafe_provider =
            provider.replace("completed=button;", "UnknownExternalAction(button);");
        let rejected = ast
            .in_project(|tree| {
                discover(
                    tree,
                    &effects,
                    &unsafe_provider,
                    &code,
                    &handlers,
                    &mut notes,
                )
            })
            .unwrap();
        assert!(rejected.is_empty());
        assert!(notes
            .iter()
            .any(|line| line.contains("unresolved call in external callback closure")));
        let early = code.replace(
            "Register();",
            "Register(); TriggerExecute(libM_gt_Job,true,false);",
        );
        let rejected = ast
            .in_project(|tree| discover(tree, &effects, provider, &early, &handlers, &mut notes))
            .unwrap();
        assert!(rejected.is_empty());
        assert!(notes
            .iter()
            .any(|line| line.contains("before MapInit handoff")));
        let candidates = plans
            .into_iter()
            .map(|(h, c)| (h, Target::Registered(c)))
            .collect();
        let proof = ast
            .in_project(|tree| Plan::discover(tree, &code, &[], &candidates))
            .unwrap();
        let events = Catalog::from_json(
            &std::fs::read_to_string(root.join("catalog/signatures.json")).unwrap(),
        )
        .unwrap();
        let source = FrameSource::new(code.clone());
        let compiler = Compiler {
            source: &source,
            effects: &effects,
            events: &events,
            timed: Default::default(),
        };
        let out = compiler.lower(&mut ast, &[], 2, candidates, proof).unwrap();
        assert_eq!(out.owners.len(), 1, "{:?}", out.notes);
        let script = &out.callbacks[0];
        assert!(script.contains("libM_gt_Job_Func(true,false)"));
        assert!(
            script.find("uwHead[2]").unwrap()
                < script.find("libM_gt_Job_Func(true,false)").unwrap()
        );
        assert_eq!(script.matches("TriggerAddEventDialogControl(").count(), 1);
        assert_eq!(out.workers[0].3, 2);
        assert!(out.workers[0].2.contains("EventPlayer()"));
        assert!(!out.workers[0].2.contains("Option("));
        let fields = include_str!("../../../../src/ums_scenario/galaxy/FrameTransfers.galaxy")
            .replace("\r\n", "\n");
        let fields = fields
            .split_once("// @fields\n")
            .unwrap()
            .1
            .split_once("// @cursor\n")
            .unwrap()
            .0;
        let index = include_str!("../../../../src/ums_scenario/galaxy/ControlIndex.galaxy");
        let mut runtime = crate::gui::assembly::ResultSet {
            owners: out.owners,
            frames: crate::gui::runtime::Published {
                script: format!("{index}\n{fields}}}\n{script}"),
                workers: vec![(2, "uwMap[2]".into(), 2)],
                screen: None,
                sites: Default::default(),
                notes: out.notes,
            },
        };
        attach(
            &mut code,
            &mut runtime,
            &mut handlers,
            &Manifest::from([(
                "libM_gt_Job".to_string(),
                (vec!["menu[0]".to_string()], None),
            )]),
        )
        .unwrap();
        assert_eq!(handlers[0].1, "UMSW_LibraryEntry2");
        assert!(runtime
            .frames
            .script
            .contains("UMSW_Track(\"UMS.ext.2.0\",menu[0]);"));
        assert!(code.find("Register();").unwrap() < code.find("UMSW_Adopt2();").unwrap());
    }
}
#[test]
fn library_subscriptions_precede_editor_events_in_the_game_copy() {
    let script = "// 🌐\nvoid InitMap(){InitLibs(); // 📍\nInitGlobals(); InitTriggers();}";
    assert_eq!(
        install_offset(script).unwrap(),
        script.find("InitGlobals").unwrap()
    );
    let script = "void InitMap(){InitLibs(); CustomSetup();}";
    assert_eq!(install_offset(script).unwrap(), script.find('}').unwrap());
}
