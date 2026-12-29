//! Resolve declarations, constructor sites and staged workers within one
//! Recovery tree before planning any field. A type learned from one writer
//! must never excuse another writer with unknown effects.
use super::{
    projection::{self, Effects},
    Evidence, Names, Routes,
};
use crate::transfer::{
    mixed,
    registry::{layout::declaration, Registry},
    staged, Axes,
};
use std::collections::{HashMap, HashSet};

pub mod output;
#[cfg(test)]
mod tests;

pub type Stage = (String, String, String, Effects);
pub type Placement = (String, String, String, String);
pub type List = (
    usize,
    String,
    Vec<String>,
    Vec<String>,
    i32,
    usize,
    Option<String>,
    Option<String>,
);
#[derive(Default)]
pub struct Source {
    pub evidence: Evidence,
    pub sites: projection::Sites,
    pub fields: HashMap<String, Axes>,
    pub grid_links: Vec<(String, String)>,
    pub aliases: Vec<(String, String)>,
    pub scroll: HashMap<String, Vec<String>>,
    pub stages: Vec<Stage>,
    pub edges: Vec<staged::Edge>,
    pub triggers: Routes,
    pub layouts: Vec<Placement>,
    pub priors: Vec<Placement>,
    pub lists: Vec<List>,
    pub mixed: mixed::Evidence,
}

#[derive(Default)]
pub struct Scope {
    guarded: Names,
    startup: Names,
    projected: Routes,
    supported: Names,
}

impl Scope {
    pub fn from_rows(rows: &[String]) -> Result<Self, String> {
        let mut scope = Scope::default();
        for row in rows {
            let Some((tag, tail)) = row.split_once('\t') else {
                continue;
            };
            match tag {
                "CursorGuard49" | "CursorStartup49" => {
                    let path = tail.split('\t').nth(1).ok_or("Malformed cursor guard")?;
                    if tag == "CursorGuard49" {
                        scope.guarded.insert(path.into());
                    } else {
                        scope.startup.insert(path.into());
                    }
                }
                "ProjectedChild48" | "SplitChild48" => {
                    let mut fields = tail.split('\t').skip(1);
                    let path = fields.next().ok_or("Missing projected child")?;
                    let parent = fields.next().ok_or("Missing projected parent")?;
                    if scope
                        .projected
                        .insert(path.into(), parent.into())
                        .is_some_and(|p| p != parent)
                    {
                        return Err(format!("Conflicting parents for {path}"));
                    }
                }
                "Supported" => {
                    if let Some(path) = tail
                        .strip_prefix("Control\t")
                        .and_then(|s| s.split('\t').next())
                    {
                        scope.supported.insert(path.into());
                    }
                }
                _ => {}
            }
        }
        Ok(scope)
    }
    pub fn cursor_guards(&self, raw: &Routes) -> Option<Names> {
        (!self.projected.is_empty()).then(|| {
            self.guarded
                .iter()
                .filter(|p| self.projected.contains_key(*p) && raw.contains_key(*p))
                .map(|p| declaration(p))
                .collect()
        })
    }
}

#[derive(Default)]
struct Links {
    peers: HashMap<String, Vec<String>>,
    staged: HashMap<String, staged::Route>,
    lists: HashMap<String, usize>,
    startup: Names,
}

fn grid_anchors(
    facts: &Evidence,
    fields: &HashMap<String, Axes>,
    links: &[(String, String)],
) -> Routes {
    let mut paths = HashMap::new();
    for (field, axes) in fields {
        if axes.is_empty()
            || !facts.projected.contains_key(field)
            || !facts.raw.contains_key(field)
            || facts.excluded.contains(field)
            || facts
                .external
                .contains(field.split(['[', '.']).next().unwrap())
        {
            continue;
        }
        paths
            .entry(declaration(field))
            .and_modify(|p| *p = None)
            .or_insert(Some(field));
    }
    // A chain of relative positions needs a separate scheduling proof.
    // Multiple distinct anchors for one member are equally ambiguous.
    let mut hosts = HashMap::new();
    for (child, host) in links {
        hosts
            .entry(child)
            .and_modify(|v| {
                if *v != Some(host) {
                    *v = None
                }
            })
            .or_insert(Some(host));
    }
    let mut output = Routes::new();
    for (&member, &host) in &hosts {
        let Some(host) = host else {
            continue;
        };
        let (Some(&Some(item)), Some(&Some(peer))) = (paths.get(member), paths.get(host)) else {
            continue;
        };
        if item != peer
            && fields[item] == fields[peer]
            && facts.projected[item] == facts.projected[peer]
            && !hosts.contains_key(host)
            && facts.raw[peer] == "c_triggerControlTypeButton"
        {
            output.insert(item.clone(), peer.clone());
        }
    }
    output
}

impl Source {
    fn selections(&mut self, links: &mut Links, conflicts: &Names) {
        let facts = &mut self.evidence;
        if facts.projected.is_empty() || self.sites.selections.is_empty() {
            return;
        }
        let graph = projection::Graph {
            aliases: std::mem::take(&mut self.aliases),
            includes: facts.external.clone(),
            ..Default::default()
        };
        let selections = projection::selection_uses(&self.sites, &graph);
        let mut fields: Vec<_> = facts.projected.keys().collect();
        fields.sort();
        for path in fields {
            let key = declaration(path);
            let Some((targets, index)) = selections.get(key.as_str()) else {
                continue;
            };
            if conflicts.contains(&key)
                || facts.effects.contains_key(&key)
                || facts.guarded.contains(path)
                || facts.excluded.contains(path)
            {
                continue;
            }
            let effect = &self.sites.selections[*index].1 .1;
            let [maker] = effect.makers.as_slice() else {
                continue;
            };
            let Some(kind) = maker.strip_prefix("libNtve_gf_CreateDialogItem") else {
                continue;
            };
            let native = format!("c_triggerControlType{kind}");
            if facts.raw.get(path) != Some(&native)
                || facts
                    .kinds
                    .get(&key)
                    .is_some_and(|k| k.len() != 1 || !k.contains(&native))
            {
                continue;
            }
            links.peers.insert(path.clone(), targets.clone());
            facts.kinds.insert(key.clone(), Names::from([native]));
            facts.effects.insert(key, effect.clone());
        }
    }

    fn lists(&mut self, registry: &Registry, links: &mut Links) {
        let facts = &mut self.evidence;
        let mut counts = HashMap::new();
        for (name, _, _) in &registry.sites {
            *counts.entry(name).or_insert(0usize) += 1;
        }
        let mut seen = HashSet::new();
        for (i, (site, kind, symbols, labels, selected, offset, layout, writers)) in
            self.lists.iter().enumerate()
        {
            let Some((name, role, parent)) = registry.sites.get(*site) else {
                continue;
            };
            if !seen.insert(name) {
                links.lists.remove(name);
                facts.lists.remove(name);
                continue;
            }
            if role != "Control"
                || parent == "?"
                || !facts.children.contains_key(name)
                || !matches!(
                    kind.as_str(),
                    "c_triggerControlTypeListBox" | "c_triggerControlTypePulldown"
                )
                || name.contains('[')
                || counts[name] != 1
                || registry.controls.get(name).is_none_or(|o| o.unknown_write)
                || symbols.iter().any(|op| facts.external.contains(op))
                || (labels.is_empty() && (layout.is_none() || writers.is_none()))
                || *selected < 0
                || *selected as usize > labels.len()
                || *offset > labels.len() + usize::from(*selected != 0)
            {
                continue;
            }
            let Some(ops) = facts.effects.get(name) else {
                continue;
            };
            let required = [
                "DialogControlSetSize",
                "DialogControlSetPosition",
                "DialogControlAddItem",
            ];
            if ops.makers != ["DialogControlCreate"]
                || !ops.events.is_empty()
                || !ops.escapes.is_empty()
                || !required.iter().all(|op| ops.writes.iter().any(|w| w == op))
                || !ops.writes.iter().all(|op| {
                    required.contains(&op.as_str())
                        || matches!(
                            op.as_str(),
                            "DialogControlSelectItem"
                                | "DialogControlSetVisible"
                                | "DialogControlGetSelectedItem"
                        )
                        || (labels.is_empty() && op == "DialogControlRemoveAllItems")
                })
            {
                continue;
            }
            facts.lists.insert(name.clone(), kind.clone());
            links.lists.insert(name.clone(), i);
        }
        for (name, kind) in &facts.lists {
            facts
                .kinds
                .entry(name.clone())
                .or_insert_with(|| Names::from([kind.clone()]));
        }
    }

    fn stages(&mut self, links: &mut Links, mut conflicts: Names) {
        let facts = &mut self.evidence;
        // An escaping sibling is also evidence against the same field.
        conflicts.extend(
            self.stages
                .iter()
                .filter(|s| !s.3.escapes.is_empty())
                .map(|s| s.2.clone()),
        );
        let candidates = self
            .stages
            .iter()
            .enumerate()
            .filter(|(_, s)| s.3.escapes.is_empty())
            .map(|(i, (callback, parent, child, ops))| {
                (
                    i,
                    callback.clone(),
                    parent.clone(),
                    child.clone(),
                    ops.makers.clone(),
                )
            })
            .collect();
        conflicts.extend(facts.effects.keys().chain(facts.kinds.keys()).cloned());
        for (i, native, route) in staged::select(
            candidates,
            std::mem::take(&mut self.edges),
            &facts.children,
            &self.triggers,
            conflicts,
        ) {
            let (_, _, child, effects) = &self.stages[i];
            facts.kinds.insert(child.clone(), Names::from([native]));
            facts.effects.insert(child.clone(), effects.clone());
            facts.staged.insert(child.clone());
            links.staged.insert(child.clone(), route);
        }
    }

    fn join(&mut self, registry: &Registry, report: &[String]) -> Result<Links, String> {
        let scope = Scope::from_rows(report)?;
        let mut links = Links {
            startup: scope.startup,
            ..Links::default()
        };
        let mut conflicts = Names::new();
        let facts = &mut self.evidence;
        facts.guarded = scope.guarded;
        facts.projected = scope.projected;
        for (path, ops) in std::mem::take(&mut self.sites.effects) {
            if facts.effects.insert(path.clone(), ops).is_some() {
                conflicts.insert(path);
            }
        }
        facts.effects.retain(|p, _| !conflicts.contains(p));
        for (name, obj) in &registry.controls {
            if !obj.native.is_empty() {
                facts.kinds.insert(name.clone(), obj.kinds());
            }
        }
        facts
            .kinds
            .extend(registry.anchor_types(&facts.projected, &facts.raw, &scope.supported));
        self.selections(&mut links, &conflicts);
        let facts = &mut self.evidence;
        self.scroll.retain(|p, _| {
            !conflicts.contains(p)
                && !facts.effects.contains_key(p)
                && !facts.kinds.contains_key(p)
                && !facts.guarded.contains(p)
                && !facts.projected.contains_key(p)
                && !facts.excluded.contains(p)
        });
        for name in self.scroll.keys() {
            facts.kinds.insert(
                name.clone(),
                Names::from(["c_triggerControlTypeLabel".into()]),
            );
            facts.effects.insert(
                name.clone(),
                Effects {
                    makers: vec![staged::LABEL.into()],
                    writes: vec!["DialogControlSetPosition".into()],
                    ..Effects::default()
                },
            );
        }
        self.lists(registry, &mut links);
        let facts = &mut self.evidence;
        let branches = report
            .iter()
            .filter_map(|row| row.strip_prefix("BranchOwner49\t"));
        let mut seen = Names::new();
        for row in branches.clone() {
            if let Some(name) = row.split('\t').nth(1) {
                let key = declaration(name);
                if !seen.insert(key.clone()) {
                    conflicts.insert(key);
                }
            }
        }
        for row in branches {
            let parts = row.split('\t').collect::<Vec<_>>();
            let &[_, child, parent, _, _, maker, writes] = parts.as_slice() else {
                return Err("Invalid branch owner".into());
            };
            let key = declaration(child);
            let Some(kind) = facts.raw.get(child) else {
                continue;
            };
            if facts.projected.get(child).map(String::as_str) != Some(parent)
                || conflicts.contains(&key)
                || facts.effects.contains_key(&key)
                || facts.kinds.contains_key(&key)
            {
                continue;
            }
            facts.branches.insert(child.into());
            facts.kinds.insert(key.clone(), Names::from([kind.clone()]));
            facts.effects.insert(
                key,
                Effects {
                    makers: vec![maker.into()],
                    writes: writes.split(',').map(str::to_owned).collect(),
                    ..Effects::default()
                },
            );
        }
        facts.grids = grid_anchors(facts, &self.fields, &self.grid_links);
        self.stages(&mut links, conflicts);
        Ok(links)
    }
}
