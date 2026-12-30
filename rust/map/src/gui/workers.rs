//! Plan editor-owned startup delays and standalone actions together. Build
//! both the worker and the Galaxy replacement before describing an XML edit.
//! All indices refer to the unchanged GUI projection of the owning library.
use super::actions::Calls;
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::{
    effects::Effects,
    frames::{
        allocation::Counts, entry::Catalog, gui, models::Timed, recursive::HelpersIndex,
        registrations::patch, resume::MAX_WORKER_BYTES, MAX_OWNERS,
    },
};
use ums_recovery::{
    analysis::{
        compile::{Compiled, Features, Frame, Source},
        Analysis,
    },
    Failure,
};

pub type Trigger = (bool, bool, Vec<String>, Vec<String>);
pub type Action = (usize, bool, Vec<String>);
pub type Worker = (u32, String, String, usize, Counts, Option<String>);
pub type Binding = (usize, String, String);

pub struct Library {
    pub id: String,
    pub triggers: Vec<Trigger>,
    pub calls: Calls,
}
#[derive(Default)]
pub struct Editor {
    pub libraries: Vec<Library>,
    pub actions: Vec<Action>,
    pub calls: Calls,
    pub ids: HashSet<String>,
}

pub struct Inputs<'a> {
    pub effects: &'a Effects,
    pub catalog: &'a Catalog,
    pub helpers: &'a HelpersIndex,
    pub readers: &'a HashSet<String>,
    pub shapes: BTreeMap<String, String>,
    pub timed: Timed,
}

#[derive(Default)]
pub struct Plan {
    pub source: String,
    pub detached: Vec<(usize, usize)>,
    pub bindings: Vec<Binding>,
    pub workers: Vec<Worker>,
}
impl Inputs<'_> {
    fn compile(
        &self,
        ast: &mut Analysis<'_>,
        source: &Source,
        handle: &str,
        body: &str,
        owner: u32,
    ) -> Result<Compiled, Failure> {
        let frame = Frame {
            name: handle,
            owner,
            source,
            body,
            effects: self.effects,
            catalog: self.catalog,
            registry: None,
            readers: Some(self.readers.clone()),
            shapes: self.shapes.clone(),
            controls: Default::default(),
            bind: false,
            staging: false,
            film: false,
            timed: self.timed.clone(),
        };
        Ok(ast.invocation(frame, Features::default())?.worker)
    }
}

impl Editor {
    pub fn plan(
        &self,
        ast: &mut Analysis<'_>,
        input: Inputs<'_>,
        code: String,
        mut owner: u32,
    ) -> Result<Plan, Failure> {
        let mut plan = Plan {
            source: code,
            ..Plan::default()
        };
        if owner > MAX_OWNERS {
            return Ok(plan);
        }
        // These helpers have no map-trigger event context. A fresh source
        // prevents a global of the same name from resolving an implicit handle.
        let source = Source::new(String::new());
        if !self.libraries.is_empty() {
            let prefixes = self
                .libraries
                .iter()
                .map(|lib| format!("lib{}_gt_", lib.id))
                .collect::<Vec<_>>();
            let rows = gui::libraries(&plan.source, &prefixes).map_err(Failure::InvalidPlan)?;
            if rows.len() != self.libraries.len() {
                return Err(Failure::InvalidPlan("Incomplete library lookup".into()));
            }
            let mut edits = vec![];
            for (library, (lib, candidates)) in self.libraries.iter().zip(rows).enumerate() {
                if candidates.len() != lib.triggers.len() {
                    continue;
                }
                for (i, (trigger, candidate)) in lib.triggers.iter().zip(candidates).enumerate() {
                    if owner > MAX_OWNERS {
                        break;
                    }
                    let (disabled, conditional, events, actions) = trigger;
                    let Some((name, start, delay, body)) = candidate else {
                        continue;
                    };
                    if *disabled || *conditional || !lib.calls.delayed(events, actions) {
                        continue;
                    }
                    let worker =
                        input.compile(ast, &source, &format!("uwMap[{owner}]"), &body, owner)?;
                    for (left, right) in [start, delay] {
                        edits.push((left, right, String::new()));
                    }
                    plan.detached.push((library, i));
                    plan.workers.push((
                        owner,
                        name,
                        worker.script,
                        worker.count,
                        worker.sizes,
                        None,
                    ));
                    owner += 1;
                }
            }
            if !edits.is_empty() {
                plan.source = patch(&plan.source, edits).map_err(Failure::InvalidPlan)?;
            }
        }

        // Library edits can move function declarations. Derive action spans
        // from the new script, preserving declaration order across both passes.
        let shapes = self
            .actions
            .iter()
            .map(|(params, action, refs)| {
                (*params, if *action { self.calls.direct(refs) } else { 0 })
            })
            .collect::<Vec<_>>();
        if owner > MAX_OWNERS || shapes.iter().all(|(_, n)| *n == 0) {
            return Ok(plan);
        }
        let mut edits = vec![];
        let actions =
            gui::actions(&plan.source, &shapes, input.helpers).map_err(Failure::InvalidPlan)?;
        for (i, name, start, flat, signature, args, defaults, (left, right)) in actions {
            if owner > MAX_OWNERS {
                break;
            }
            let worker = match input.compile(ast, &source, "TriggerGetCurrent()", &flat, owner) {
                Ok(worker) => worker,
                Err(Failure::InvalidPlan(_)) => continue,
                Err(other) => return Err(other),
            };
            if worker.count != shapes[i].1 || worker.script.len() > MAX_WORKER_BYTES {
                continue;
            }
            let id = gui::Dispatch::Action.id(owner);
            if self.ids.contains(&id) {
                return Err(Failure::InvalidPlan("Helper ID collision".into()));
            }
            let (script, decl, invoke) = gui::bind_action(owner, &worker.script, &signature, &args);
            edits.push((start, start, format!("{decl}\n")));
            edits.push((left, right, format!("\n    {invoke}\n")));
            plan.bindings.push((i, id, invoke));
            plan.workers.push((
                owner,
                name,
                script,
                worker.count,
                worker.sizes,
                Some(defaults),
            ));
            owner += 1;
        }
        if !edits.is_empty() {
            plan.source = patch(&plan.source, edits).map_err(Failure::InvalidPlan)?;
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use ums_recovery::query::{Cache, Policy, Session};

    fn calls() -> Calls {
        Calls::new(vec![
            ("start".into(), false, vec!["00000120".into()], vec![]),
            ("delay".into(), false, vec!["00000242".into()], vec![]),
        ])
    }

    #[test]
    fn detach_only_proven_starts_then_bind_actions_at_relocated_offsets() {
        let code = r#"// 🕒
trigger libX_gt_A;
bool libX_gt_A_Func(bool testConds,bool runActions){
 if (!runActions) {return true;}
 Wait(2.0,c_timeGame); Reward(); return true;
}
void Init(){
 libX_gt_A=TriggerCreate("libX_gt_A_Func");
 TriggerAddEventMapInit(libX_gt_A);
}
// редактор
void gf_A(fixed lp_delay);
void gf_A(fixed lp_delay){Wait(lp_delay,c_timeGame);}"#;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let cache = Cache::default();
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let effects = Effects::catalog();
        let catalog = Catalog::from_json(
            &std::fs::read_to_string(root.join("catalog/signatures.json")).unwrap(),
        )
        .unwrap();
        let helpers = HelpersIndex::new(
            [(
                "gf_A".into(),
                (
                    "void".into(),
                    "fixed lp_delay".into(),
                    "Wait(lp_delay,c_timeGame);".into(),
                ),
            )]
            .into(),
            Default::default(),
            Default::default(),
        );
        let readers = HashSet::new();
        let inputs = || Inputs {
            effects: &effects,
            catalog: &catalog,
            helpers: &helpers,
            readers: &readers,
            shapes: Default::default(),
            timed: Default::default(),
        };
        let mut editor = Editor {
            libraries: vec![Library {
                id: "X".into(),
                triggers: vec![(
                    false,
                    false,
                    vec!["start".into()],
                    vec!["delay".into(), "reward".into()],
                )],
                calls: calls(),
            }],
            calls: calls(),
            actions: vec![(1, true, vec!["delay".into()])],
            ids: Default::default(),
        };
        let plan = editor.plan(&mut ast, inputs(), code.into(), 7).unwrap();
        assert_eq!(plan.detached, [(0, 0)]);
        assert_eq!(plan.workers.len(), 2);
        let (start, action) = (&plan.workers[0], &plan.workers[1]);
        // A startup awaits both the delay and the synchronous child trigger.
        assert_eq!((start.0, start.3, start.5.as_deref()), (7, 2, None));
        assert_eq!(start.2.matches("UMSW_Call(uwSlot,").count(), 1);
        assert_eq!(
            (action.0, action.3, action.5.as_deref()),
            (8, 1, Some("0.0"))
        );
        assert!(!plan.source.contains("TriggerAddEventMapInit("));
        assert!(plan.source.contains("// редактор"));
        assert_eq!(plan.source.matches(&plan.bindings[0].2).count(), 1);
        assert!(plan.source.contains("Reward();"));
        // Feed the real mixed startup/action plan directly into the native
        // frame compiler without a host converting recipes between phases.
        use super::super::runtime::{extras, Dispatch, Runtime};
        assert!(extras(HashSet::from([8]), plan.workers.clone()).is_err());
        let extra = extras(HashSet::new(), plan.workers.clone()).unwrap();
        assert_eq!(extra.install.len(), 3);
        let runtime = Runtime {
            input: ums_galaxy::frames::Input {
                workers: extra.workers,
                install: extra.install,
                ..Default::default()
            },
            plans: Default::default(),
            overlays: Default::default(),
            regions: None,
            checks: vec![],
        };
        let dispatch = Dispatch {
            code: plan.source.clone(),
            local: String::new(),
            evidence: ums_galaxy::frames::publish::Inputs {
                names: Default::default(),
                claims: None,
                slots: Default::default(),
                steps: Default::default(),
                regions: 0,
            },
            screens: Default::default(),
            declarations: vec![],
            guarded: false,
            callbacks: extra.callbacks,
        };
        let output = runtime.emit(&mut ast, Some(dispatch)).unwrap();
        assert!(output.script.contains("bool UMSW_Run7("));
        assert!(output.script.contains("bool UMSW_Run8("));
        assert_eq!(output.script.matches("UMSW_Call(uwSlot,").count(), 1);
        editor.libraries[0].triggers[0].0 = true;
        let plan = editor
            .plan(&mut ast, inputs(), code.into(), MAX_OWNERS)
            .unwrap();
        assert!(plan.detached.is_empty());
        assert!(plan.source.contains("TriggerAddEventMapInit("));
        assert_eq!(plan.workers.len(), 1);
        assert_eq!(plan.workers[0].5.as_deref(), Some("0.0"));
        editor.ids.insert(plan.bindings[0].1.clone());
        assert!(matches!(
            editor.plan(&mut ast, inputs(), code.into(), MAX_OWNERS),
            Err(Failure::InvalidPlan(_))
        ));
    }
}
