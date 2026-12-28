//! Stable transfer permutations. Return source indices, never copied fields.
//! Slots unrelated to a sibling constraint retain their positions.
use super::Names;
use crate::schedule::schedule;
use std::collections::{HashMap, HashSet};
pub type Bounds = HashMap<String, (bool, bool)>;
pub type Priorities = HashMap<String, (String, i64)>;

#[derive(Default)]
pub struct Order {
    pub rows: Vec<(String, String)>,
    pub aliases: Names,
    pub derived: Names,
    pub shared: Vec<String>,
    pub presets: Vec<Vec<String>>,
    pub families: Priorities,
    pub delayed: Vec<Vec<String>>,
    pub scalar: Names,
    pub owners: Vec<(String, Vec<String>)>,
    pub panels: Priorities,
    pub groups: Vec<Vec<String>>,
    pub images: Vec<Vec<String>>,
    pub attached: Vec<String>,
}

impl Order {
    fn priorities(&self, order: &mut [usize], priorities: &Priorities) {
        if priorities.is_empty() {
            return;
        }
        let mut positions = HashMap::<&str, Vec<usize>>::new();
        for (i, &item) in order.iter().enumerate() {
            if let Some((parent, _)) = priorities.get(&self.rows[item].0) {
                if !parent.is_empty() {
                    positions.entry(parent).or_default().push(i);
                }
            }
        }
        for group in positions.values() {
            let mut ids = group.iter().map(|&i| order[i]).collect::<Vec<_>>();
            ids.sort_by_key(|&id| priorities[&self.rows[id].0].1);
            for (&slot, id) in group.iter().zip(ids) {
                order[slot] = id;
            }
        }
    }

    fn permute(
        &self,
        order: &mut [usize],
        groups: &[Vec<String>],
        delayed: bool,
    ) -> Result<(), String> {
        if groups.is_empty() {
            return Ok(());
        }
        let mut positions = HashMap::new();
        for (i, &item) in order.iter().enumerate() {
            let (path, kind) = &self.rows[item];
            if delayed && (kind != "Control" || !self.scalar.contains(path)) {
                continue;
            }
            positions.insert(path, i);
        }
        // Merge intersecting sibling sequences before applying any moves.
        // Each connected family owns only its original positions. Taking the
        // union of all slots would reorder unrelated windows.
        let mut neighbors: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut edges: HashMap<usize, Vec<String>> = HashMap::new();
        let mut roots = vec![];
        for group in groups {
            if delayed && !group.iter().all(|p| positions.contains_key(p)) {
                continue;
            }
            let slots = group
                .iter()
                .map(|p| {
                    positions
                        .get(p)
                        .copied()
                        .ok_or_else(|| format!("missing sibling {p}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            for pair in slots.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                roots.push(from);
                neighbors.entry(from).or_default().push(to);
                neighbors.entry(to).or_default().push(from);
                edges
                    .entry(to)
                    .or_default()
                    .push(self.rows[order[from]].0.clone());
            }
        }
        let mut seen = HashSet::new();
        for first in roots {
            if !seen.insert(first) {
                continue;
            }
            let mut slots = vec![first];
            let mut i = 0;
            while i < slots.len() {
                for &next in &neighbors[&slots[i]] {
                    if seen.insert(next) {
                        slots.push(next);
                    }
                }
                i += 1;
            }
            slots.sort_unstable();
            let links = slots
                .iter()
                .filter_map(|&slot| {
                    edges
                        .remove(&slot)
                        .map(|parents| (self.rows[order[slot]].0.clone(), parents))
                })
                .collect::<Vec<_>>();
            let mut indices = slots.iter().map(|&i| order[i]).collect::<Vec<_>>();
            self.topo(&mut indices, &links, true)?;
            for (dest, src) in slots.into_iter().zip(indices) {
                order[dest] = src;
            }
        }
        Ok(())
    }

    fn topo(
        &self,
        order: &mut [usize],
        dependencies: &[(String, Vec<String>)],
        preserve: bool,
    ) -> Result<(), String> {
        if dependencies.is_empty() {
            return Ok(());
        }
        let paths = order
            .iter()
            .map(|&i| self.rows[i].0.clone())
            .collect::<Vec<_>>();
        let moves = schedule(&paths, dependencies, preserve)
            .map_err(|e| format!("invalid UI dependency graph: {e:?}"))?;
        let source = order.to_vec();
        for (dest, index) in moves {
            order[dest] = source[index];
        }
        Ok(())
    }

    fn bounds(&self, order: &[usize]) -> Bounds {
        if self.families.is_empty() {
            return Bounds::new();
        }
        let mut groups = HashMap::<&str, Vec<&String>>::new();
        for &id in order {
            let (path, kind) = &self.rows[id];
            if kind != "Control" {
                continue;
            }
            if let Some((parent, _)) = self.families.get(path) {
                groups.entry(parent).or_default().push(path);
            }
        }
        let mut bounds = Bounds::new();
        for members in groups.values().filter(|m| m.len() > 1) {
            for (i, &p) in members.iter().enumerate() {
                bounds.insert(p.clone(), (i == 0, i + 1 == members.len()));
            }
        }
        bounds
    }

    pub fn indices(&self, prepare: bool) -> Result<(Vec<usize>, Bounds), String> {
        let mut order = (0..self.rows.len()).collect::<Vec<_>>();
        let rank: HashMap<_, _> = self
            .shared
            .iter()
            .enumerate()
            .map(|(i, p)| (p, i))
            .collect();
        // One stable sort, in reverse priority of the old independent passes.
        order.sort_by_key(|&i| {
            let (path, kind) = &self.rows[i];
            let stage = match kind.as_str() {
                "timer" => 0,
                "TimerWindow" => 2,
                "Control" => 3,
                _ => 1,
            };
            (
                if prepare {
                    rank.get(path).copied().unwrap_or(rank.len())
                } else {
                    0
                },
                self.derived.contains(path),
                self.aliases.contains(path),
                if prepare { stage } else { 0 },
            )
        });
        if !prepare {
            return Ok((order, Bounds::new()));
        }
        self.permute(&mut order, &self.presets, false)?;
        self.priorities(&mut order, &self.families);
        let bounds = self.bounds(&order);
        self.permute(&mut order, &self.delayed, true)?;
        self.topo(&mut order, &self.owners, true)?;
        self.priorities(&mut order, &self.panels);
        self.permute(&mut order, &self.groups, false)?;
        let edges = self
            .images
            .iter()
            .flat_map(|group| group.windows(2).map(|w| (w[1].clone(), vec![w[0].clone()])))
            .collect::<Vec<_>>();
        self.topo(&mut order, &edges, false)?;
        if !self.attached.is_empty() {
            let suffix: HashMap<_, _> = self
                .attached
                .iter()
                .enumerate()
                .map(|(i, p)| (p, i + 1))
                .collect();
            order.sort_by_key(|&i| suffix.get(&self.rows[i].0).copied().unwrap_or_default());
        }
        Ok((order, bounds))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_children_keep_their_slot() {
        let mut plan = Order::default();
        for p in ["right", "other", "left"] {
            plan.rows.push((p.into(), "Control".into()));
        }
        plan.rows.push(("time".into(), "timer".into()));
        plan.families.insert("left".into(), ("w".into(), 0));
        plan.families.insert("right".into(), ("w".into(), 1));
        let (order, limits) = plan.indices(true).unwrap();
        assert_eq!(order, [3, 2, 1, 0]);
        assert_eq!(limits["left"], (true, false));
        assert_eq!(limits["right"], (false, true));
        assert_eq!(plan.indices(false).unwrap().0, [0, 1, 2, 3]);
    }
    #[test]
    fn combine_overlapping_groups_without_stealing_slots() {
        let mut plan = Order::default();
        for p in ["z", "other", "a", "b", "p", "q"] {
            plan.rows.push((p.into(), "Control".into()));
        }
        for (a, b) in [("a", "b"), ("b", "z"), ("q", "p")] {
            plan.presets.push(vec![a.into(), b.into()]);
        }
        assert_eq!(plan.indices(true).unwrap().0, [2, 1, 3, 0, 5, 4]);
        plan.presets.push(vec!["z".into(), "a".into()]);
        assert!(plan.indices(true).is_err());
    }
    #[test]
    fn malformed_groups_cannot_duplicate_or_drop_fields() {
        let mut plan = Order::default();
        plan.rows.push(("button".into(), "Control".into()));
        plan.presets.push(vec!["button".into(), "button".into()]);
        assert!(plan.indices(true).is_err());
    }
}
