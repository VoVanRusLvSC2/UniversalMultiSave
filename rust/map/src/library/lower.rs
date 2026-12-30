//! Lower complete sets of eventless library starts and stops. All offsets are
//! measured in the original workers, so each caller needs a single AST even
//! when it dispatches several libraries.
use super::loops::{self, Call};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{
    effects::Effects,
    frames::{
        callback, entry::Catalog, models::Timed, registrations::patch, resume::MAX_WORKER_BYTES,
        MAX_OWNERS,
    },
    tokens,
};
use ums_recovery::{
    analysis::{
        compile::{Features, Frame, Source},
        Analysis,
    },
    Failure,
};

pub type Candidate = (String, String, String, usize, usize);
#[derive(Clone)]
pub enum Target {
    Dispatch(Candidate),
    Registered(super::startup::Bound),
}
pub type Candidates = BTreeMap<String, Target>;
pub type Caller = (u32, String);

/// Keep effect targets alongside a published continuation. A frame by itself
/// cannot prove that a later callback or a destroyed dialog can be replayed.
fn dependencies(body: &str) -> Result<Vec<String>, String> {
    let syntax = ums_galaxy::calls::Syntax::parse(body)?;
    let mut effects = std::collections::BTreeSet::new();
    for call in syntax.calls("") {
        let name = call.name.strip_prefix("UMSX_").unwrap_or(call.name);
        let effect = match name {
            "TriggerExecute" | "TriggerStop" | "TriggerEnable" | "TriggerIsEnabled" => "dispatch",
            "GameSetSpeedValue" | "GameSetSpeedLocked" => "game speed",
            "DialogDestroy" | "DialogControlDestroy" => "lifetime",
            "DialogControlSetVisible"
            | "DialogControlSetEnabled"
            | "libNtve_gf_SetDialogItemText"
            | "libNtve_gf_SetDialogItemColor"
            | "libNtve_gf_SetDialogItemDesaturationColor"
            | "libNtve_gf_SetDialogItemAcceptMouse" => "interface",
            "TimerGetElapsed" | "TimerGetRemaining" => "clock",
            _ => continue,
        };
        let Some((a, b)) = call.spans.first() else {
            continue;
        };
        let args = &syntax.items[call.index + 2..call.after - 1];
        let mut target = String::new();
        for token in args.iter().take_while(|t| t.start < *b) {
            if token.start < *a || token.kind == ums_galaxy::Kind::String {
                target = "<computed>".into();
                break;
            }
            target.push_str(token.text);
        }
        effects.insert(format!("{effect}: {name}({target})"));
    }
    Ok(effects.into_iter().collect())
}
type Use = (usize, usize);
#[derive(Default)]
pub struct Plan {
    calls: BTreeMap<String, Vec<Use>>,
    rejected: BTreeMap<String, String>,
}

impl Plan {
    pub fn discover(
        tree: &mut Analysis<'_>,
        code: &str,
        workers: &[Caller],
        plans: &Candidates,
    ) -> Result<Self, Failure> {
        let mut result = Self::default();
        let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
        for token in tokens(code) {
            let t = token.map_err(|e| Failure::InvalidPlan(e.to_string()))?;
            if matches!(plans.get(t.text), Some(Target::Dispatch(_))) {
                result
                    .rejected
                    .insert(t.text.into(), "possible remaining native caller".into());
            }
        }
        for (i, (_, body)) in workers.iter().enumerate() {
            let handles = plans
                .keys()
                .filter(|h| {
                    matches!(plans[*h], Target::Dispatch(_))
                        && !result.rejected.contains_key(*h)
                        && body.contains(h.as_str())
                })
                .collect::<Vec<_>>();
            if handles.is_empty() {
                continue;
            }
            let rows: Option<Vec<Call>> = tree.dispatch_calls(body)?;
            for handle in handles {
                let sites = rows
                    .as_ref()
                    .ok_or_else(|| "unparsed caller".to_owned())
                    .and_then(|rows| loops::dispatch(body, rows, handle));
                match sites {
                    Err(reason) => {
                        result.rejected.insert(handle.clone(), reason);
                    }
                    Ok(sites) => {
                        for (pos, callee) in sites {
                            let count = counts.entry(handle).or_default();
                            if callee == "TriggerExecute" {
                                count.0 += 1
                            } else {
                                count.1 += 1
                            }
                            result
                                .calls
                                .entry(handle.clone())
                                .or_default()
                                .push((i, pos));
                        }
                    }
                }
            }
        }
        for (h, candidate) in plans {
            let Target::Dispatch((_, _, _, starts, stops)) = candidate else {
                continue;
            };
            if counts.get(h.as_str()) != Some(&(*starts, *stops)) {
                result
                    .rejected
                    .entry(h.clone())
                    .or_insert_with(|| "not all starts and stops were lowered".into());
            }
        }
        Ok(result)
    }
}

pub struct Compiler<'a> {
    pub source: &'a Source,
    pub effects: &'a Effects,
    pub events: &'a Catalog,
    pub timed: Timed,
}

#[derive(Default)]
pub struct Output {
    pub edits: Vec<Caller>,
    pub workers: Vec<crate::gui::receipts::Row>,
    pub owners: Vec<(String, u32)>,
    pub declarations: Vec<String>,
    pub install: Vec<String>,
    pub callbacks: Vec<String>,
    pub notes: Vec<String>,
}

impl Compiler<'_> {
    fn worker(
        &self,
        ast: &mut Analysis<'_>,
        owner: u32,
        plan: &Target,
    ) -> Result<crate::gui::receipts::Row, Failure> {
        let body = match plan {
            Target::Registered(bound) => bound.body.clone(),
            Target::Dispatch((kind, args, body, _, _)) => {
                let (_, body, checks) =
                    callback::lower(kind, args, body, false, None, &Default::default())
                        .map_err(Failure::InvalidPlan)?;
                if !checks.is_empty() {
                    return Err(Failure::InvalidPlan(
                        "callback condition requires the original thread".into(),
                    ));
                }
                body
            }
        };
        let handle = format!("uwMap[{owner}]");
        let frame = Frame {
            name: &handle,
            owner,
            source: self.source,
            body: &body,
            effects: self.effects,
            catalog: self.events,
            registry: None,
            readers: None,
            shapes: Default::default(),
            controls: Default::default(),
            bind: false,
            staging: false,
            film: false,
            timed: self.timed.clone(),
        };
        let w = ast.invocation(frame, Features::default())?.worker;
        if w.count == 0
            || w.sizes.iter().any(|(k, _)| {
                !matches!(k.as_str(), "int" | "fixed" | "bool" | "string")
                    && !(matches!(plan, Target::Registered(_))
                        && matches!(
                            k.as_str(),
                            "text"
                                | "point"
                                | "color"
                                | "playergroup"
                                | "player"
                                | "control"
                                | "unit"
                        ))
            })
        {
            return Err(Failure::InvalidPlan(format!(
                "callback has {} sites and nonportable frame layout {:?}",
                w.count, w.sizes
            )));
        }
        if w.script.contains("UMSW_Call(") || w.script.len() > MAX_WORKER_BYTES {
            return Err(Failure::InvalidPlan(
                "unsupported nested execution or worker size".into(),
            ));
        }
        Ok((owner, handle, w.script, w.count, w.sizes))
    }

    pub fn lower(
        &self,
        ast: &mut Analysis<'_>,
        workers: &[Caller],
        first: u32,
        plans: Candidates,
        mut proof: Plan,
    ) -> Result<Output, Failure> {
        let mut output = Output::default();
        let mut next = first.max(
            workers
                .iter()
                .map(|w| w.0)
                .max()
                .unwrap_or(0)
                .saturating_add(1),
        );
        let mut changes = BTreeMap::<usize, Vec<_>>::new();
        let mut retained = HashSet::new();
        for (handle, plan) in plans {
            let attempt = if next > MAX_OWNERS {
                Err(Failure::InvalidPlan("no worker IDs left".into()))
            } else if matches!(plan, Target::Dispatch(_)) && retained.contains(&handle) {
                Err(Failure::InvalidPlan(
                    "handle escapes direct dispatch".into(),
                ))
            } else if let Some(reason) = proof.rejected.remove(&handle) {
                Err(Failure::InvalidPlan(reason))
            } else {
                self.worker(ast, next, &plan)
            };
            let row = match attempt {
                Ok(row) => row,
                Err(Failure::InvalidPlan(reason)) => {
                    output
                        .notes
                        .push(format!("LibraryDispatchDeferred\t{handle}\t{reason}"));
                    continue;
                }
                Err(other) => return Err(other),
            };
            for token in tokens(&row.2) {
                let t = token.map_err(|e| Failure::InvalidPlan(e.to_string()))?;
                if t.kind == ums_galaxy::Kind::Name {
                    retained.insert(t.text.to_owned());
                }
            }
            let effects = dependencies(&row.2).map_err(Failure::InvalidPlan)?;
            if !effects.is_empty() {
                output.notes.push(format!(
                    "LibraryEffects\ttrigger\t{handle}\t{}",
                    effects.join(", ")
                ));
            }
            let (_, _, _, starts, stops) = match &plan {
                Target::Registered(bound) => {
                    bound.emit(&mut output, &handle, next, row.3);
                    output.workers.push(row);
                    output.owners.push((handle, next));
                    next += 1;
                    continue;
                }
                Target::Dispatch(direct) => direct,
            };
            let alias = format!("UMSW_Library{next}()");
            for (i, pos) in proof.calls.remove(&handle).unwrap_or_default() {
                changes.entry(i).or_default().push((
                    pos,
                    pos + handle.chars().count(),
                    alias.clone(),
                ));
            }
            output.declarations.push(format!("trigger {alias};"));
            output.install.push(format!("    {alias};"));
            output.callbacks.push(
                include_str!("../../../../src/ums_scenario/galaxy/LibraryWorker.galaxy")
                    .replace("\r\n", "\n")
                    .replace("@owner", &next.to_string())
                    .replace("@source", &handle),
            );
            let widths = row
                .4
                .iter()
                .map(|(k, n)| format!("'{k}': {n}"))
                .collect::<Vec<_>>()
                .join(", ");
            output.notes.push(format!(
                "LibraryDispatch\t{}\t{handle}\towner {next}, {} starts, {} stops, {{{widths}}}",
                row.3, starts, stops
            ));
            output.workers.push(row);
            output.owners.push((handle, next));
            next += 1;
        }
        for (i, edits) in changes {
            output.edits.push((
                workers[i].0,
                patch(&workers[i].1, edits).map_err(Failure::InvalidPlan)?,
            ));
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reported_effects_preserve_distinct_targets_and_ignore_trivia() {
        let body = r#"
        // TriggerExecute(wrong,true,false);
        TriggerExecute(right,true,false);
        TriggerExecute(right,true,false);
        GameSetSpeedLocked(true);
        UMSX_libNtve_gf_SetDialogItemDesaturationColor(button,c,players);
        UMSX_DialogDestroy(panel[index]);
        libNtve_gf_SetDialogItemText(view.label,IntToText(n),PlayerGroupAll());
        "#;
        assert_eq!(
            super::dependencies(body).unwrap(),
            [
                "dispatch: TriggerExecute(right)",
                "game speed: GameSetSpeedLocked(true)",
                "interface: libNtve_gf_SetDialogItemDesaturationColor(button)",
                "interface: libNtve_gf_SetDialogItemText(view.label)",
                "lifetime: DialogDestroy(panel[index])"
            ]
        );
    }
    use super::*;
    use ums_recovery::query::{Cache, Policy, Session};
    #[test]
    fn one_tree_per_caller_and_no_id_holes_after_failed_lowering() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut project = Session::new(api.bundle("project").unwrap(), false);
        let mut tree = Analysis {
            frontend: &api,
            worker: &mut project,
            cache: &cache,
            policy: Policy::Memory,
        };
        let mut worker = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut worker,
            cache: &cache,
            policy: Policy::Memory,
        };
        let callers=vec![(5,"// 🌙\nvoid Go(){ TriggerExecute(a,true,false); TriggerExecute(b,true,false); TriggerStop(b); }".into())];
        let candidate = (
            "bool".to_string(),
            "bool testConds,bool runActions".to_string(),
            "if (!runActions) {return true;} Wait(1.0,c_timeGame); Reward(); return true;".into(),
            1,
            1,
        );
        let plans = Candidates::from([
            ("a".into(), Target::Dispatch(candidate.clone())),
            ("b".into(), Target::Dispatch(candidate)),
        ]);
        let proof = Plan::discover(&mut tree, "", &callers, &plans).unwrap();
        assert_eq!(proof.rejected.len(), 1);
        assert!(proof.rejected.contains_key("a"));
        let effects = Effects::catalog();
        let events = Catalog::from_json(
            &std::fs::read_to_string(root.join("catalog/signatures.json")).unwrap(),
        )
        .unwrap();
        let source = Source::new(callers[0].1.clone());
        let compiler = Compiler {
            source: &source,
            effects: &effects,
            events: &events,
            timed: Default::default(),
        };
        let result = compiler.lower(&mut ast, &callers, 1, plans, proof).unwrap();
        assert_eq!(result.owners, [("b".into(), 6)], "{:?}", result.notes);
        assert_eq!(result.edits.len(), 1);
        assert!(result.edits[0].1.contains("TriggerExecute(a,true,false)"));
        assert_eq!(result.edits[0].1.matches("UMSW_Library6()").count(), 2);
    }
}
