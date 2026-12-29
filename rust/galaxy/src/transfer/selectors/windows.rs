//! Decide ownership for the whole dialog before emitting its retirement
//! function. Preflight can only represent a prefix of the creation order.
use super::{shape, Builder, Plan, Tests};
use crate::transfer::{dialogs, Names, Routes};
use std::collections::{BTreeSet, HashMap, HashSet};

pub type Family = (String, Vec<String>, Tests);
pub type Updates = (
    Vec<(usize, String)>,
    Vec<String>,
    Vec<String>,
    Vec<(String, Vec<String>)>,
);
pub struct Inputs {
    pub pending: HashMap<String, usize>,
    pub available: Names,
    pub private: Names,
    pub children: Names,
    pub includes: Names,
    pub order: Vec<String>,
    pub built: HashMap<String, Builder>,
    pub selectors: HashMap<String, Plan>,
}
pub(crate) fn same_worker(
    members: &[String],
    parent: &str,
    stages: &HashMap<&str, (&str, &str, &str, usize)>,
) -> bool {
    let mut previous = None;
    for member in members {
        let Some(&(host, trigger, owner, step)) = stages.get(member.as_str()) else {
            return false;
        };
        if host != parent
            || previous.is_some_and(|(t, o, s)| t != trigger || o != owner || s >= step)
        {
            return false;
        }
        previous = Some((trigger, owner, step));
    }
    previous.is_some()
}
impl Inputs {
    pub fn bind(
        &self,
        rows: &[String],
        candidates: Vec<Family>,
        closed: dialogs::Families,
    ) -> Updates {
        let mut stages = HashMap::new();
        let mut released = HashSet::new();
        let mut defaults = HashSet::new();
        let mut supported = HashSet::new();
        for row in rows {
            let parts: Vec<_> = row.split('\t').collect();
            match parts.as_slice() {
                ["StagedChild49", "Control", child, parent, trigger, worker, step, _] => {
                    if let Ok(pc) = step.parse::<usize>() {
                        if stages
                            .insert(*child, (*parent, *trigger, *worker, pc))
                            .is_some()
                        {
                            released.insert(*child);
                        }
                    }
                }
                ["BuilderControl49", _, child, _, _, _, writes]
                    if writes.split(',').any(|w| w == "DialogControlDestroy") =>
                {
                    released.insert(*child);
                }
                ["StagedDefault49", _, child, parent] => {
                    defaults.insert((*child, *parent));
                }
                ["Supported", "Control", child, ..] => {
                    supported.insert(*child);
                }
                _ => {}
            }
        }
        let selectors: HashMap<_, _> = self
            .selectors
            .iter()
            .map(|(path, (_, targets))| (shape(path), targets))
            .collect();
        let order: HashMap<_, _> = self
            .order
            .iter()
            .enumerate()
            .map(|(i, name)| (name, i))
            .collect();
        let mut seen = HashSet::new();
        let mut updates = Updates::default();
        for (local, (parent, members, borrows)) in candidates
            .into_iter()
            .map(|f| (false, f))
            .chain(closed.into_iter().map(|(p, m)| (true, (p, m, vec![]))))
        {
            let Some(&slot) = self.pending.get(&parent) else {
                continue;
            };
            if !seen.insert(parent.clone())
                || !self.available.contains(&parent)
                || self.private.contains(&parent) != local
                || !local && borrows.is_empty()
                || !same_worker(&members, &parent, &stages)
                || members.iter().any(|child| {
                    released.contains(child.as_str())
                        || !order.contains_key(child)
                        || !self
                            .built
                            .get(child)
                            .is_some_and(|(_, p, mode)| *p == parent && mode == "Child")
                })
                || members.windows(2).any(|w| order[&w[0]] >= order[&w[1]])
                || borrows.iter().any(|(child, source)| {
                    !members.contains(child)
                        || !selectors.get(source).is_some_and(|s| s.contains(child))
                })
            {
                continue;
            }
            if local {
                if !rows.contains(&format!("DialogLifetime\tDialog\t{parent}\tPrivate constructor, {} children, explicit absence",members.len())){continue}
                if let [child] = members.as_slice() {
                    if !defaults.contains(&(child.as_str(), parent.as_str()))
                        || !supported.contains(child.as_str())
                        || self.built[child].0 != "c_triggerControlTypeImage"
                    {
                        continue;
                    }
                }
            } else {
                let output = dialogs::retirement(
                    vec![(parent.clone(), members.clone())],
                    &self.children,
                    &self.includes,
                    &Routes::new(),
                    false,
                );
                if !output.owners.contains(&parent) {
                    continue;
                }
                updates.1.extend(output.notes);
                updates.2.extend(output.code);
            }
            let detail = if local {
                "Ordered private children"
            } else {
                "Ordered click selectors"
            };
            updates.0.push((slot,format!("Supported\tDialog\t{parent}\tPrivate window with staged child. {detail} and lifetime checked.")));
            updates.1.push(format!(
                "PrivateWindow49\tDialog\t{parent}\t{}",
                members.join(",")
            ));
            for (child, source) in borrows.into_iter().collect::<BTreeSet<_>>() {
                updates.1.push(format!(
                    "SelectorWindow49\tDialog\t{parent}\t{child}\t{source}"
                ));
            }
            updates.3.push((parent, members));
        }
        updates
    }
}
