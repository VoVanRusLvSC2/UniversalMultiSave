//! Verify every writer of a live control family before assigning a codec.
//! Multiple writers need a disjoint slot proof, exclusive branches, or an
//! explicit handoff of the overwritten handle.
use super::{
    linked::{Edge, Fixed, Graph},
    profiles::Meter,
    Axes, Names,
};
use std::collections::{HashMap, HashSet};

const BUTTON: &str = "c_triggerControlTypeButton";
const BAR: &str = "c_triggerControlTypeProgressBar";
type Slot = Vec<String>;

#[derive(Default)]
pub struct Writers {
    pub bands: Vec<(usize, String, u32, u32)>,
    pub rows: Vec<(usize, String, Slot)>,
    pub anchors: Vec<Edge>,
    pub replacements: HashSet<usize>,
    pub seat_pairs: HashSet<(usize, usize)>,
    pub seat_meters: HashSet<usize>,
    pub builders: Names,
    pub stock: Names,
    pub effects: HashMap<String, Vec<Effects>>,
    pub fixed: Fixed,
}
pub struct Effects {
    pub makers: Vec<String>,
    pub writes: Names,
    pub events: bool,
    pub escaped: bool,
    pub baseline: Names,
}

pub type Claim = (String, String, Option<Vec<Slot>>);

fn cursor(value: &str) -> bool {
    let mut chars = value.bytes();
    chars
        .next()
        .is_some_and(|c| c == b'_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == b'_' || c.is_ascii_alphanumeric())
}

/// Only columns that are literal in *all* assignments can separate writers.
fn distinct(slots: &[Slot], bounds: &Axes) -> bool {
    if bounds.is_empty() || slots.is_empty() {
        return false;
    }
    let mut fixed = vec![true; bounds.len()];
    for slot in slots {
        if slot.len() != bounds.len() {
            return false;
        }
        for (i, key) in slot.iter().enumerate() {
            if cursor(key) {
                fixed[i] = false;
                continue;
            }
            let (Ok(index), Ok(bound)) = (key.parse::<u32>(), bounds[i].1.parse::<u32>()) else {
                return false;
            };
            if key.len() > 9 || index.to_string() != *key || index >= bound {
                return false;
            }
        }
    }
    let columns: Vec<_> = fixed
        .iter()
        .enumerate()
        .filter_map(|(i, &ok)| ok.then_some(i))
        .collect();
    let mut seen = HashSet::new();
    slots
        .iter()
        .all(|slot| seen.insert(columns.iter().map(|&i| &slot[i]).collect::<Vec<_>>()))
}

#[derive(Default)]
struct Family {
    order: Vec<usize>,
    sites: HashSet<usize>,
    slots: Vec<Slot>,
    first: usize,
    native: String,
    conflict: bool,
}

impl Writers {
    // A literal header and an editor-generated row loop often publish the
    // same native kind. Keep a single kind only for a complete partition.
    // Unknown, repeated or overlapping writers still require a handoff.
    fn partitioned(&self, family: &Family, axes: &Axes) -> bool {
        let [(_, size)] = axes.as_slice() else {
            return false;
        };
        let Ok(size) = size.parse::<u32>() else {
            return false;
        };
        if family.first != family.slots.len()
            || !matches!(
                family.native.strip_prefix("c_triggerControlType"),
                Some("Label" | "Button" | "Image")
            )
        {
            return false;
        }
        let mut ranges = Vec::new();
        for (site, slot) in family.order.iter().zip(&family.slots) {
            let [index] = slot.as_slice() else {
                return false;
            };
            let mut bands = self.bands.iter().filter(|row| row.0 == *site);
            if let Some((_, axis, lo, hi)) = bands.next() {
                if axis != index || !cursor(axis) || bands.next().is_some() || lo > hi {
                    return false;
                }
                ranges.push((*lo, *hi));
            } else if let Ok(i) = index.parse::<u32>() {
                if i.to_string() != *index {
                    return false;
                }
                ranges.push((i, i));
            } else {
                return false;
            }
        }
        ranges.sort_unstable();
        let mut next = 0;
        for (low, high) in ranges {
            if low != next || high >= size {
                return false;
            }
            next = high + 1;
        }
        next == size
    }

    fn progress(&self, field: &str, path: &str, owner: &str, axes: &Axes, family: &Family) -> bool {
        if family.sites.len() != 1 {
            return false;
        }
        let Some([effect]) = self.effects.get(field).map(Vec::as_slice) else {
            return false;
        };
        let profile = if axes.is_empty() {
            if !self.builders.contains(owner) || owner.contains('[') || path.contains('[') {
                return false;
            }
            Meter::Projected
        } else {
            let shared = self.builders.contains(owner)
                && !owner.contains('[')
                && effect.writes.contains("DialogControlSetVisible");
            if !family.sites.is_subset(&self.seat_meters)
                || !shared && (self.builders.contains(owner) || !owner.ends_with("[i0]"))
                || !path.ends_with("[i0]")
                || axes.len() != 1
            {
                return false;
            }
            Meter::Seat
        };
        profile.accepts(
            &effect.makers,
            &effect.writes,
            effect.events,
            effect.escaped,
            &effect.baseline,
        )
    }

    fn exclusive(&self, family: &Family) -> bool {
        let [a, b] = family.slots.as_slice() else {
            return false;
        };
        if a != b || family.native != BUTTON {
            return false;
        }
        let mut ids = family.sites.iter().copied();
        let (Some(i), Some(j)) = (ids.next(), ids.next()) else {
            return false;
        };
        self.seat_pairs.contains(&(i.min(j), i.max(j)))
    }

    pub fn classify(mut self, graph: &Graph) -> Result<Vec<Claim>, String> {
        let mut anchors: HashMap<usize, Vec<&Edge>> = HashMap::new();
        for edge in &self.anchors {
            anchors.entry(edge.0).or_default().push(edge);
        }
        let counts = graph.counts(false);
        let mut families = HashMap::<&str, Family>::new();
        let mut order = vec![];
        for (i, native, slot) in self.rows.drain(..) {
            let (name, role) = graph.sites.get(i).ok_or("invalid control writer index")?;
            let Some(path) = graph.paths.get(name) else {
                continue;
            };
            if role != "Control" {
                continue;
            }
            let owner = graph.owners.get(path).ok_or("missing control owner")?;
            if let Some(targets) = anchors.get(&i) {
                // A split builder can remove even a known layout anchor.
                if self.builders.contains(owner)
                    || targets.iter().any(|edge| {
                        if self.stock.contains(&edge.1) {
                            return false;
                        }
                        let Some(target) = graph.paths.get(&edge.1) else {
                            return true;
                        };
                        graph.owners.get(target) != Some(owner)
                            || graph.dimensions.get(target) != graph.dimensions.get(path)
                                && !self.fixed.contains_key(*edge)
                    })
                {
                    continue;
                }
            }
            let family = families.entry(name).or_insert_with(|| {
                order.push(name.as_str());
                Family {
                    native: native.clone(),
                    ..Default::default()
                }
            });
            // The number of records alone cannot detect a duplicate that
            // replaced evidence for a different allocation.
            if native != family.native || !family.sites.insert(i) {
                family.conflict = true;
            }
            if !self.replacements.contains(&i) {
                family.first += 1;
            }
            family.order.push(i);
            family.slots.push(slot);
        }
        let empty = Axes::new();
        let mut claims = vec![];
        for name in order {
            let f = families.remove(name).unwrap();
            if f.conflict || counts[name] != f.sites.len() {
                continue;
            }
            let path = &graph.paths[name];
            let owner = &graph.owners[path];
            let axes = graph.dimensions.get(path).unwrap_or(&empty);
            if f.native == BAR && !self.progress(name, path, owner, axes, &f) {
                continue;
            }
            if f.native == "c_triggerControlTypeEditBox" {
                let Some([effect]) = self.effects.get(name).map(Vec::as_slice) else {
                    continue;
                };
                if f.sites.len() != 1
                    || !axes.is_empty()
                    || effect.makers != ["DialogControlCreate"]
                    || effect.events
                    || effect.escaped
                    || !effect
                        .baseline
                        .contains("libNtve_gf_SetDialogItemEditorValue")
                    || !super::profiles::direct_edit_contract(&effect.writes)
                {
                    continue;
                }
            }
            let mut handoff = None;
            if f.slots.len() > 1 {
                let dynamic = !axes.is_empty()
                    && f.slots
                        .iter()
                        .all(|s| s.len() == axes.len() && s.iter().all(|key| cursor(key)));
                let repeated = f.first <= 1 && dynamic;
                let exclusive = dynamic && axes.len() == 1 && self.exclusive(&f);
                if !repeated
                    && !exclusive
                    && !distinct(&f.slots, axes)
                    && !self.partitioned(&f, axes)
                {
                    if !dynamic
                        || axes.len() != 1
                        || self.builders.contains(owner)
                        || f.first == f.slots.len()
                        || f.native != BUTTON
                    {
                        continue;
                    }
                    handoff = Some(f.slots);
                }
            }
            claims.push((path.clone(), f.native, handoff));
        }
        Ok(claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_partition_requires_a_unique_bounded_witness_for_every_dynamic_site() {
        let path = "widgets[i0]".to_string();
        let name = "widgets[]".to_string();
        let graph = Graph {
            sites: vec![(name.clone(), "Control".into()); 2],
            paths: HashMap::from([(name, path.clone())]),
            owners: HashMap::from([(path.clone(), "dialog".into())]),
            dimensions: HashMap::from([(path, vec![("i0".into(), "7".into())])]),
            ..Graph::default()
        };
        let plan = || Writers {
            rows: vec![
                (1, "c_triggerControlTypeLabel".into(), vec!["i".into()]),
                (0, "c_triggerControlTypeLabel".into(), vec!["0".into()]),
            ],
            bands: vec![(1, "i".into(), 1, 6)],
            ..Writers::default()
        };
        assert_eq!(plan().classify(&graph).unwrap().len(), 1);
        for (site, index, lo, hi) in [
            (0, "i", 1, 6),
            (1, "j", 1, 6),
            (1, "i", 0, 6),
            (1, "i", 2, 6),
            (1, "i", 1, 7),
            (1, "i", 1, 5),
            (1, "i", 6, 1),
        ] {
            let mut invalid = plan();
            invalid.bands = vec![(site, index.into(), lo, hi)];
            assert!(invalid.classify(&graph).unwrap().is_empty());
        }
        let mut invalid = plan();
        invalid.bands.extend_from_within(..);
        assert!(invalid.classify(&graph).unwrap().is_empty());
        let mut invalid = plan();
        invalid.rows[1].1 = BUTTON.into();
        assert!(invalid.classify(&graph).unwrap().is_empty());
        let mut invalid = plan();
        invalid.replacements.insert(1);
        assert!(invalid.classify(&graph).unwrap().is_empty());
    }

    fn slot(a: &str, b: &str) -> Slot {
        vec![a.into(), b.into()]
    }
    #[test]
    fn only_a_common_static_column_can_separate_rows() {
        let axes = vec![("i0".into(), "8".into()), ("i1".into(), "5".into())];
        assert!(distinct(&[slot("p", "1"), slot("q", "4")], &axes));
        for other in [
            slot("q", "1"),
            slot("1", "q"),
            slot("p", "05"),
            slot("p", "5"),
            slot("p", "-1"),
        ] {
            assert!(!distinct(&[slot("p", "1"), other], &axes));
        }
    }
    #[test]
    fn explicit_handoff_required_and_duplicate_sites_rejected() {
        let name = "widget[]".to_owned();
        let path = "widget[i0]".to_owned();
        let graph = Graph {
            sites: vec![(name.clone(), "Control".into()); 3],
            paths: HashMap::from([(name, path.clone())]),
            owners: HashMap::from([(path.clone(), "parent".into())]),
            dimensions: HashMap::from([(path, vec![("i0".into(), "8".into())])]),
            ..Graph::default()
        };
        let build = |third| Writers {
            rows: [0, 1, third]
                .into_iter()
                .map(|i| (i, BUTTON.into(), vec!["p".into()]))
                .collect(),
            replacements: HashSet::from([0]),
            ..Writers::default()
        };
        assert!(build(2).classify(&graph).unwrap()[0].2.is_some());
        assert!(build(1).classify(&graph).unwrap().is_empty());
    }
}
