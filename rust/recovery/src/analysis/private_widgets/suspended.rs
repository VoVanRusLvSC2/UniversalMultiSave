//! A constructor group is one non-yielding prefix. Never replay the timer,
//! dispatch or the final destruction in the original handler. A child in a
//! separate callback is a separate claim, present only if the save saw it.
use super::{Builders, Failure, Fragment, Recipe, Scope, Syntax};
use crate::analysis::widget_rows::Subscriptions;
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::{
    inventory::widget_sites::diagnostics::Site,
    transfer::registry::{layout::declaration, subscriptions::Origin},
};

type Cell = (String, usize, String, Vec<String>);
pub(super) type Panel = (String, String, String, Vec<Cell>);
pub type Cells = BTreeMap<String, Origin>;
pub(super) struct Group {
    pub recipes: Vec<Recipe>,
    pub later: Vec<Site>,
    pub cells: Cells,
}

pub(super) struct Proof<'a> {
    pub scope: &'a Scope,
    pub syntax: &'a Syntax,
    pub subscriptions: &'a Subscriptions,
    pub retirements: Vec<(String, String, usize, String)>,
    pub explicit: Vec<Site>,
}

impl Proof<'_> {
    pub fn bind(
        &self,
        (owner, callback, body, rows): Panel,
        active: &[Recipe],
        project: &mut impl FnMut(Fragment, &str) -> Result<Option<String>, Failure>,
    ) -> Result<Option<Group>, Failure> {
        let retirements: Vec<_> = self.retirements.iter().filter(|r| r.0 == owner).collect();
        let [retirement] = retirements.as_slice() else {
            return Ok(None);
        };
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        let array = declaration(&first.0);
        if retirement.1 != "DialogDestroy"
            || retirement.3 != callback
            || self.scope.counts.get(&owner) != Some(&1)
            || self.scope.counts.get(&array) != Some(&rows.len())
            || !self.subscriptions.windows.contains_key(&owner)
            || self.subscriptions.bindings.contains_key(&array)
            || active.iter().any(|r| r.name == owner || r.name == array)
        {
            return Ok(None);
        }
        let Some((kind, effects, _)) = self.subscriptions.origins.get(&array) else {
            return Ok(None);
        };
        if kind != "c_triggerControlTypeImage" {
            return Ok(None);
        }
        // A setter on one index is not evidence that siblings inherited it.
        // Recovery permits only named fades outside each cell's initializer.
        const FADE: &str = "DialogControlFadeTransparency";
        let seen: HashSet<_> = rows.iter().flat_map(|r| &r.3).collect();
        if effects.iter().any(|op| op != FADE && !seen.contains(op)) {
            return Ok(None);
        }
        let mut builders = Builders::default();
        let mut cells = Cells::new();
        let mut members = vec![];
        for (slot, pos, code, initial) in rows {
            let mut writes = initial.clone();
            if effects.iter().any(|op| op == FADE) {
                writes.push(FADE.into());
            }
            if declaration(&slot) != array
                || pos >= retirement.2
                || !self
                    .syntax
                    .registrations
                    .iter()
                    .any(|r| r.0 == array && r.1 == "Control" && r.2 == pos)
                || !initial.iter().all(|op| effects.contains(op))
                || cells
                    .insert(slot.clone(), (kind.clone(), writes, initial))
                    .is_some()
            {
                return Ok(None);
            }
            members.push(slot.clone());
            builders.controls.insert(slot, (owner.clone(), code));
        }
        builders.windows.insert(owner.clone(), body);
        builders.registered.push((owner.clone(), members));
        let group = builders.bind(self.scope, project)?;
        // The parent and *all* literal repairs must compile together.
        if group.recipes.len() != 2 {
            return Ok(None);
        }
        let later: Vec<_> = self
            .explicit
            .iter()
            .filter(|r| r.0 == owner)
            .cloned()
            .collect();
        if later.len() > 1
            || later.iter().any(|r| {
                self.scope.counts.get(&r.1) != Some(&1)
                    || self.subscriptions.bindings.contains_key(&r.1)
                    || !self
                        .subscriptions
                        .origins
                        .get(&r.1)
                        .is_some_and(|o| o.0 == "c_triggerControlTypeImage")
                    || !self
                        .syntax
                        .owners
                        .iter()
                        .any(|s| s.0 == r.1 && s.1 == "Control" && s.2 == owner)
            })
        {
            return Ok(None);
        }
        Ok(Some(Group {
            recipes: group.recipes,
            later,
            cells,
        }))
    }
}
