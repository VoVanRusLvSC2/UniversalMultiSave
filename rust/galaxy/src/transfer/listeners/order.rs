//! Event identity here is a specific live region and a crossing direction.
//! Keep the question of competing receivers separate from registration order:
//! even identical subscription lists cannot prove an engine's dispatch policy.
use super::{replay::bindings, Callbacks};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) const PREFIX: &str = "Single receiver per region transition.";
pub(super) const FILTERED: &str = "Disjoint region action filters.";

#[derive(Clone, Debug)]
pub struct Delivery {
    callback: String,
    description: String,
    sites: usize,
    conflict: Option<String>,
    partitions: Vec<String>,
}

impl Delivery {
    pub fn detail(&self, callback: &str) -> Option<(bool, String)> {
        if self.callback != callback || self.sites == 0 {
            return None;
        }
        if let Some(target) = &self.conflict {
            return Some((false,format!("Multiple subscriptions for {target}. Registration order checked, engine delivery order unverified")));
        }
        if !self.partitions.is_empty() {
            return Some((
                true,
                format!(
                    "{FILTERED} {}. Callback {callback}. {}",
                    self.description,
                    self.partitions.join("; ")
                ),
            ));
        }
        Some((
            true,
            format!(
                "{PREFIX} {}. Callback {callback}, binding and direction checked",
                self.description
            ),
        ))
    }
}

#[derive(Default)]
pub struct Plan {
    deliveries: HashMap<String, Delivery>,
    callbacks: HashMap<String, String>,
    rejected: HashSet<String>,
    targets: BTreeMap<(String, String), Vec<String>>,
}

impl Plan {
    fn own(&mut self, handler: &str, callback: &str, description: String, sites: usize) {
        if let Some(previous) = self.callbacks.insert(callback.into(), handler.into()) {
            // The mod's independent receipt is keyed by callback name.
            self.rejected.insert(previous);
            self.rejected.insert(handler.into());
        }
        if callback.is_empty()
            || self
                .deliveries
                .insert(
                    handler.into(),
                    Delivery {
                        callback: callback.into(),
                        description,
                        sites,
                        conflict: None,
                        partitions: Vec::new(),
                    },
                )
                .is_some()
        {
            self.rejected.insert(handler.into());
        }
    }

    pub fn local(&mut self, handler: &str, callback: &str) {
        // No aliased global area. The guard, bounds, live owner, and the
        // absence of further registrations are checked by LocalListener50.
        self.own(handler, callback, "One guarded local rectangle".into(), 1);
    }

    pub fn circles(&mut self, handler: &str, plan: &super::Circle) {
        let (index, callback, constructor, sites) = plan;
        // The constructor result is consumed directly by one subscription.
        // Overlapping circles still have different identities. No source
        // variable or second receiver can alias the handle at this site.
        let Some([_, radius, enter]) = sites.first().map(Vec::as_slice) else {
            self.rejected.insert(handler.into());
            return;
        };
        if *index == 0
            || !matches!(constructor.as_str(), "RegionCircle" | "UMSR47_RegionCircle")
            || !matches!(enter.as_str(), "true" | "false")
            || !radius
                .parse::<f64>()
                .is_ok_and(|r| r.is_finite() && r > 0.0)
            || sites.iter().any(|row| row.get(1..) != Some(&sites[0][1..]))
        {
            self.rejected.insert(handler.into());
            return;
        }
        self.own(
            handler,
            callback,
            format!(
                "Private circle journal {index}, {} independent creation sites",
                sites.len()
            ),
            sites.len(),
        );
    }

    pub fn union(&mut self, area: &str, handler: &str, callback: &str, enter: &str) {
        // A loop may bind this identical tuple more than once. Its exact
        // multiplicity is journalled and replayed by UnionListener50.
        self.own(
            handler,
            callback,
            "Repeated identical union subscription, count checked".into(),
            1,
        );
        self.targets
            .entry((area.into(), enter.into()))
            .or_default()
            .push(handler.into());
    }

    pub fn batch(
        &mut self,
        ops: &[Vec<String>],
        handlers: &Callbacks,
        observed: bool,
    ) -> Result<(), String> {
        let entries = bindings(ops)?;
        let mut sealed = HashSet::new();
        let mut created = HashSet::new();
        let mut stable = observed;
        // The private reconstruction builds all geometry before publishing
        // any event. A later mutation of an already-bound area is different.
        for op in ops {
            match op.as_slice() {
                [kind, area, ..] if kind == "create" => stable &= created.insert(area),
                [kind, area, ..] if kind == "union" => {
                    stable &= created.contains(area) && !sealed.contains(area)
                }
                [kind, area, ..] if kind == "bind" => {
                    stable &= created.contains(area);
                    sealed.insert(area);
                }
                _ => {}
            }
        }
        for (handler, callback) in handlers {
            let count = entries.iter().filter(|(h, _, _)| h == handler).count();
            self.own(
                handler,
                callback,
                format!("Ordered journal checks all {count} registration sites"),
                count,
            );
            if !stable {
                self.rejected.insert(handler.clone());
            }
        }
        for (handler, area, enter) in entries {
            self.targets.entry((area, enter)).or_default().push(handler);
        }
        Ok(())
    }

    pub fn finish(self) -> HashMap<String, Delivery> {
        self.finish_filtered(&super::unit_filters::Filters::default())
    }

    pub fn finish_filtered(
        mut self,
        filters: &super::unit_filters::Filters,
    ) -> HashMap<String, Delivery> {
        for name in self.rejected {
            self.deliveries.remove(&name);
        }
        for ((area, enter), owners) in self.targets {
            if owners.len() == 1 {
                continue;
            }
            let direction = if enter == "true" { "enter" } else { "leave" };
            // A missing receiver invalidates the whole partition. Do not
            // silently drop an unknown or duplicate registration.
            let partition = owners
                .iter()
                .map(|name| self.deliveries.get(name).map(|d| d.callback.as_str()))
                .collect::<Option<Vec<_>>>()
                .and_then(|names| filters.partition(names.into_iter()));
            for handler in owners {
                if let Some(row) = self.deliveries.get_mut(&handler) {
                    if let Some(proof) = &partition {
                        row.partitions.push(format!("{area} ({direction}) {proof}"));
                        continue;
                    }
                    row.conflict
                        .get_or_insert_with(|| format!("{area} ({direction})"));
                }
            }
        }
        self.deliveries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ops(rows: &[&str]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|r| r.split_whitespace().map(str::to_owned).collect())
            .collect()
    }

    #[test]
    fn anonymous_sites_are_owned_per_constructor_even_at_equal_points() {
        let circle = (
            1,
            "OnMove".into(),
            "RegionCircle".into(),
            ops(&["point 1 true", "point 1 true"]),
        );
        let mut plan = Plan::default();
        plan.circles("field", &circle);
        assert!(plan.finish()["field"].detail("OnMove").unwrap().0);
        let mut alias = Plan::default();
        alias.circles("field", &circle);
        alias.local("other", "OnMove");
        assert!(alias.finish().is_empty());
        let mut bad = Plan::default();
        let mut mixed = circle;
        mixed.3[1][2] = "false".into();
        bad.circles("field", &mixed);
        assert!(bad.finish().is_empty());
    }

    #[test]
    fn one_conflict_only_blocks_the_participating_handlers() {
        let handlers = vec![
            ("a".into(), "First".into()),
            ("b".into(), "Second".into()),
            ("c".into(), "Third".into()),
        ];
        let sites = ops(&[
            "create left rect 0 0 2 2",
            "bind left b true",
            "bind left a true",
            "bind left c false",
            "create right circle 0 0 3",
            "bind right a true",
            "bind right c false",
            "clear first",
        ]);
        let mut plan = Plan::default();
        plan.batch(&sites, &handlers, true).unwrap();
        let result = plan.finish();
        assert!(!result["a"].detail("First").unwrap().0);
        assert!(!result["b"].detail("Second").unwrap().0);
        assert!(result["c"].detail("Third").unwrap().0);
        assert!(result["c"].detail("First").is_none());
    }

    #[test]
    fn order_needs_matching_journal_and_sealed_geometry() {
        let handlers = vec![("a".into(), "On".into())];
        let mut ops = ops(&[
            "create tile rect 0 0 1 1",
            "bind tile a false",
            "clear first",
        ]);
        let mut plan = Plan::default();
        plan.batch(&ops, &handlers, false).unwrap();
        assert!(plan.finish().is_empty());
        ops.push(vec!["union".into(), "tile".into(), "rect".into()]);
        let mut plan = Plan::default();
        plan.batch(&ops, &handlers, true).unwrap();
        assert!(plan.finish().is_empty());
        let mut plan = Plan::default();
        plan.local("a", "One");
        plan.union("tile", "b", "One", "false");
        assert!(plan.finish().is_empty());
    }
}
