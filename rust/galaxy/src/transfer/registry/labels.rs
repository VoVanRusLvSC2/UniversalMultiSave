//! An immediate label replacement can keep a single logical field across
//! callbacks. Both the planner and archive reader require a unique registration
//! for every publication. Packed verification additionally checks emitted code.
use super::Registry;
use crate::transfer::{projection::Effects, Names, Routes};
use std::collections::{HashMap, HashSet};

pub struct Sequence {
    pub field: String,
    pub parent: String,
    pub steps: Vec<(String, String)>,
    pub indices: Vec<usize>,
    pub helpers: Vec<String>,
}

pub struct Bindings<'a>(HashMap<(&'a str, &'a str), usize>);
impl<'a> Bindings<'a> {
    pub fn from_rows(rows: &'a [String]) -> Result<Self, String> {
        let mut table = HashMap::new();
        for row in rows {
            let Some(record) = row.strip_prefix("Supported\ttrigger\t") else {
                continue;
            };
            let (path, reason) = record
                .split_once('\t')
                .ok_or("Malformed trigger evidence")?;
            *table
                .entry((path, reason.split('.').next().unwrap()))
                .or_default() += 1;
        }
        Ok(Self(table))
    }
    pub fn single(&self, callback: &str, id: &str) -> bool {
        let detail = format!("Single startup binding {callback}, TriggerAddEventPlayerPropChange");
        self.0.get(&(id, detail.as_str())) == Some(&1)
    }
}

#[derive(Default)]
pub struct Candidates {
    pub families: Vec<Sequence>,
    pub effects: Vec<(String, Effects)>,
}
impl Candidates {
    pub fn resolve(
        &self,
        registry: &Registry,
        owners: &Routes,
        builders: &Names,
        outside: &Names,
        rows: &[String],
    ) -> Result<Vec<(String, String)>, String> {
        let bindings = Bindings::from_rows(rows)?;
        let mut effects = HashMap::new();
        let mut duplicate = HashSet::new();
        for (field, summary) in &self.effects {
            if effects.insert(field, summary).is_some() {
                duplicate.insert(field);
            }
        }
        let mut seen = HashSet::new();
        for family in &self.families {
            if !seen.insert(&family.field) {
                duplicate.insert(&family.field);
            }
        }
        let mut claims = vec![];
        for Sequence {
            field,
            parent,
            steps,
            indices,
            helpers,
        } in &self.families
        {
            if owners.get(field) != Some(parent)
                || !builders.contains(parent)
                || duplicate.contains(field)
                || helpers.is_empty()
                || steps.len() < 2
                || steps.len() != indices.len()
                || steps.iter().collect::<HashSet<_>>().len() != steps.len()
                || outside.contains(field)
                || outside.contains(parent)
                || helpers.iter().any(|h| outside.contains(h))
                || steps.iter().any(|(callback, id)| {
                    outside.contains(callback)
                        || outside.contains(id)
                        || !bindings.single(callback, id)
                })
            {
                continue;
            }
            let (Some(obj), Some(e)) = (registry.controls.get(field), effects.get(field)) else {
                continue;
            };
            if obj.sequence(parent, indices, "c_triggerControlTypeLabel")
                && e.makers == ["libNtve_gf_CreateDialogItemLabel"]
                && e.baseline.is_empty()
                && e.events.is_empty()
                && e.escapes.is_empty()
                && !e.writes.is_empty()
                && e.writes.iter().all(|w| w == "DialogControlSetVisible")
            {
                let detail = steps
                    .iter()
                    .map(|(callback, id)| format!("{callback}:{id}"))
                    .collect::<Vec<_>>()
                    .join("\t");
                claims.push((
                    field.clone(),
                    format!("RetainedLabel50\tControl\t{field}\t{parent}\t{detail}"),
                ));
            }
        }
        Ok(claims)
    }
}
