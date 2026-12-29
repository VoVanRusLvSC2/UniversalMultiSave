//! Connect a single dependency's header and executable to the exported map.
//! Publish nothing until every requested proof for this provider succeeds.
use super::{
    fields::{Evidence, Plan},
    folded,
};
use crate::anchors;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use ums_galaxy::inventory::policy;
use ums_recovery::{
    analysis::{imports::Targets, Analysis},
    Failure,
};

pub struct Provider<'a> {
    pub folder: &'a Path,
    pub script: &'a str,
    pub body: &'a str,
    pub code: &'a str,
    pub references: bool,
    pub vision: bool,
    pub private: bool,
    pub timed: bool,
}

pub struct Resolved {
    pub plan: Plan,
    pub targets: Targets,
    pub regions: BTreeMap<String, i32>,
    pub helpers: BTreeSet<String>,
}

impl Provider<'_> {
    pub fn resolve(
        &self,
        ast: &mut Analysis<'_>,
        mut facts: Evidence,
    ) -> Result<Resolved, Failure> {
        let id = facts
            .library
            .get(3..)
            .ok_or_else(|| Failure::InvalidPlan("Missing library ID".into()))?;
        let prefix = format!("lib{id}_gv_");
        let handler = format!("lib{id}_gt_");
        let combined = format!("{}\n{}", self.script, self.code);
        facts.handlers = facts
            .names
            .iter()
            .filter(|n| {
                n.starts_with(&handler)
                    && facts.declarations.get(*n).is_some_and(|ty| ty == "trigger")
            })
            .cloned()
            .collect();
        facts.callbacks =
            ast.imported_handlers(&combined, facts.handlers.iter().cloned().collect())?;
        let mut candidates = BTreeMap::new();
        let mut vision = BTreeSet::new();
        for (name, kind, rank) in &facts.rows {
            if !facts.names.contains(name) {
                continue;
            }
            if self.references && *rank == 0 && matches!(kind.as_str(), "trigger" | "region") {
                candidates.insert(name.clone(), kind.clone());
            }
            let Some(label) = name.strip_prefix(&prefix) else {
                continue;
            };
            if facts.known.contains(name) {
                continue;
            }
            if self.private
                && *rank == 0
                && kind == "string"
                && policy::credential(name, kind)
                && ast.static_config(self.script, self.code, name)?
            {
                facts.private.insert(name.clone());
            }
            if self.vision
                && *rank == 1
                && kind == "revealer"
                && facts.declarations.get(name) == Some(kind)
                && facts.types.get(&folded(label)).and_then(Option::as_ref) == Some(kind)
            {
                vision.insert(name.clone());
            }
        }
        let placed = if !vision.is_empty() || candidates.values().any(|ty| ty == "region") {
            anchors::placed_regions(self.folder).ids
        } else {
            vec![]
        };
        let targets = ast.reference_targets(&combined, &candidates, &placed)?;
        facts
            .targets
            .extend(targets.areas.keys().chain(targets.triggers.keys()).cloned());
        let mut regions = BTreeMap::new();
        for name in vision {
            if let Some(id) = ast.player_vision(&combined, &name, &placed)? {
                facts.vision.insert(name.clone());
                regions.insert(name, id);
            }
        }
        let helpers = if self.timed {
            ast.timed_helpers(self.body, &facts.library)?
        } else {
            BTreeSet::new()
        };
        Ok(Resolved {
            plan: facts.plan(),
            targets,
            regions,
            helpers,
        })
    }
}
