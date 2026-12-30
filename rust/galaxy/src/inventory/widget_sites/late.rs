//! Attach repairs that can only run after the parent's initial constructor.
//! These children are absent before their first publication. Replaying a
//! parent must never create a control from a later event or a later wait.
pub mod indexed;

use super::{
    builders::{fragment, single, Loop, Scope},
    diagnostics::Site,
    dimensions::Dimensions,
    fragment::Fragment,
    Names, Publication,
};
use crate::{
    inventory::factories::{Body, Cell, Recipe},
    transfer::registry::layout::declaration,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Late {
    pub registrations: Vec<Publication>,
    pub explicit: Vec<Site>,
    pub delayed: Vec<Site>,
    pub detached: Vec<Loop>,
    pub repeated: Names,
    pub eligible: Names,
    pub fields: Names,
    pub hosts: HashMap<String, Vec<String>>,
    pub repairs: Names,
    pub dimensions: Dimensions,
}
#[derive(Default)]
pub struct Additions {
    pub controls: Vec<Recipe>,
    pub loops: Vec<Loop>,
    pub members: Vec<(String, String)>,
}
impl Late {
    pub fn bind<E>(
        mut self,
        scope: &Scope,
        mut project: impl FnMut(Fragment, &str) -> Result<Option<String>, E>,
    ) -> Result<Additions, E> {
        let mut out = Additions::default();
        let mut writers = HashMap::<String, HashSet<usize>>::new();
        for (field, kind, pos) in &self.registrations {
            if kind == "Control" {
                writers.entry(field.clone()).or_default().insert(*pos);
            }
        }
        let mut groups = HashMap::<_, HashSet<usize>>::new();
        let mut order = vec![];
        for (owner, key, pos, source) in self.explicit {
            if !self.repeated.contains(&owner)
                || !self.eligible.contains(&key)
                || self.fields.contains(&key)
                || !scope
                    .observed
                    .get(&key)
                    .is_some_and(|kind| kind == "Control")
            {
                continue;
            }
            let group = (owner, key, source);
            if !groups.contains_key(&group) {
                order.push(group.clone());
            }
            groups.entry(group).or_default().insert(pos);
        }
        for group in order {
            let (owner, key, source) = &group;
            if !self.fields.contains(owner)
                || writers.get(key) != groups.get(&group)
                || self.fields.contains(key)
            {
                continue;
            }
            if let Some(code) = project(fragment(vec![key.clone()], false), source)? {
                self.fields.insert(key.clone());
                out.members.push((owner.clone(), key.clone()));
                out.controls.push(single(key, owner, code, vec![]));
            }
        }
        let slots: HashMap<_, _> = scope
            .slots
            .iter()
            .map(|(key, cells)| (key, cells))
            .collect();
        let mut order = vec![];
        let mut sites = HashMap::<_, Vec<(String, String)>>::new();
        let mut claimed = HashMap::<String, HashSet<usize>>::new();
        let mut conflict = Names::new();
        for (owner, target, pos, recipe) in self.delayed {
            let name = declaration(&target);
            let Some(dims) = self.dimensions.get(&name) else {
                continue;
            };
            if !self.hosts.contains_key(&owner)
                || self.fields.contains(&name)
                || !scope.observed.get(&name).is_some_and(|k| k == "Control")
                || !writers.get(&name).is_some_and(|rows| rows.contains(&pos))
            {
                continue;
            }
            if (target == name && !dims.is_empty())
                || (target != name && !slots.get(&name).is_some_and(|s| s.contains_key(&target)))
            {
                continue;
            }
            if !claimed.entry(name.clone()).or_default().insert(pos) {
                conflict.insert(name.clone());
            }
            let group = (owner, name);
            if !sites.contains_key(&group) {
                order.push(group.clone());
            }
            sites.entry(group).or_default().push((target, recipe));
        }
        'owners: for group in order {
            let entries = sites.remove(&group).unwrap();
            let (owner, name) = group;
            let targets = entries.iter().map(|row| &row.0).collect::<HashSet<_>>();
            let indexed = slots.contains_key(&name);
            if conflict.contains(&name)
                || targets.len() != entries.len()
                || scope.counts.get(&name) != Some(&entries.len())
                || slots.get(&name).is_some_and(|cells| {
                    cells.len() != entries.len() || cells.keys().any(|key| !targets.contains(key))
                })
                || self.fields.contains(&name)
                || self.hosts[&owner].contains(&name)
            {
                continue;
            }
            let mut cells = vec![];
            for (target, recipe) in entries {
                let Some(source) = project(fragment(vec![name.clone()], indexed), &recipe)? else {
                    continue 'owners;
                };
                cells.push(Cell {
                    target,
                    source,
                    window: None,
                });
            }
            let body = if indexed {
                Body::Indexed(cells)
            } else {
                Body::Single(cells.remove(0).source)
            };
            self.fields.insert(name.clone());
            out.members.push((owner.clone(), name.clone()));
            out.controls.push(Recipe {
                name,
                owner,
                body,
                members: vec![],
            });
        }
        for (field, owner, lo, hi, code) in self.detached {
            let Some([size]) = self.dimensions.get(&field).map(Vec::as_slice) else {
                continue;
            };
            if scope.borrowed.contains(&field)
                || !scope.observed.get(&field).is_some_and(|k| k == "Control")
                || scope.counts.get(&field) != Some(&1)
                || self.fields.contains(&field)
                || self.repairs.contains(&field)
                || !self
                    .hosts
                    .get(&owner)
                    .is_some_and(|roster| !roster.contains(&field))
                || lo < 0
                || lo >= hi
                || hi as usize > *size
            {
                continue;
            }
            let query = Fragment {
                required: vec![field.clone()],
                bounded: true,
                ..Default::default()
            };
            if let Some(text) = project(query, &code)? {
                self.repairs.insert(field.clone());
                out.members.push((owner.clone(), field.clone()));
                out.loops.push((field, owner, lo, hi, text));
            }
        }
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_cell_needs_an_exact_writer_and_full_coverage() {
        let mut scope = Scope::default();
        scope.observed.insert("c[]".into(), "Control".into());
        scope.slots.push((
            "c[]".into(),
            [("c[0]".into(), 1), ("c[1]".into(), 1)]
                .into_iter()
                .collect(),
        ));
        scope.counts.insert("c[]".into(), 2);
        let sample = |second| {
            let mut data = Late::default();
            data.hosts.insert("d".into(), vec![]);
            data.dimensions.insert("c[]".into(), vec![2]);
            for i in 0..2 {
                data.registrations
                    .push(("c[]".into(), "Control".into(), 10 + i));
                data.delayed.push((
                    "d".into(),
                    format!("c[{i}]"),
                    if i == 0 { 10 } else { second },
                    "make".into(),
                ));
            }
            data.bind(&scope, |_, s| Ok::<_, ()>(Some(s.into())))
                .unwrap()
        };
        assert_eq!(sample(11).controls.len(), 1);
        assert!(sample(12).members.is_empty());
        assert!(sample(10).members.is_empty());
    }
}
