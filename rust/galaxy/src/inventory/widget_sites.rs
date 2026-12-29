//! Widget registrations and generation claims for a single Recovery tree.
//! Positions are Unicode scalar offsets and are never shared across files.
pub mod builders;
pub mod diagnostics;
pub mod dimensions;
pub mod fragment;
pub mod journals;
pub mod late;
pub mod layers;
pub mod lifetime;
pub mod panels;
pub mod projection;
pub mod rewrite;
pub mod slots;

use crate::{
    keys::binding_key,
    transfer::{Names, Routes},
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Publication = (String, String, usize);
pub type Owner = (String, String, String);
pub type Coordinates = (String, Option<Vec<String>>, usize);
pub type Borrow = ((String, String), Vec<String>, Vec<String>);
pub type Claims = BTreeMap<usize, (usize, String)>;
pub type Sites = BTreeMap<usize, String>;
pub type Writers = HashMap<String, Vec<(String, usize)>>;

pub fn address(name: &str, kind: &str, axes: &[String]) -> String {
    let mut path = name.to_owned();
    for i in 0..axes.len() {
        path = path.replacen("[]", &format!("[i{i}]"), 1);
    }
    let mut key = format!("\"{}\"", binding_key(&path, kind));
    for axis in axes {
        key += &format!("+\"_\"+IntToString({axis})");
    }
    key
}
fn prefix(name: &str, kind: &str, axes: &[String]) -> String {
    format!(
        "UMSL47_Claim({},{},",
        address(name, kind, axes),
        kind == "Control"
    )
}
fn getter(kind: &str) -> &'static str {
    if kind == "Control" {
        "DialogControlLastCreated"
    } else {
        "DialogLastCreated"
    }
}
fn root(name: &str) -> &str {
    name.split(['.', '[']).next().unwrap_or(name)
}
fn escapes(name: &str, others: &[String]) -> bool {
    others.iter().any(|text| text.contains(name))
}

#[derive(Default)]
pub struct Syntax {
    pub registrations: Vec<Publication>,
    pub direct: Vec<Publication>,
    pub factories: Vec<(String, usize)>,
    pub owners: Vec<Owner>,
    pub invalid: Names,
    pub whole: Names,
    pub globals: Names,
    pub ends: HashMap<usize, usize>,
    pub getters: HashMap<usize, String>,
    pub literals: Vec<Publication>,
    pub axes: Vec<Coordinates>,
    pub borrowed: Vec<Borrow>,
    pub borrowed_only: Names,
    pub slots: Vec<Coordinates>,
}
#[derive(Default)]
pub struct Observation {
    pub fields: Vec<(String, String)>,
    pub sites: Sites,
    pub factories: HashSet<usize>,
    pub direct: Names,
    pub available: Routes,
}
#[derive(Default)]
pub struct State {
    pub observed: Routes,
    pub guarded: Routes,
    pub recipes: Names,
    pub scalars: Names,
    pub borrowed: Names,
    pub claimed: Names,
    pub locals: HashMap<String, Names>,
    pub cells: Names,
}
#[derive(Default)]
pub struct Assignments {
    pub claims: Claims,
    pub sites: Sites,
    pub branches: Sites,
    pub counts: BTreeMap<String, usize>,
    pub added: Names,
    // Use the first source site for deterministic publication across processes.
    pub isolated: Sites,
}

impl Syntax {
    pub fn writers(&self) -> Writers {
        let mut writers = Writers::new();
        for (name, kind, pos) in self.direct.iter().chain(&self.registrations) {
            writers
                .entry(name.clone())
                .or_default()
                .push((kind.clone(), *pos));
        }
        writers
    }
    pub fn observe(&self, guarded: &Routes) -> Observation {
        let mut obs = Observation::default();
        obs.direct
            .extend(self.direct.iter().map(|(field, _, _)| field.clone()));
        let mut kinds: HashMap<&String, HashSet<&String>> = HashMap::new();
        for (field, kind, _) in self.registrations.iter().chain(&self.direct) {
            if !field.contains('?') && !self.invalid.contains(field) {
                kinds.entry(field).or_default().insert(kind);
            }
        }
        for (field, kind, start) in self.registrations.iter().chain(&self.direct) {
            if !kinds.get(field).is_some_and(|s| s.len() == 1) {
                continue;
            }
            if !obs.direct.contains(field) {
                obs.available.insert(field.clone(), kind.clone());
            }
            if guarded.contains_key(field) && kind != "Dialog" {
                continue;
            }
            obs.fields.push((field.clone(), kind.clone()));
            obs.sites.insert(*start, getter(kind).into());
        }
        for (field, end) in &self.factories {
            if field.contains('?')
                || self.invalid.contains(field)
                || guarded.contains_key(field)
                || kinds
                    .get(field)
                    .is_some_and(|s| s.iter().any(|k| k.as_str() != "Control"))
            {
                continue;
            }
            obs.fields.push((field.clone(), "Control".into()));
            obs.factories.insert(*end);
        }
        obs
    }
    pub fn stamps(&self, fields: &Names, indexed: &Names) -> Result<Claims, String> {
        let cells: HashMap<_, _> = self
            .literals
            .iter()
            .filter(|(name, _, _)| indexed.contains(name))
            .map(|(name, slot, pos)| {
                (
                    *pos,
                    format!("{}[{slot}]", name.strip_suffix("[]").unwrap_or(name)),
                )
            })
            .collect();
        let mut edits = Claims::new();
        for (name, kind, start) in &self.registrations {
            let field = if let Some(cell) = cells.get(start) {
                cell
            } else if fields.contains(name) && !name.contains('[') {
                name
            } else {
                continue;
            };
            if self.getters.get(start).map(String::as_str) != Some(getter(kind)) {
                return Err(format!("Missing {kind} getter for {field} at {start}"));
            }
            edits.insert(*start, (self.ends[start], prefix(field, kind, &[])));
        }
        Ok(edits)
    }
    pub fn cells(
        &self,
        indexed: &HashMap<String, Names>,
        state: &State,
        claims: &Claims,
    ) -> Result<(Names, Vec<String>), String> {
        let mut counts = BTreeMap::new();
        for (name, slot, start) in &self.literals {
            let Some(cells) = indexed.get(name) else {
                continue;
            };
            if !state
                .observed
                .get(name)
                .is_some_and(|kind| kind == "Dialog")
            {
                continue;
            }
            let key = format!("{}[{slot}]", name.strip_suffix("[]").unwrap_or(name));
            if cells.contains(&key) {
                continue;
            }
            if !claims.contains_key(start) {
                return Err(format!("Missing indexed window stamp for {key}"));
            }
            *counts.entry(key).or_insert(0usize) += 1;
        }
        let mut notes: Vec<_> = counts
            .iter()
            .map(|(key, n)| format!("ObservedCell48\tDialog\t{key}\t{n}"))
            .collect();
        let mut repeated = BTreeMap::new();
        for (name, kind, _) in &self.registrations {
            if state.scalars.contains(name) && !indexed.contains_key(name) && !name.contains('[') {
                *repeated.entry((name, kind)).or_insert(0usize) += 1;
            }
        }
        for ((key, kind), n) in repeated {
            if n > 1 {
                notes.push(format!("RepeatedClaims48\t{kind}\t{key}\t{n}"));
            }
        }
        Ok((counts.into_keys().collect(), notes))
    }
    /// A worker parameter may borrow from several unrelated fields. Commit
    /// its slot claims only when every publication in the set is replayable.
    pub fn borrow(
        &self,
        state: &mut State,
        others: &[String],
        claims: &mut Claims,
        preview: bool,
    ) -> Names {
        let mut slots: HashMap<&String, Vec<_>> = HashMap::new();
        for (name, axes, start) in &self.slots {
            slots.entry(name).or_default().push((axes, *start));
        }
        let direct: HashSet<_> = self.direct.iter().map(|r| &r.0).collect();
        let mut eligible = Names::new();
        'worker: for ((callback, local), fields, private) in &self.borrowed {
            if fields.is_empty() || private.iter().any(|n| escapes(n, others)) {
                continue;
            }
            let mut pending = Claims::new();
            for name in fields {
                if escapes(root(name), others)
                    || direct.contains(name)
                    || state.guarded.contains_key(name)
                    || state.scalars.contains(name)
                    || state.observed.get(name).map(String::as_str) != Some("Control")
                {
                    continue 'worker;
                }
                let Some(entries) = slots.get(name) else {
                    continue 'worker;
                };
                if state.recipes.contains(name) || state.borrowed.contains(name) {
                    continue;
                }
                for &(axes, start) in entries {
                    let Some(indices) = axes else {
                        continue 'worker;
                    };
                    if indices.is_empty()
                        || indices.len() != name.matches("[]").count()
                        || claims.contains_key(&start)
                        || self.getters.get(&start).map(String::as_str) != Some(getter("Control"))
                    {
                        continue 'worker;
                    }
                    pending.insert(start, (self.ends[&start], prefix(name, "Control", indices)));
                }
            }
            if preview {
                eligible.extend(fields.iter().cloned());
                continue;
            }
            claims.extend(pending);
            state.borrowed.extend(fields.iter().cloned());
            state
                .locals
                .entry(callback.clone())
                .or_default()
                .insert(local.clone());
        }
        eligible.retain(|n| self.borrowed_only.contains(n));
        eligible
    }

    pub fn assign(
        &self,
        state: &mut State,
        others: &[String],
        mut out: Assignments,
    ) -> Assignments {
        let groups = self.writers();
        let mut branches: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (name, end) in &self.factories {
            branches.entry(name).or_default().push(*end);
        }
        for (&name, ends) in &branches {
            if !self.globals.contains(name)
                || groups.contains_key(name)
                || escapes(name, others)
                || !state.observed.get(name).is_some_and(|k| k == "Control")
                || state.guarded.contains_key(name)
                || self.invalid.contains(name)
            {
                continue;
            }
            let stamp = format!(
                " {}UMSL47_DialogControlLastCreated());",
                prefix(name, "Control", &[])
            );
            out.counts.insert(name.into(), ends.len());
            for end in ends {
                out.branches.insert(*end, stamp.clone());
            }
        }
        let direct: HashSet<_> = self.direct.iter().map(|r| r.2).collect();
        let coords: HashMap<_, _> = self
            .axes
            .iter()
            .map(|(n, a, s)| ((n, *s), a.as_deref().unwrap_or_default()))
            .collect();
        let mut owners: HashMap<&String, Vec<&String>> = HashMap::new();
        for (field, kind, owner) in &self.owners {
            if kind == "Control" {
                owners.entry(field).or_default().push(owner);
            }
        }
        'field: for (field, writers) in &groups {
            if branches.contains_key(field.as_str())
                || state.recipes.contains(field)
                || state.scalars.contains(field)
                || state.borrowed.contains(field)
                || self.invalid.contains(field)
                || (field.contains('.') && self.whole.contains(root(field)))
                || escapes(root(field), others)
            {
                continue;
            }
            let isolated = state.guarded.contains_key(field);
            let expected = if let Some(parent) = state.guarded.get(field) {
                if parent == field
                    || state.observed.get(parent).map(String::as_str) != Some("Dialog")
                    || self.invalid.contains(parent)
                    || !owners.get(field).is_some_and(|list| {
                        list.len() == writers.len() && list.iter().all(|p| *p == parent)
                    })
                    || writers.iter().any(|(_, pos)| direct.contains(pos))
                {
                    continue;
                }
                "Control"
            } else if let Some(kind) = state.observed.get(field) {
                kind.as_str()
            } else {
                continue;
            };
            let mut pending = Claims::new();
            for (kind, pos) in writers {
                if expected != kind
                    || out.claims.contains_key(pos)
                    || (!isolated && !out.sites.contains_key(pos) && !direct.contains(pos))
                {
                    continue 'field;
                }
                let axes = coords.get(&(field, *pos)).copied().unwrap_or_default();
                if axes.len() != field.matches("[]").count() {
                    continue 'field;
                }
                // A direct constructor can change a subscript before the
                // assignment. Only literal axes are safe in that case.
                if direct.contains(pos)
                    && axes
                        .iter()
                        .any(|n| n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()))
                {
                    continue 'field;
                }
                let Some(&end) = self.ends.get(pos) else {
                    continue 'field;
                };
                pending.insert(*pos, (end, prefix(field, kind, axes)));
            }
            if isolated {
                for start in pending.keys() {
                    out.sites.insert(*start, getter("Control").into());
                }
                if let Some(first) = pending.keys().next() {
                    out.isolated.insert(*first, field.clone());
                }
            }
            out.claims.extend(pending);
            out.added.insert(field.clone());
        }
        state.claimed.extend(out.added.iter().cloned());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guarded_children_follow_first_claim_not_hash_or_identifier_order() {
        let mut syntax = Syntax::default();
        let mut state = State::default();
        state.observed.insert("window".into(), "Dialog".into());
        for (field, pos) in [("alpha", 80), ("zeta", 11), ("zeta", 42)] {
            syntax
                .registrations
                .push((field.into(), "Control".into(), pos));
            syntax
                .owners
                .push((field.into(), "Control".into(), "window".into()));
            syntax.ends.insert(pos, pos + 2);
            state.guarded.insert(field.into(), "window".into());
        }
        let result = syntax.assign(&mut state, &[], Assignments::default());
        assert_eq!(
            result.isolated.into_iter().collect::<Vec<_>>(),
            vec![(11, "zeta".into()), (80, "alpha".into())]
        );
        assert_eq!(result.claims.len(), 3);
    }
}
