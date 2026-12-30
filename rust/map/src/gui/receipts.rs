//! Evidence belongs to the exact invocation that emitted a worker. Keep the
//! order in which the source was visited, even when owner IDs run backwards
//! for recursive calls. Library lowering may change the body, but it cannot
//! move a receipt to another handle or change the spill layout.
use super::{
    dispatch::Worker,
    runtime::{Dispatch, Runtime},
};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    frames::{
        allocation::Counts,
        control_slots::{Cell, Explicit, Steps},
        handoff::stage::Case,
        publish::Screen,
    },
    liveness::locals::Pair,
};

pub type Row = (u32, String, String, usize, Counts);
pub type Destinations = Vec<(usize, (String, bool))>;
#[derive(Clone)]
pub struct Receipt {
    pub owner: u32,
    pub handle: String,
    pub widths: Counts,
    pub fields: Vec<Pair>,
    pub targets: Destinations,
    pub profile: Option<String>,
    pub cases: Vec<Case>,
    pub explicit: Explicit,
    pub inferred: Vec<Cell>,
    pub steps: Steps,
    pub screen: Option<Screen>,
    pub overlay: Option<Pair>,
}

#[derive(Default)]
pub struct Family {
    pub primary: Vec<Row>,
    pub recursive: Vec<Row>,
    pub receipts: Vec<Receipt>,
}

impl Family {
    pub fn collect(workers: Vec<Worker>, allow_doodads: bool) -> Result<Self, String> {
        let mut result = Self::default();
        let mut owners = HashSet::new();
        let mut children = HashSet::new();
        for (owner, name, prefix, frame) in workers {
            let w = frame.worker;
            if !owners.insert(owner) {
                return Err(format!("duplicate worker receipt {owner}"));
            }
            if w.explicit.iter().any(|(slot, _, _)| *slot != owner) {
                return Err(format!("foreign control slot for worker {owner}"));
            }
            if !allow_doodads && w.sizes.iter().any(|(k, n)| k == "doodad" && *n > 0) {
                return Err("unresolved placed doodad".into());
            }
            let widths = w.sizes.clone();
            let handle = if let Some(mut prefix) = prefix {
                if !children.insert(name.clone()) {
                    return Err(format!("duplicate recursive callback {name}"));
                }
                prefix.push_str(&w.script);
                result
                    .recursive
                    .push((owner, name, prefix, w.count, w.sizes));
                format!("uwMap[{owner}]")
            } else {
                result
                    .primary
                    .push((owner, name.clone(), w.script, w.count, w.sizes));
                name
            };
            result.receipts.push(Receipt {
                owner,
                handle,
                widths,
                fields: w.fields,
                targets: w.targets,
                profile: w.profile,
                cases: w.cases,
                explicit: w.explicit,
                inferred: w.inferred,
                steps: w.steps,
                screen: frame.screen,
                overlay: frame.overlay,
            });
        }
        Ok(result)
    }
}

impl Runtime {
    /// Consume both editor and local callback evidence only after every
    /// receipt matches a unique final worker. Preserve overlay slot order.
    pub fn attach(
        &mut self,
        dispatch: &mut Dispatch,
        receipts: Vec<Receipt>,
    ) -> Result<(), String> {
        let workers: HashMap<_, _> = self.input.workers.iter().map(|w| (w.0, w)).collect();
        let mut seen = HashSet::new();
        for r in &receipts {
            let id = r.owner;
            let row = workers
                .get(&id)
                .ok_or_else(|| format!("missing worker for receipt {id}"))?;
            if !seen.insert(id)
                || row.1 != r.handle
                || !row
                    .4
                    .iter()
                    .map(|(k, n)| (k, *n as usize))
                    .eq(r.widths.iter().map(|(k, n)| (k, *n)))
            {
                return Err(format!("stale or duplicate worker receipt {id}"));
            }
        }
        for r in receipts {
            let id = r.owner;
            for (_, _, cell) in r.explicit {
                self.input
                    .bindings
                    .controls
                    .entry(cell)
                    .or_default()
                    .insert(id);
            }
            if !r.targets.is_empty() {
                self.plans.insert(id as usize, r.cases);
            }
            if let Some((recipe, slot)) = r.overlay {
                self.input.overlay_slots.push((id, slot));
                self.overlays.insert(id, recipe);
            }
            if let Some(screen) = r.screen {
                dispatch.screens.insert(id, screen);
            }
            dispatch.evidence.slots.insert(id, r.inferred);
            dispatch.evidence.steps.insert(id, r.steps);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_recovery::analysis::compile::{Compiled, ResultFrame};

    fn sample(owner: u32, child: bool) -> Worker {
        (
            owner,
            format!("fn{owner}"),
            child.then(String::new),
            ResultFrame {
                worker: Compiled {
                    script: "body".into(),
                    count: 1,
                    sizes: vec![("int".into(), 1)],
                    fields: vec![],
                    targets: vec![],
                    profile: None,
                    cases: vec![],
                    explicit: vec![(owner, "btn".into(), "uwDatacontrol1".into())],
                    inferred: vec![],
                    steps: Default::default(),
                },
                screen: None,
                overlay: None,
            },
        )
    }

    #[test]
    fn empty_prefix_is_a_child_and_receipts_follow_source_order() {
        let group = Family::collect(vec![sample(1024, true), sample(4, false)], true).unwrap();
        assert_eq!(group.primary[0].0, 4);
        assert_eq!(group.recursive[0].0, 1024);
        assert_eq!(group.recursive[0].2, "body");
        assert_eq!(group.receipts[0].handle, "uwMap[1024]");
        assert_eq!(group.receipts[1].handle, "fn4");
    }

    #[test]
    fn foreign_slot_and_owner_collisions_reject_the_whole_family() {
        let mut bad = sample(2, true);
        bad.3.worker.explicit[0].0 = 1;
        assert!(Family::collect(vec![sample(1, false), bad], true).is_err());
        assert!(Family::collect(vec![sample(1, false), sample(1, true)], true).is_err());
        let mut bad = sample(3, true);
        bad.1 = "fn2".into();
        assert!(Family::collect(vec![sample(2, true), bad], true).is_err());
        let mut bad = sample(4, true);
        bad.3.worker.sizes.push(("doodad".into(), 1));
        assert!(Family::collect(vec![sample(3, false), bad], false).is_err());
    }
}
