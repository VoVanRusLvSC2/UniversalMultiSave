//! A layout proof is local to one publication family. A literal array
//! cell cannot certify a sibling just because their declaration is shared.
use super::Registry;
use crate::transfer::{Names, Routes};
use std::collections::{HashMap, HashSet};

/// Recovery paths are field names with simple slot selectors. Keep indices
/// out of the declaration key, but retain them for parent comparisons.
pub fn declaration(path: &str) -> String {
    let mut tail = path;
    let mut result = String::with_capacity(path.len());
    while let Some((head, rest)) = tail.split_once('[') {
        let Some((_, next)) = rest.split_once(']') else {
            break;
        };
        result.push_str(head);
        result.push_str("[]");
        tail = next;
    }
    result.push_str(tail);
    result
}

#[derive(Default)]
pub struct Anchor {
    pub site: usize,
    pub kind: String,
    pub borrowers: Vec<usize>,
    pub copied: bool,
}

pub struct Window {
    pub name: String,
    pub count: usize,
    pub writes: Vec<String>,
    pub children: bool,
    pub escaped: bool,
}

pub struct Broadcast {
    pub name: String,
    pub kind: String,
    pub chain: Vec<String>,
}

#[derive(Default)]
pub struct Layout {
    pub anchors: Vec<Anchor>,
    pub broadcasts: Vec<Broadcast>,
    pub windows: Vec<Window>,
}

impl Registry {
    pub fn anchor_types(
        &self,
        projected: &Routes,
        raw: &Routes,
        supported: &Names,
    ) -> HashMap<String, Names> {
        let mut paths = HashMap::new();
        for path in projected.keys() {
            paths
                .entry(declaration(path))
                .and_modify(|p| *p = None)
                .or_insert(Some(path));
        }
        let mut result = HashMap::new();
        let mut seen = HashSet::new();
        let ambiguous: HashSet<_> = self
            .layout
            .anchors
            .iter()
            .filter_map(|s| (!seen.insert(s.site)).then_some(s.site))
            .collect();
        for proof in &self.layout.anchors {
            if ambiguous.contains(&proof.site) {
                continue;
            }
            let Some((name, role, parent)) = self.sites.get(proof.site) else {
                continue;
            };
            let Some(host) = paths.get(name).copied().flatten() else {
                continue;
            };
            let Some(entry) = self.controls.get(name) else {
                continue;
            };
            if role != "Control"
                || parent == "?"
                || *parent != declaration(&projected[host])
                || raw.get(host) != Some(&proof.kind)
                || entry.unknown_write
                || !entry.native.is_empty()
                || entry.sites.len() != 1
                || proof.copied
                || proof.borrowers.is_empty()
            {
                continue;
            }
            if proof.borrowers.iter().all(|index| {
                let Some((child, role, owner)) = self.sites.get(*index) else {
                    return false;
                };
                let Some(path) = paths.get(child).copied().flatten() else {
                    return false;
                };
                let Some(record) = self.controls.get(child) else {
                    return false;
                };
                role == "Control"
                    && child != name
                    && owner == parent
                    && supported.contains(path)
                    && projected[path] == projected[host]
                    && record.gap(true).is_empty()
                    && record.anchors.len() == 1
                    && record.anchors.contains(name)
                    && record.sites.len() == 1
                    && raw
                        .get(path)
                        .is_some_and(|kind| record.kinds().contains(kind))
            }) {
                result.insert(name.clone(), Names::from([proof.kind.clone()]));
            }
        }
        result
    }

    pub fn broadcast_owner(
        &self,
        name: &str,
        owner: &str,
        kind: &str,
        startup: &Names,
        excluded: &Names,
        derived: bool,
    ) -> bool {
        let mut matches = self.layout.broadcasts.iter().filter(|s| s.name == name);
        let Some(site) = matches.next() else {
            return false;
        };
        if matches.next().is_some()
            || excluded.contains(name)
            || excluded.contains(owner)
            || site.kind != kind
            || !site
                .chain
                .first()
                .is_some_and(|root| startup.contains(root))
            || site.chain.iter().any(|f| excluded.contains(f))
        {
            return false;
        }
        // No global parent handle. The generated owner probe must then
        // establish consensus across all siblings on every pass.
        if derived {
            return true;
        }
        let Some(parent) = self.dialogs.get(owner) else {
            return false;
        };
        let mut surfaces = self.layout.windows.iter().filter(|w| w.name == owner);
        let Some(surface) = surfaces.next() else {
            return false;
        };
        surfaces.next().is_none()
            && !parent.unknown_write
            && !parent.destroyed
            && parent.sites.len() == 1
            && parent.sites.values().all(|v| v.starts_with('#'))
            && surface.count == 1
            && !surface.children
            && !surface.escaped
            && surface
                .writes
                .iter()
                .all(|op| matches!(op.as_str(), "DialogSetVisible" | "DialogIsVisible"))
    }
}

fn window_operation(op: &str) -> bool {
    matches!(
        op,
        "EventDialogOwnerRead"
            | "ClearDestroyedDialog"
            | "DialogIsVisible"
            | "DialogGetWidth"
            | "DialogGetHeight"
            | "DialogDestroy"
            | "DialogSetVisible"
            | "DialogSetEnabled"
            | "DialogSetImageVisible"
            | "DialogSetPosition"
            | "DialogSetSize"
            | "DialogSetFullscreen"
            | "DialogSetImage"
            | "DialogSetTransparency"
            | "DialogSetRenderPriority"
            | "DialogGetOffsetX"
            | "DialogGetOffsetY"
    )
}

pub fn isolated_windows(
    windows: &[Window],
    sites: &[(String, String, usize)],
    outside: &str,
    shadows: &Names,
    invalid: &Names,
    equivalent: &HashMap<String, usize>,
) -> Vec<(String, String)> {
    let mut origins: HashMap<&str, HashSet<usize>> = HashMap::new();
    let mut duplicates = HashSet::new();
    for (name, kind, pos) in sites {
        if kind == "Dialog" && !origins.entry(name).or_default().insert(*pos) {
            duplicates.insert(name);
        }
    }
    let mut seen = HashSet::new();
    let ambiguous: HashSet<_> = windows
        .iter()
        .filter_map(|s| (!seen.insert(&s.name)).then_some(&s.name))
        .collect();
    windows
        .iter()
        .filter_map(|record| {
            let name = &record.name;
            let root = name.split(['[', '.']).next().unwrap();
            if root.is_empty()
                || outside.contains(root)
                || shadows.contains(root)
                || invalid.contains(name)
                || invalid.contains(root)
                || record.escaped
                || duplicates.contains(name)
                || ambiguous.contains(name)
                || record.count == 0
                || record.count != equivalent.get(name).copied().unwrap_or(1)
                || origins.get(name.as_str()).map(HashSet::len) != Some(record.count)
                || !record.writes.iter().all(|s| window_operation(s))
            {
                return None;
            }
            Some((
                name.clone(),
                if record.writes.is_empty() {
                    "constructor".into()
                } else {
                    record.writes.join(",")
                },
            ))
        })
        .collect()
}
