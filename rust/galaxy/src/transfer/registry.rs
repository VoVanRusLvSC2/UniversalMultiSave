//! Allocation evidence belongs to a single Recovery tree. Site indices
//! identify publications. They are never compared across includes.
pub mod audit;
pub mod coverage;
pub mod cursor;
pub mod factories;
pub mod labels;
pub mod layout;
pub mod lists;
pub mod packed;
pub mod subscriptions;
use super::Names;
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Sites = Vec<(String, String, String)>;

#[derive(Default, Clone)]
pub struct Evidence {
    pub sites: BTreeMap<usize, String>,
    pub native: BTreeMap<usize, Names>,
    pub repeated: bool,
    pub registrations: Vec<usize>,
    pub anchors: Names,
    pub retirements: Vec<String>,
    pub unknown_write: bool,
    pub destroyed: bool,
}

impl Evidence {
    pub fn kinds(&self) -> Names {
        self.native.values().flatten().cloned().collect()
    }
    pub fn gap(&self, owner: bool) -> &'static str {
        if self.unknown_write {
            return "unknown-write";
        }
        if self.sites.is_empty() {
            return if owner {
                "no-publication"
            } else {
                "unknown-write"
            };
        }
        if owner && self.sites.values().any(|name| name == "?") {
            return "unresolved-owner";
        }
        if self.repeated
            || self
                .sites
                .keys()
                .any(|s| self.native.get(s).map(Names::len) != Some(1))
        {
            return "untyped-site";
        }
        if self.kinds().len() != 1 {
            return "mixed-types";
        }
        ""
    }
    fn unique_registrations(&self, count: usize) -> bool {
        count > 0
            && self.registrations.len() == count
            && self.registrations.iter().collect::<HashSet<_>>().len() == count
    }
    pub fn sequence(&self, parent: &str, indices: &[usize], native: &str) -> bool {
        self.gap(true).is_empty()
            && self.anchors.is_empty()
            && !self.destroyed
            && self.retirements.is_empty()
            && self.kinds().contains(native)
            && self.sites.values().all(|s| s == parent)
            && self.sites.len() == indices.len()
            && self.sites.keys().copied().eq(indices
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>())
            && self.unique_registrations(indices.len())
    }
}

#[derive(Default)]
pub struct Inventory {
    pub layout: layout::Layout,
    pub sites: Sites,
    pub native: Vec<(usize, String)>,
    pub anchors: Vec<(usize, String)>,
    pub registrations: Vec<(String, String, usize)>,
    pub unbound: Vec<(String, usize)>,
    pub writes: Names,
    pub destroyed: Names,
    pub retirements: Vec<(String, String)>,
}

pub type Objects = BTreeMap<String, Evidence>;
#[derive(Default)]
pub struct Registry {
    pub(crate) sites: Sites,
    layout: layout::Layout,
    pub controls: Objects,
    pub dialogs: Objects,
    children: HashMap<String, Names>,
    unbound: HashMap<String, HashSet<usize>>,
    // Track owners of aliases once so checking all windows is linear.
    aliases: HashMap<String, Names>,
}

impl Inventory {
    pub fn compile(self) -> Result<Registry, String> {
        let mut registry = Registry::default();
        for (i, (name, role, parent)) in self.sites.iter().enumerate() {
            let objects = match role.as_str() {
                "Control" => {
                    registry
                        .children
                        .entry(parent.clone())
                        .or_default()
                        .insert(name.clone());
                    &mut registry.controls
                }
                "Dialog" => {
                    registry
                        .aliases
                        .entry(parent.clone())
                        .or_default()
                        .insert(name.clone());
                    &mut registry.dialogs
                }
                _ => continue,
            };
            objects
                .entry(name.clone())
                .or_default()
                .sites
                .insert(i, parent.clone());
        }
        for (i, kind) in self.native {
            let (name, role, _) = self
                .sites
                .get(i)
                .ok_or("invalid control registration index")?;
            if role != "Control" {
                continue;
            }
            let obj = registry.controls.entry(name.clone()).or_default();
            let types = obj.native.entry(i).or_default();
            obj.repeated |= !types.is_empty();
            types.insert(kind);
        }
        for (i, anchor) in self.anchors {
            let (name, _, _) = self.sites.get(i).ok_or("invalid control anchor index")?;
            registry
                .controls
                .entry(name.clone())
                .or_default()
                .anchors
                .insert(anchor);
        }
        for (name, role, pos) in self.registrations {
            let objects = match role.as_str() {
                "Control" => &mut registry.controls,
                "Dialog" => &mut registry.dialogs,
                _ => continue,
            };
            objects.entry(name).or_default().registrations.push(pos);
        }
        for (owner, pos) in self.unbound {
            registry.unbound.entry(owner).or_default().insert(pos);
        }
        for objects in [&mut registry.controls, &mut registry.dialogs] {
            for (name, obj) in objects.iter_mut() {
                let root = name.split(['.', '[']).next().unwrap();
                obj.unknown_write = self.writes.contains(name) || self.writes.contains(root);
                obj.destroyed = self.destroyed.contains(name);
            }
            for (name, action) in &self.retirements {
                if let Some(obj) = objects.get_mut(name) {
                    obj.retirements.push(action.clone());
                }
            }
        }
        registry.sites = self.sites;
        registry.layout = self.layout;
        Ok(registry)
    }
}

impl Registry {
    /// An atomic rebuild may retire the entire parent, but a surviving
    /// child or an unclaimed anonymous cursor would escape the transaction.
    pub fn private(
        &self,
        key: &str,
        members: Vec<String>,
        claimed: &HashSet<usize>,
        publications: &HashMap<String, usize>,
    ) -> bool {
        let Some(window) = self.dialogs.get(key) else {
            return false;
        };
        if window.unknown_write || window.sites.len() != 1 || !window.unique_registrations(1) {
            return false;
        }
        let cursor = window.sites.values().next().unwrap();
        if !cursor.starts_with('#') {
            return false;
        }
        let grouped = !publications.is_empty();
        if window.destroyed
            && (!grouped
                || window.retirements.is_empty()
                || window.retirements.iter().any(|a| a != "DialogDestroy"))
        {
            return false;
        }
        let count = members.len();
        let members: Names = members.into_iter().collect();
        if members.len() != count || members.contains(key) {
            return false;
        }
        for name in &members {
            let Some(child) = self.controls.get(name) else {
                return false;
            };
            let count = publications.get(name).copied().unwrap_or(1);
            if child.unknown_write || child.destroyed || !child.unique_registrations(count) {
                return false;
            }
            if grouped
                && (child.sites.len() != count
                    || child.sites.values().any(|p| p != key && p != cursor)
                    || !child.retirements.is_empty())
            {
                return false;
            }
        }
        [key, cursor.as_str()].into_iter().all(|owner| {
            self.children
                .get(owner)
                .is_none_or(|children| children.is_subset(&members))
                && self
                    .unbound
                    .get(owner)
                    .is_none_or(|positions| positions.is_subset(claimed))
                && self
                    .aliases
                    .get(owner)
                    .is_none_or(|aliases| aliases.iter().all(|alias| alias == key))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn child() -> (String, String, String) {
        ("c".into(), "Control".into(), "d".into())
    }
    fn panel() -> Inventory {
        Inventory {
            sites: vec![("d".into(), "Dialog".into(), "#1".into()), child(), child()],
            native: vec![(1, "Button".into()), (2, "Button".into())],
            registrations: vec![
                ("d".into(), "Dialog".into(), 10),
                ("c".into(), "Control".into(), 13),
                ("c".into(), "Control".into(), 22),
            ],
            ..Default::default()
        }
    }
    #[test]
    fn sequence_requires_all_distinct_sites() {
        let registry = panel().compile().unwrap();
        let evidence = &registry.controls["c"];
        assert!(evidence.sequence("d", &[2, 1], "Button"));
        assert!(!evidence.sequence("d", &[1, 1], "Button"));
        assert!(!evidence.sequence("d", &[2, 1], "Label"));
    }
    #[test]
    fn duplicate_registration_or_escaped_child_blocks_atomic_rebuild() {
        let private = |inventory: Inventory| {
            inventory.compile().unwrap().private(
                "d",
                vec!["c".into()],
                &HashSet::new(),
                &HashMap::from([("c".into(), 2)]),
            )
        };
        assert!(private(panel()));
        let mut inventory = panel();
        inventory.registrations[2].2 = 13;
        assert!(!private(inventory));
        let mut inventory = panel();
        inventory.unbound.push(("#1".into(), 42));
        assert!(!private(inventory));
        let mut inventory = panel();
        inventory
            .sites
            .push(("other".into(), "Dialog".into(), "#1".into()));
        assert!(!private(inventory));
    }
}
