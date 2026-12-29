//! Candidate and constructor evidence from Recovery. Match operations by
//! function, preserving order inside a body even when lowering moves bodies.
use super::codec::{capacity, Axes, Entry, Rule};
use crate::{inventory::policy::Field, transfer::registry::layout::declaration};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

pub type Proof = (String, usize, Rule);

pub fn dimensions(row: &Field) -> Option<Axes> {
    row.axes
        .iter()
        .map(|(name, n)| Some((name.clone(), n.parse().ok()?)))
        .collect()
}

pub fn inventory(
    rows: &[Field],
    named: &HashMap<String, usize>,
    verified: &[Proof],
) -> Option<Vec<Entry>> {
    rows.iter()
        .map(|row| {
            let axes = dimensions(row)?;
            capacity(&axes)?;
            let sites = verified
                .iter()
                .find(|r| r.0 == row.path)
                .map(|p| p.1)
                .unwrap_or_default();
            let count = if sites == 0 && !row.path.contains('.') {
                let root = row.path.split('[').next()?;
                named.get(root).copied().unwrap_or_default()
            } else {
                sites
            };
            Some((row.path.clone(), axes, count))
        })
        .collect()
}

#[derive(Default)]
pub struct Candidates {
    pub keys: Vec<String>,
    paths: HashMap<String, String>,
}

impl Candidates {
    pub fn new(rows: &[Field]) -> Self {
        let mut budget = 256;
        let mut result = Self::default();
        for row in rows.iter().filter(|r| r.kind == "revealer") {
            let Some(size) = dimensions(row)
                .and_then(|a| capacity(&a))
                .filter(|n| *n <= budget)
            else {
                continue;
            };
            budget -= size;
            let name = declaration(&row.path);
            if result
                .paths
                .insert(name.clone(), row.path.clone())
                .is_none()
            {
                result.keys.push(name);
            }
        }
        result
    }

    pub fn placed(&self, ids: &[i32], rows: &[Value]) -> Vec<Proof> {
        let slots: HashMap<_, _> = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (i64::from(id), i + 4))
            .collect();
        rows.iter()
            .filter_map(|row| {
                let path = self.paths.get(row.get(0)?.as_str()?)?;
                let values = row.get(1)?.as_array()?;
                let rule = if values.is_empty() {
                    Rule::Empty
                } else if values.iter().all(|v| v == "entire") {
                    Rule::Entire
                } else {
                    let codes = values
                        .iter()
                        .map(|v| slots.get(&v.as_i64()?).copied())
                        .collect::<Option<BTreeSet<_>>>()?;
                    Rule::from_codes(codes.into_iter().collect()).ok()?
                };
                Some((path.clone(), values.len(), rule))
            })
            .collect()
    }

    pub fn trace(&self, records: &[Value]) -> Vec<Trace> {
        records
            .iter()
            .filter_map(|row| {
                let name = row.get(0)?.as_str()?;
                let values = row.get(1)?.as_array()?;
                if values.is_empty() || values.iter().any(|v| v != "entire") {
                    return None;
                }
                let mut bodies = row
                    .get(2)?
                    .as_array()?
                    .iter()
                    .map(Value::to_string)
                    .collect::<Vec<_>>();
                bodies.sort();
                Some(Trace {
                    key: name.to_string(),
                    path: self.paths.get(name)?.clone(),
                    count: values.len(),
                    bodies,
                })
            })
            .collect()
    }
}
#[derive(PartialEq, Eq)]
pub struct Trace {
    pub key: String,
    path: String,
    count: usize,
    bodies: Vec<String>,
}

pub fn matching(before: Vec<Trace>, after: &[Trace]) -> Vec<Proof> {
    before
        .into_iter()
        .filter(|trace| after.iter().filter(|r| r.key == trace.key).eq([trace]))
        .map(|trace| (trace.path, trace.count, Rule::Entire))
        .collect()
}
