//! Ownership checks for once-only region batches. A recipe has to cover the
//! entire declared family including vacant cells and retain every handler.
use super::{Callbacks, Names};
use crate::inventory::policy::Field;
use std::collections::HashMap;

#[derive(Default)]
pub struct Inventory {
    kinds: HashMap<String, String>,
    arrays: HashMap<String, usize>,
    private: Names,
    occupied: Names,
    claimed: Names,
}

pub struct Candidate {
    pub guard: String,
    pub names: Vec<String>,
    targets: Names,
}

impl Inventory {
    pub fn new(fields: Vec<Field>, private: Names, occupied: Names) -> Self {
        let mut out = Self {
            private,
            occupied,
            ..Default::default()
        };
        for field in fields {
            if field.axes.is_empty() {
                out.kinds.insert(field.path, field.kind);
            } else if let (Some(base), [(_, extent)]) =
                (field.path.strip_suffix("[i0]"), field.axes.as_slice())
            {
                if field.kind == "region" && extent.bytes().all(|b| b.is_ascii_digit()) {
                    if let Some(size) = extent.parse().ok().filter(|n| (1..=64).contains(n)) {
                        out.arrays.insert(base.to_owned(), size);
                    }
                }
            }
        }
        out
    }

    pub(super) fn has_recipe(&self, path: &str) -> bool {
        self.occupied.contains(path)
    }

    pub(super) fn scalar_is(&self, path: &str, kind: &str) -> bool {
        self.kinds.get(path).is_some_and(|s| s == kind)
    }

    pub fn candidate(&self, ops: &[Vec<String>], other: &[&str]) -> Option<Candidate> {
        if ops.len() > 256 {
            return None;
        }
        let escapes = |key: &str| other.iter().any(|text| text.contains(key));
        let kind = |name: &str| self.kinds.get(name).map(String::as_str);
        let mut guard = None;
        let mut names = vec![];
        let mut targets = Names::new();
        let mut cells = Names::new();
        let mut initial = Names::new();
        let mut expected = Names::new();
        for row in ops {
            let [tag, name, args @ ..] = row.as_slice() else {
                return None;
            };
            match tag.as_str() {
                "clear"
                    if guard.is_none()
                        && kind(name) == Some("bool")
                        && !escapes(name.split('.').next()?) =>
                {
                    guard = Some(name.clone())
                }
                "private" if self.private.contains(name) => {}
                "initial"
                    if kind(name) == Some("region")
                        && names.contains(name)
                        && initial.insert(name.clone())
                        && super::replay::initial_shape(args).is_ok() => {}
                "create" | "vacant" => {
                    if let Some((base, _)) = name.split_once('[') {
                        if !cells.insert(name.clone()) {
                            return None;
                        }
                        if tag == "create" {
                            let count = *self.arrays.get(base)?;
                            if escapes(base.split('.').next()?) {
                                return None;
                            }
                            expected.extend((0..count).map(|i| format!("{base}[{i}]")));
                        }
                    } else if kind(name) != Some("region") || tag == "vacant" {
                        return None;
                    }
                    if tag == "create" {
                        if self.occupied.contains(name) || self.private.contains(name) {
                            return None;
                        }
                        names.push(name.clone());
                    }
                }
                "bind" => {
                    let handler = args.first()?;
                    if kind(handler) != Some("trigger")
                        || self.claimed.contains(handler)
                        || escapes(handler)
                    {
                        return None;
                    }
                    targets.insert(handler.clone());
                }
                "union" => {}
                _ => return None,
            }
        }
        let guard = guard?;
        if initial
            .iter()
            .any(|name| !super::replay::same_record(name, &guard))
            || targets.is_empty()
            || names.is_empty()
            || names.len() > 64
            || cells != expected
        {
            return None;
        }
        Some(Candidate {
            guard,
            names,
            targets,
        })
    }

    pub fn commit(&mut self, candidate: &Candidate, owners: Callbacks) -> Option<Callbacks> {
        let selected: Vec<_> = owners
            .into_iter()
            .filter(|(handler, _)| candidate.targets.contains(handler))
            .collect();
        if selected.len() != candidate.targets.len()
            || selected.iter().map(|(h, _)| h.clone()).collect::<Names>() != candidate.targets
            || !self.claimed.is_disjoint(&candidate.targets)
            || candidate
                .names
                .iter()
                .any(|name| self.occupied.contains(name))
        {
            return None;
        }
        self.claimed.extend(candidate.targets.iter().cloned());
        self.occupied.extend(candidate.names.iter().cloned());
        Some(selected)
    }
}

/// Shadowing a native used in the proof invalidates the entire batch.
pub fn unshadowed(functions: &[String]) -> bool {
    !functions.iter().any(|name| {
        matches!(
            name.as_str(),
            "RegionRect"
                | "RegionCircle"
                | "RegionAddRegion"
                | "Point"
                | "TriggerAddEventUnitRegion"
                | "EventUnitRegion"
                | "RegionContainsPoint"
                | "TriggerCreate"
                | "TriggerDestroy"
                | "RegionGetCenter"
                | "libNtve_gf_UnitInRegion"
        )
    })
}
