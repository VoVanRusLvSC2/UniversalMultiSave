//! Derive all startup proofs from the final registrations. Count every
//! listener (including those outside the fixed field list) before selecting
//! single-owner callbacks. A callable worker is not itself a map initializer.
use super::{projection::Pairs, subscriptions::Subscriptions};
use crate::transfer::Names;
use std::collections::HashMap;

#[derive(Default)]
pub struct Callbacks {
    pub dispatchable: Pairs,
    pub initializers: Pairs,
    pub ui: Names,
}

impl Subscriptions {
    pub fn callbacks(&self, fixed: &Pairs, imports: &Names) -> Callbacks {
        let mut counts = HashMap::new();
        for row in self.persistent.values() {
            *counts.entry(&row.callback).or_insert(0usize) += 1;
        }
        let private_ui = [
            "DialogControlLastCreated",
            "DialogLastCreated",
            "DialogDestroy",
            "DialogControlDestroy",
            "DialogDestroyAll",
        ]
        .iter()
        .all(|name| !imports.contains(*name));
        let mut result = Callbacks::default();
        for pair @ (name, callback) in fixed {
            let Some(row) = self.persistent.get(name) else {
                continue;
            };
            if row.callback != *callback || counts[callback] != 1 {
                continue;
            }
            let init =
                matches!(row.events.as_slice(), [event] if event == "TriggerAddEventMapInit");
            if row.events.is_empty() || init {
                result.dispatchable.push(pair.clone());
            }
            if init && !imports.contains(name) && !imports.contains(callback) {
                result.initializers.push(pair.clone());
                if private_ui {
                    result.ui.insert(callback.clone());
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::subscriptions::Startup;

    #[test]
    fn only_a_unique_live_initializer_owns_startup_controls() {
        let mut listeners = Subscriptions::default();
        const INIT: &str = "TriggerAddEventMapInit";
        for (name, callback, events) in [
            ("init", "build", vec![INIT]),
            ("call", "run", vec![]),
            ("stale", "wrong", vec![INIT]),
            ("first", "shared", vec![INIT]),
            ("other", "shared", vec!["TriggerAddEventKeyPressed"]),
            ("repeat", "double", vec![INIT, INIT]),
            ("foreign", "included", vec![INIT]),
        ] {
            listeners.persistent.insert(
                name.into(),
                Startup {
                    callback: callback.into(),
                    events: events.into_iter().map(String::from).collect(),
                    ..Default::default()
                },
            );
        }
        let fixed: Pairs = [
            ("init", "build"),
            ("call", "run"),
            ("first", "shared"),
            ("stale", "moved"),
            ("repeat", "double"),
            ("foreign", "included"),
        ]
        .map(|(name, callback)| (name.into(), callback.into()))
        .into();
        let mut imports = Names::from(["included".into()]);
        let result = listeners.callbacks(&fixed, &imports);
        assert_eq!(
            result.dispatchable,
            [fixed[0].clone(), fixed[1].clone(), fixed[5].clone()]
        );
        assert_eq!(result.initializers, fixed[..1]);
        assert_eq!(result.ui, Names::from(["build".into()]));
        imports.insert("DialogDestroy".into());
        let shadowed = listeners.callbacks(&fixed, &imports);
        assert!(shadowed.ui.is_empty());
        assert_eq!(shadowed.initializers, result.initializers);
    }
}

/// Clock ownership is decided only after collecting the local, library and
/// external startup evidence. An event with several timers is indivisible.
#[derive(Default)]
pub struct Clocks {
    pub started: Names,
    pub reads: Vec<String>,
}

impl Clocks {
    pub fn collect(&mut self, fields: &Names, external: &Names, workers: Vec<(String, Names)>) {
        self.started.extend(external.intersection(fields).cloned());
        for (owner, clocks) in workers {
            // Keep worker order from the AST. Within a worker the original
            // values are a set, so sort before emitting diagnostic rows.
            let mut used: Vec<_> = clocks.intersection(fields).collect();
            used.sort_unstable();
            for name in used {
                self.started.insert(name.clone());
                self.reads
                    .push(format!("LibraryClockRead\ttimer\t{name}\tUMSW_Run{owner}"));
            }
        }
    }

    pub fn finalize(
        &mut self,
        imports: &Names,
        retired: &Names,
        filters: HashMap<String, Vec<String>>,
    ) -> Names {
        self.started.retain(|name| !imports.contains(name));
        filters
            .into_iter()
            .filter_map(|(listener, targets)| {
                targets
                    .iter()
                    .any(|target| !self.started.contains(target) || retired.contains(target))
                    .then_some(listener)
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
pub enum Source {
    Named,
    Unit,
    RangePoint,
    Died,
    Created,
    GainLevel,
    Damaged,
    Key,
    Shared,
    Circle,
}
impl Source {
    pub fn events(self, count: usize) -> Vec<&'static str> {
        match self {
            Self::Named => vec!["TriggerAddEventUnitRegion"; count],
            Self::Unit => vec!["TriggerAddEventUnitRegion"],
            Self::RangePoint => vec!["TriggerAddEventUnitRangePoint"],
            Self::Died => vec!["TriggerAddEventUnitDied"],
            Self::Created => vec!["TriggerAddEventUnitCreated"],
            Self::GainLevel => vec!["TriggerAddEventUnitGainLevel"],
            Self::Damaged => vec!["TriggerAddEventUnitDamaged"],
            Self::Key => vec!["TriggerAddEventKeyPressed"],
            Self::Shared | Self::Circle => Vec::new(),
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    fn names(raw: &[&str]) -> Names {
        raw.iter().map(|name| String::from(*name)).collect()
    }
    #[test]
    fn listener_requires_every_target_and_cannot_reuse_a_retired_clock() {
        let mut clocks = Clocks {
            started: names(&["local", "alias"]),
            ..Default::default()
        };
        clocks.collect(
            &names(&["past", "external", "second", "first"]),
            &names(&["external", "missing"]),
            vec![("7".into(), names(&["second", "past", "missing", "first"]))],
        );
        let excluded = clocks.finalize(
            &names(&["alias"]),
            &names(&["past"]),
            HashMap::from([
                (
                    "keep".into(),
                    vec!["local".into(), "first".into(), "external".into()],
                ),
                ("conflict".into(), vec!["local".into(), "alias".into()]),
                ("gone".into(), vec!["past".into()]),
                ("unknown".into(), vec!["second".into(), "missing".into()]),
            ]),
        );
        assert_eq!(excluded, names(&["gone", "unknown", "conflict"]));
        assert_eq!(
            clocks.started,
            names(&["local", "external", "first", "past", "second"])
        );
        assert_eq!(clocks.reads.len(), 3);
        assert_eq!(clocks.reads[0], "LibraryClockRead\ttimer\tfirst\tUMSW_Run7");
    }
}
