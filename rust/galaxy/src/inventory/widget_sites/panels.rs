//! Match panel templates against complete writer sets. A template child
//! depends on the exact parent cell, callback block and declaration order.
use super::{escapes, prefix, Assignments, Names, State, Syntax, Writers};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
pub mod tables;

pub type Root = (String, String, usize, usize, String);
pub type Template = (String, String, String, usize, usize, String, usize);
pub type Site = (
    String,
    String,
    String,
    String,
    usize,
    usize,
    usize,
    Vec<String>,
);
pub type Shell = (String, String, String, String);
pub type Effects = (String, usize, Names, Names, bool);
type Waits = BTreeSet<(String, String)>;
#[derive(Default)]
pub struct Panels {
    pub templates: BTreeMap<String, Template>,
    pub roots: BTreeMap<String, (String, Vec<String>)>,
    pub shells: BTreeMap<String, (usize, String)>,
    pub plans: BTreeMap<String, (usize, Waits)>,
}
#[derive(Default)]
pub struct Input {
    pub sites: Vec<Site>,
    pub roots: Vec<Root>,
    pub shells: Vec<Shell>,
    pub effects: Vec<Effects>,
    pub rows: Vec<Vec<String>>,
}
fn single(writers: &Writers, name: &str, role: &str) -> Option<usize> {
    let [(kind, pos)] = writers.get(name)?.as_slice() else {
        return None;
    };
    (kind == role).then_some(*pos)
}
impl Input {
    pub fn bind(
        &self,
        syntax: &Syntax,
        state: &State,
        out: &mut Assignments,
        others: &[String],
    ) -> Panels {
        let mut result = Panels::default();
        if self.sites.is_empty() {
            return result;
        }
        let writers = syntax.writers();
        let mut families: HashMap<&String, Vec<&Site>> = HashMap::new();
        for row in &self.sites {
            families.entry(&row.0).or_default().push(row);
        }
        for (name, mut group) in families {
            group.sort_by_key(|row| row.5);
            let (_, parent, kind, layout, _, first, block, axes) = group[0];
            let Some(parent_start) = single(&writers, parent, "Control") else {
                continue;
            };
            let Some(all) = writers.get(name) else {
                continue;
            };
            if !(state.claimed.contains(name) || state.borrowed.contains(name))
                || !state.claimed.contains(parent)
                || parent_start >= *first
                || state.guarded.contains_key(parent)
                || state.guarded.contains_key(name)
                || syntax.invalid.contains(name)
                || all.len() != group.len()
                || !(1..=2).contains(&axes.len())
            {
                continue;
            }
            let positions: HashSet<_> = group.iter().map(|row| row.4).collect();
            if positions.len() != group.len()
                || all
                    .iter()
                    .any(|(role, pos)| role != "Control" || !positions.contains(pos))
                || group.iter().any(|row| {
                    !out.claims.contains_key(&row.4)
                        || &row.1 != parent
                        || &row.2 != kind
                        || &row.3 != layout
                        || row.6 != *block
                        || row.7.len() != axes.len()
                        || row.7[0] != axes[0]
                })
            {
                continue;
            }
            if axes.len() == 1 && group.len() != 1 {
                continue;
            }
            if axes.len() == 2 {
                // Inner loops run in ascending column order. Reversing the
                // order would change overlap priority even with equal sizes.
                let Some(columns): Option<Vec<usize>> =
                    group.iter().map(|row| row.7[1].parse().ok()).collect()
                else {
                    continue;
                };
                if columns.windows(2).any(|p| p[0] >= p[1]) {
                    continue;
                }
            }
            let suffix = kind.strip_prefix("c_triggerControlType").unwrap_or(kind);
            if matches!(suffix, "Label" | "Image")
                && (layout == "\"\""
                    || layout == &format!("\"TriggerDialogFrame/TriggerControl{suffix}Template\""))
            {
                result.templates.insert(
                    name.clone(),
                    (
                        parent.clone(),
                        kind.clone(),
                        layout.clone(),
                        *first,
                        *block,
                        axes[0].clone(),
                        group.last().unwrap().5,
                    ),
                );
            }
        }
        for (panel, host, start, block, axis) in &self.roots {
            let Some(pos) = single(&writers, host, "Dialog") else {
                continue;
            };
            if single(&writers, panel, "Control") != Some(*start)
                || !state.claimed.contains(panel)
                || pos >= *start
                || syntax.invalid.contains(host)
                || escapes(host, others)
            {
                continue;
            }
            let members: BTreeSet<_> = result
                .templates
                .iter()
                .filter(|(_, r)| &r.0 == panel && r.4 == *block && &r.5 == axis)
                .map(|(child, _)| child.clone())
                .collect();
            if members.is_empty()
                || syntax
                    .owners
                    .iter()
                    .any(|(child, _, owner)| owner == panel && !members.contains(child))
            {
                continue;
            }
            if !state.claimed.contains(host) {
                if state.guarded.get(host) != Some(host)
                    || out.claims.contains_key(&pos)
                    || out.sites.get(&pos).map(String::as_str) != Some("DialogLastCreated")
                {
                    continue;
                }
                let Some(&end) = syntax.ends.get(&pos) else {
                    continue;
                };
                out.claims.insert(pos, (end, prefix(host, "Dialog", &[])));
            }
            result
                .roots
                .insert(panel.clone(), (host.clone(), members.into_iter().collect()));
        }
        if !self.shells.is_empty() {
            self.shells(&mut result, syntax, state, out, &writers, others);
        }
        result
    }
    fn shells(
        &self,
        result: &mut Panels,
        syntax: &Syntax,
        state: &State,
        out: &Assignments,
        writers: &Writers,
        others: &[String],
    ) {
        let mut origins: HashMap<&String, Vec<&str>> = HashMap::new();
        for (field, role, owner) in &syntax.owners {
            if role == "Dialog" {
                origins.entry(field).or_default().push(owner);
            }
        }
        let mut effects = HashMap::new();
        for row in &self.effects {
            effects
                .entry(&row.0)
                .and_modify(|v| *v = None)
                .or_insert(Some(row));
        }
        'shell: for (idx, (panel, host, base, index)) in self.shells.iter().enumerate() {
            let array = format!("{base}[]");
            let cell = format!("{base}[{index}]");
            let Some((owner, children)) = result.roots.get(panel) else {
                continue;
            };
            let Some(&Some(window)) = effects.get(host) else {
                continue;
            };
            let Some(&Some(alias)) = effects.get(&array) else {
                continue;
            };
            let Some(pos) = single(writers, host, "Dialog") else {
                continue;
            };
            let Some(sources) = origins.get(host) else {
                continue;
            };
            if owner != host
                || host == base
                || sources.len() != 1
                || !sources[0].starts_with('#')
                || !origins
                    .get(&array)
                    .is_some_and(|a| a.iter().filter(|n| **n == sources[0]).count() == 1)
                || (!state.cells.contains(&cell) && !state.claimed.contains(&array))
                || (state.guarded.get(host) != Some(host) && !state.claimed.contains(host))
                || escapes(base, others)
                || syntax.invalid.contains(&array)
                || window.1 != 1
                || window.4
                || alias.4
                || window.2.iter().any(|m| {
                    !matches!(
                        m.as_str(),
                        "DialogSetVisible"
                            | "DialogIsVisible"
                            | "DialogSetSize"
                            | "DialogSetImageVisible"
                    )
                })
                || window.3.iter().any(|m| {
                    !matches!(
                        m.as_str(),
                        "DialogControlCreate" | "libNtve_gf_CreateDialogItemImage"
                    )
                })
                || alias.2.iter().any(|m| {
                    !matches!(
                        m.as_str(),
                        "DialogSetVisible"
                            | "DialogIsVisible"
                            | "DialogSetImageVisible"
                            | "EventDialogOwnerRead"
                    )
                })
            {
                continue;
            }
            let cells: Vec<_> = syntax.literals.iter().filter(|r| r.0 == array).collect();
            if writers.get(&array).map(Vec::len) != Some(cells.len())
                || cells.iter().filter(|r| &r.1 == index).count() != 1
                || cells.iter().any(|r| !out.claims.contains_key(&r.2))
                || !out.claims.contains_key(&pos)
            {
                continue;
            }
            result.shells.insert(host.clone(), (idx, cell));
            let mut plans = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, fields)| fields.first() == Some(panel));
            let Some((order, plan)) = plans.next() else {
                continue;
            };
            if plans.next().is_some()
                || plan[1..].iter().collect::<BTreeSet<_>>() != children.iter().collect()
                || plan
                    .iter()
                    .any(|key| escapes(key.split('[').next().unwrap(), others))
            {
                continue;
            }
            let mut waits = Waits::new();
            for ((callback, local), fields, _) in &syntax.borrowed {
                if fields.iter().any(|name| plan.contains(name)) {
                    if !state
                        .locals
                        .get(callback)
                        .is_some_and(|v| v.contains(local))
                    {
                        continue 'shell;
                    }
                    waits.insert((callback.clone(), local.clone()));
                }
            }
            result.plans.insert(host.clone(), (order, waits));
        }
    }
}
