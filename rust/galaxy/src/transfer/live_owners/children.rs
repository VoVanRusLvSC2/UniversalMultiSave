//! Match allocations from the original syntax tree against publications in
//! the actual replay body. A source range alone cannot prove that a trimmed
//! constructor still returns the same indexed controls in the same order.
use super::{Dimensions, Evidence};
use crate::transfer::{shape, Names, Routes};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Publications {
    pub registrations: Vec<(String, String, usize)>,
    pub cells: Vec<(String, String, usize)>,
}
pub struct Alternative {
    pub source: String,
    pub start: usize,
    pub end: usize,
    pub trim: Option<(String, String)>,
}
pub type Alternatives = HashMap<String, Alternative>;
pub type Owners = Vec<(String, String)>;
pub type Origins = HashMap<String, Vec<usize>>;

#[derive(Default)]
pub struct Edits {
    pub discard: Vec<String>,
    pub untyped: Vec<String>,
    pub trimmed: Routes,
    pub report: Vec<String>,
}

impl Publications {
    fn offsets(&self, name: &str) -> Vec<usize> {
        self.registrations
            .iter()
            .filter_map(|(p, kind, at)| (kind == "Control" && p == name).then_some(*at))
            .collect()
    }
    fn ordered(&self, name: &str) -> Vec<&str> {
        let mut cells = self
            .cells
            .iter()
            .filter_map(|(p, cell, at)| (p == name).then_some((*at, cell.as_str())))
            .collect::<Vec<_>>();
        cells.sort_unstable();
        cells.into_iter().map(|(_, cell)| cell).collect()
    }
}

pub struct SplitPlan {
    pub owners: Owners,
    pub kinds: Routes,
    pub builders: Routes,
    pub alternatives: Alternatives,
    pub starts: Origins,
    pub source: Publications,
}

impl SplitPlan {
    pub fn classify<E>(
        &self,
        mut parse: impl FnMut(&str) -> Result<Publications, E>,
    ) -> Result<Edits, E> {
        let mut out = Edits::default();
        let mut projections = HashMap::new();
        for (path, parent) in &self.owners {
            let Some(replay) = self.builders.get(parent) else {
                continue;
            };
            let Some(spec) = self
                .alternatives
                .get(parent)
                .filter(|s| s.source == *replay && !parent.contains('['))
            else {
                out.discard.push(path.clone());
                out.untyped.push(path.clone());
                continue;
            };
            let name = shape(path);
            let inside = |at: &usize| spec.start <= *at && *at < spec.end;
            let native = self.kinds.get(path);
            if let Some(starts) = self
                .starts
                .get(&name)
                .filter(|v| !v.is_empty() && native.is_some())
            {
                let within = starts.iter().copied().filter(inside).count();
                let trim = spec
                    .trim
                    .as_ref()
                    .filter(|(p, _)| within == 1 && *p == name);
                if let Some((_, tail)) = trim {
                    out.trimmed.insert(parent.clone(), tail.clone());
                }
                if within == 0 || trim.is_some() {
                    out.report
                        .push(format!("SplitChild48\tControl\t{path}\t{parent}"));
                    continue;
                }
            }
            let writes = self.source.offsets(&name);
            let included = spec.trim.is_none() && !writes.is_empty() && writes.iter().all(inside);
            if !included {
                out.discard.push(path.clone());
            }
            if let Some(ty) = native.filter(|_| included) {
                let published = match projections.entry(parent) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => e.insert(parse(replay)?),
                };
                if published.offsets(&name).len() == writes.len() {
                    let mixed = ty.starts_with("UMSF48_Cell");
                    let cells = self.source.ordered(&name);
                    let identical = cells.len() == writes.len()
                        && cells.iter().collect::<HashSet<_>>().len() == cells.len()
                        && cells == published.ordered(&name);
                    if writes.len() == 1 || mixed || identical {
                        if writes.len() > 1 && !mixed {
                            out.report.push(format!(
                                "ProjectedSlots49\tControl\t{path}\t{parent}\t{}",
                                cells.join(",")
                            ));
                        }
                        out.report
                            .push(format!("ProjectedChild48\tControl\t{path}\t{parent}"));
                        continue;
                    }
                }
            }
            out.untyped.push(path.clone());
        }
        Ok(out)
    }
}

/// A cursor guess is only an input to a second independent allocation check.
/// Keep original AST identifiers intact and never publish an untyped guess.
pub struct Cursor {
    guesses: HashMap<usize, Option<String>>,
    seen: Names,
    pub owners: Routes,
    pub builders: Names,
    pub stable: Names,
}

impl Cursor {
    pub fn new(owners: Routes, builders: Names) -> Self {
        Self {
            owners,
            builders,
            guesses: HashMap::new(),
            stable: Names::new(),
            seen: Names::new(),
        }
    }
    pub fn guess(&mut self, site: usize, link: String) {
        self.guesses
            .entry(site)
            .and_modify(|prior| {
                if prior.as_ref() != Some(&link) {
                    *prior = None;
                }
            })
            .or_insert(Some(link));
    }
    pub fn window(&mut self, name: String, writes: usize, escapes: Vec<String>, retained: bool) {
        if !self.seen.insert(name.clone()) {
            self.stable.remove(&name);
        } else if writes == 1
            && (escapes.is_empty() || (retained && escapes == ["UMSL47_HideDialog"]))
        {
            self.stable.insert(name);
        }
    }

    pub fn propose(
        &self,
        mut evidence: Evidence,
        fields: Vec<(String, String, String)>,
        sizes: Dimensions,
    ) -> Result<Owners, String> {
        let mut guessed = Names::new();
        for (i, (field, role, parent)) in evidence.sites.iter_mut().enumerate() {
            if role == "Control" && parent == "?" {
                if let Some(Some(link)) = self.guesses.get(&i) {
                    guessed.insert(field.clone());
                    parent.clone_from(link);
                }
            }
        }
        if guessed.is_empty() {
            return Ok(vec![]);
        }
        let external = evidence.external.clone();
        evidence.parameters.clear();
        let mut possible = evidence.resolve(fields, sizes)?;
        possible.retain(|(path, parent)| {
            !self.owners.contains_key(path)
                && guessed.contains(&shape(path))
                && self.builders.contains(parent)
                && self.stable.contains(parent)
                && [path, parent]
                    .iter()
                    .all(|s| !external.contains(s.split(['[', '.']).next().unwrap_or(s)))
        });
        Ok(possible)
    }
}

pub type Claim = (String, String, String);
pub fn guarded(
    proposed: Owners,
    kinds: Routes,
    builders: &Routes,
    specs: &Alternatives,
    starts: &Origins,
) -> (Vec<Claim>, Vec<String>) {
    let mut claims = vec![];
    let mut report = vec![];
    for (field, parent) in proposed {
        let (Some(kind), Some(spec)) = (kinds.get(&field), specs.get(&parent)) else {
            continue;
        };
        if builders.get(&parent) != Some(&spec.source) || parent.contains('[') {
            continue;
        }
        if !starts
            .get(&shape(&field))
            .is_some_and(|at| !at.is_empty() && at.iter().all(|&x| x >= spec.end))
        {
            continue;
        }
        report.push(format!("SplitChild48\tControl\t{field}\t{parent}"));
        report.push(format!("CursorGuard49\tControl\t{field}\t{parent}"));
        claims.push((field, parent, kind.clone()));
    }
    (claims, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_replay_per_parent_and_no_cross_array_proofs() {
        let mut plan = SplitPlan {
            owners: vec![],
            kinds: Routes::new(),
            builders: Routes::from([("root".into(), "factory();".into())]),
            alternatives: Alternatives::from([(
                "root".into(),
                Alternative {
                    source: "factory();".into(),
                    start: 0,
                    end: 90,
                    trim: None,
                },
            )]),
            starts: Origins::new(),
            source: Publications::default(),
        };
        for child in ["first", "second"] {
            let name = format!("{child}[i0]");
            plan.owners.push((name.clone(), "root".into()));
            plan.kinds.insert(name, "button".into());
            for i in [1, 2] {
                plan.source
                    .registrations
                    .push((format!("{child}[]"), "Control".into(), i));
                plan.source
                    .cells
                    .push((format!("{child}[]"), i.to_string(), i));
            }
        }
        let mut calls = 0;
        let edits = plan
            .classify::<()>(|_| {
                calls += 1;
                let mut cells = plan.source.cells.clone();
                cells[3].1 = "1".into();
                Ok(Publications {
                    registrations: plan.source.registrations.clone(),
                    cells,
                })
            })
            .unwrap();
        assert_eq!(calls, 1);
        assert!(edits.discard.is_empty());
        assert_eq!(edits.untyped, ["second[i0]"]);
        assert_eq!(edits.report.len(), 2);
    }
}
