//! Match immutable startup hooks and private-window constructor sites.
//! Commit plans in Recovery order for reproducible signature generation.
use super::live_owners::children::Origins;
use super::{shape, Names, Routes};
use std::collections::{HashMap, HashSet};

pub struct Private {
    pub owner: String,
    pub helper: String,
    pub chain: Vec<String>,
    pub recipe: String,
    pub image: bool,
    pub origins: Vec<usize>,
}
pub struct Windows {
    pub owners: Routes,
    pub known: Names,
    pub eligible: Names,
    pub occupied: Names,
    pub external: Names,
    pub offsets: Origins,
}

#[derive(Default)]
pub struct Changes {
    pub windows: Vec<(String, String, bool)>,
    pub hooks: Vec<(String, String, bool, bool)>,
    pub updates: Vec<(usize, String)>,
    pub notes: Vec<String>,
}

impl Windows {
    pub fn bind(mut self, windows: Vec<Private>, rows: &[String]) -> Changes {
        let mut out = Changes::default();
        let mut seen = HashSet::new();
        let duplicates = windows
            .iter()
            .filter_map(|w| (!seen.insert(w.owner.as_str())).then_some(w.owner.clone()))
            .collect::<Names>();
        for Private {
            owner,
            helper,
            recipe,
            image,
            chain,
            mut origins,
        } in windows
        {
            if duplicates.contains(&owner)
                || !self.eligible.contains(&owner)
                || self.occupied.contains(&owner)
                || [&owner, &helper]
                    .into_iter()
                    .chain(&chain)
                    .any(|s| self.external.contains(s))
            {
                continue;
            }
            let mut children = self
                .owners
                .iter()
                .filter_map(|(p, d)| (d == &owner).then_some(p))
                .collect::<Vec<_>>();
            if children.is_empty() || children.len() != origins.len() {
                continue;
            }
            children.sort_unstable();
            // The aggregate count is insufficient: two aliases for one child
            // cannot prove that the other child is independently allocated.
            let mut actual = vec![];
            for path in &children {
                let key = shape(path);
                if self.known.contains(*path)
                    && !self
                        .external
                        .contains(key.split(['[', '.']).next().unwrap())
                {
                    if let Some([at]) = self.offsets.get(&key).map(Vec::as_slice) {
                        actual.push(*at);
                    }
                }
            }
            actual.sort_unstable();
            origins.sort_unstable();
            if actual != origins || actual.windows(2).any(|w| w[0] == w[1]) {
                continue;
            }
            for path in &children {
                out.notes
                    .push(format!("SplitChild48\tControl\t{path}\t{owner}"));
            }
            let count = children.len();
            out.notes.push(format!(
                "StartupWindow48\tDialog\t{owner}\t{helper}\t{count}"
            ));
            let prefix = format!("Partial\tDialog\t{owner}\t");
            for (i, line) in rows.iter().enumerate() {
                if line.starts_with(&prefix) {
                    out.updates.push((i,format!("{prefix}Recreate private startup window and {count} typed child fields. Template appearance and input require verification.")));
                }
            }
            self.occupied.insert(owner.clone());
            out.windows.push((owner, recipe, image));
        }
        out
    }
}

pub struct Position {
    pub field: String,
    pub path: String,
    pub writes: usize,
    pub callback: String,
    pub trigger: String,
    pub sized: bool,
}
pub struct Hooks {
    pub positions: Vec<Position>,
    pub bindings: HashMap<String, (String, String)>,
    pub excluded: Names,
    pub triggers: Routes,
}

impl Hooks {
    fn accepted(&self) -> impl Iterator<Item = (&Position, bool)> {
        let mut seen = HashSet::new();
        let dup = self
            .positions
            .iter()
            .filter_map(|s| (!seen.insert(&s.field)).then_some(&s.field))
            .collect::<HashSet<_>>();
        self.positions.iter().filter_map(move |p| {
            if dup.contains(&p.field)
                || self.excluded.contains(p.field.split('.').next()?)
                || self.triggers.get(&p.trigger) != Some(&p.callback)
            {
                return None;
            }
            let (kind, layout) = self.bindings.get(&p.field)?;
            let button = kind == "c_triggerControlTypeButton" && !p.sized;
            (layout == &p.path && (kind == "c_triggerControlTypePanel" || button))
                .then_some((p, button))
        })
    }
    pub fn stationary(&self) -> Names {
        self.accepted()
            .filter_map(|(p, button)| {
                (!button && !p.sized && p.writes == 0).then_some(p.field.clone())
            })
            .collect()
    }
    pub fn geometry(&self, moved: &Names, rows: &[String]) -> Changes {
        let mut out = Changes::default();
        for (p, button) in self.accepted() {
            let Position {
                field,
                path,
                writes,
                sized,
                ..
            } = p;
            if *writes == 0 || !moved.contains(field) {
                continue;
            }
            let prefix = format!("Partial\tControl\t{field}\tStock layout with 1 binding rules.");
            let mut unique = rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.starts_with(&prefix));
            let (Some((i, _)), None) = (unique.next(), unique.next()) else {
                continue;
            };
            let kind = if button { "button" } else { "panel" };
            let props = if *sized {
                "position and size"
            } else {
                "position only"
            };
            out.updates.push((i,format!("Supported\tControl\t{field}\tStartup {kind}, {props} ({writes} writes). Path, type and per-player geometry checked. Engine template internals excluded.")));
            out.notes
                .push(format!("StartupPosition48\tControl\t{field}\t{path}"));
            if *sized {
                out.notes
                    .push(format!("StartupSize49\tControl\t{field}\t{path}"));
            }
            out.hooks
                .push((field.clone(), path.clone(), *sized, button));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_origin_for_each_named_child() {
        let window = |offsets| Windows {
            owners: Routes::from([("a".into(), "frame".into()), ("b".into(), "frame".into())]),
            known: Names::from(["a".into(), "b".into()]),
            eligible: Names::from(["frame".into()]),
            occupied: Names::new(),
            external: Names::new(),
            offsets,
        };
        let spec = || Private {
            owner: "frame".into(),
            helper: "create".into(),
            chain: vec![],
            recipe: "create();".into(),
            image: false,
            origins: vec![10, 30],
        };
        let clean = || {
            window(Origins::from([
                ("a".into(), vec![30]),
                ("b".into(), vec![10]),
            ]))
        };
        assert_eq!(clean().bind(vec![spec()], &[]).windows.len(), 1);
        assert!(clean().bind(vec![spec(), spec()], &[]).windows.is_empty());
        let alias = window(Origins::from([("a".into(), vec![10, 30])]));
        assert!(alias.bind(vec![spec()], &[]).windows.is_empty());
    }
}
