//! Proofs for geometry passed through Galaxy helper functions. A declared
//! region argument alone does not establish that the handle cannot escape.
use crate::{
    effects::{self, Summary},
    transfer::Names,
};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone)]
pub struct Definition {
    pub name: String,
    // Functions without region parameters still shadow inherited readers.
    pub declaration: Option<(String, String, String)>,
}

pub type Shape = (String, String, Vec<String>);
pub type Forwarded = (String, String, String, Vec<String>);
pub type Argument = (String, String, Vec<String>, Vec<String>);
pub type Family = (String, Vec<String>, Vec<String>, Vec<String>);

// Extracted from NativeLib.galaxy 13f59d2533c15245778abc92a074e98a811b3e248c7089f4cb4fd76567685fcc.
// Each key includes the argument count and the zero-based region index.
pub const STOCK: [&str; 3] = [
    "libNtve_gf_HeightOfRegion/1/0",
    "libNtve_gf_UnitInRegion/2/1",
    "libNtve_gf_WidthOfRegion/1/0",
];
pub const GEOMETRY: [&str; 5] = [
    "RegionGetBoundsMin/1/0",
    "RegionGetBoundsMax/1/0",
    "RegionRandomPoint/1/0",
    "RegionContainsPoint/2/0",
    "RegionGetCenter/1/0",
];
pub const DIRECT: [&str; 2] = ["UnitGroup/5/2", "UnitCount/5/2"];

/// Propagate only from proven leaves. A cycle cannot certify itself.
pub fn readers(
    mut inherited: Names,
    definitions: &[String],
    requests: HashMap<String, Vec<String>>,
) -> Names {
    let mut counts = HashMap::<&str, usize>::new();
    for name in definitions {
        *counts.entry(name).or_default() += 1;
    }
    inherited.retain(|key| !counts.contains_key(key.split('/').next().unwrap()));
    let mut waiting = HashMap::<String, usize>::new();
    let mut users = HashMap::<String, Vec<String>>::new();
    let mut ready = Vec::new();
    for (key, needs) in requests {
        if counts.get(key.split('/').next().unwrap()) != Some(&1) {
            continue;
        }
        let missing: Names = needs
            .into_iter()
            .filter(|n| !inherited.contains(n))
            .collect();
        if missing.is_empty() {
            ready.push(key);
            continue;
        }
        waiting.insert(key.clone(), missing.len());
        for dependency in missing {
            users.entry(dependency).or_default().push(key.clone());
        }
    }
    while let Some(key) = ready.pop() {
        if !inherited.insert(key.clone()) {
            continue;
        }
        for user in users.remove(&key).unwrap_or_default() {
            let count = waiting.get_mut(&user).unwrap();
            *count -= 1;
            if *count == 0 {
                ready.push(user);
            }
        }
    }
    inherited
}

/// A worker may outlive its source array. Every producer must be private,
/// agree on the shape and have no readers outside the proven closure.
pub fn forwarded(
    shapes: Vec<Shape>,
    anchors: &Names,
    arguments: Vec<Argument>,
    shared: &Names,
    known: &Names,
) -> Vec<Forwarded> {
    let sources: HashMap<_, _> = shapes
        .into_iter()
        .filter(|(_, kind, _)| matches!(kind.as_str(), "RegionRect" | "RegionCircle"))
        .map(|(key, kind, needs)| (key, (kind, needs)))
        .collect();
    let mut edges = BTreeMap::new();
    for (alias, writer, origins, needs) in arguments {
        let Some((kind, _)) = origins.first().and_then(|path| sources.get(path)) else {
            continue;
        };
        if shared.contains(&alias)
            || shared.contains(writer.split('/').next().unwrap())
            || !needs.iter().all(|n| known.contains(n))
            || origins.iter().any(|name| {
                shared.contains(name.split(['.', '[']).next().unwrap())
                    || anchors.contains(name)
                    || !sources
                        .get(name)
                        .is_some_and(|(form, uses)| form == kind && uses.contains(&writer))
            })
        {
            continue;
        }
        edges.insert(writer, (alias, kind.clone(), origins));
    }
    // A discarded sibling can invalidate its callers. Build reverse edges
    // once instead of repeatedly scanning all surviving shapes.
    let mut users = HashMap::<String, Vec<String>>::new();
    let mut invalid = vec![];
    for (writer, (_, _, paths)) in &edges {
        for dep in paths.iter().flat_map(|name| &sources[name].1) {
            if known.contains(dep) {
                continue;
            }
            if edges.contains_key(dep) {
                users.entry(dep.clone()).or_default().push(writer.clone());
            } else {
                invalid.push(writer.clone());
            }
        }
    }
    while let Some(writer) = invalid.pop() {
        if edges.remove(&writer).is_some() {
            invalid.extend(users.remove(&writer).unwrap_or_default());
        }
    }
    edges
        .into_iter()
        .map(|(writer, (alias, form, origins))| (alias, form, writer, origins))
        .collect()
}

pub fn closed(
    rows: Vec<Family>,
    functions: Vec<Summary>,
    mut blocked: Names,
    known: &Names,
    proven: &Names,
) -> Vec<(String, Vec<String>)> {
    blocked.extend(effects::suspending(&functions));
    let mut calls = HashMap::new();
    for (name, targets, _) in functions {
        if calls.insert(name.clone(), targets).is_some() {
            blocked.insert(name);
        }
    }
    // Inside a function the actual wait flag is known. A bare call at
    // the handoff does not carry its arguments, so no such proof exists.
    let safe = |sites: &[String]| {
        if sites.iter().any(|s| {
            matches!(
                s.as_str(),
                "TransmissionSendForPlayerSelect"
                    | "TransmissionSendForPlayer"
                    | "TriggerExecute"
                    | "libNtve_gf_TriggerExecuteByName"
            )
        }) {
            return false;
        }
        let mut pending: Vec<_> = sites.iter().collect();
        let mut visited = HashSet::new();
        while let Some(name) = pending.pop() {
            if !visited.insert(name) {
                continue;
            }
            if blocked.contains(name) || name.starts_with("WaitFor") {
                return false;
            }
            if let Some(deps) = calls.get(name) {
                pending.extend(deps);
            } else if !known.contains(name) {
                return false;
            }
        }
        true
    };
    rows.into_iter()
        .filter_map(|(kind, fields, needs, sites)| {
            (needs.iter().all(|key| proven.contains(key)) && safe(&sites)).then_some((kind, fields))
        })
        .collect()
}

pub fn whole_map(names: &[String]) -> bool {
    !names.iter().any(|name| {
        matches!(
            name.as_str(),
            "RegionFromId"
                | "RegionEntireMap"
                | "RegionGetCenter"
                | "RegionRandomPoint"
                | "RegionContainsPoint"
                | "RegionGetBoundsMin"
                | "RegionGetBoundsMax"
                | "RegionGetAttachUnit"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().copied().map(String::from).collect()
    }
    #[test]
    fn only_complete_reader_chains_propagate() {
        let definitions = strings(&["A", "B", "C", "D", "D", "E", "F", "G"]);
        let requests = HashMap::from([
            ("A/1/0".into(), strings(&["B/1/0", "B/1/0"])),
            ("B/1/0".into(), strings(&["C/1/0"])),
            ("C/1/0".into(), vec![]),
            ("D/1/0".into(), vec![]),
            ("E/1/0".into(), strings(&["D/1/0"])),
            ("F/1/0".into(), strings(&["G/1/0"])),
            ("G/1/0".into(), strings(&["F/1/0"])),
        ]);
        assert_eq!(
            readers(["D/1/0".into()].into(), &definitions, requests),
            strings(&["A/1/0", "B/1/0", "C/1/0"]).into_iter().collect()
        );
    }
    #[test]
    fn opaque_sibling_invalidates_transitive_handoff() {
        let shape = |key: &str, deps: &[&str]| (key.into(), "RegionRect".into(), strings(deps));
        let bridge = |name: &str, key: &str| (name.into(), name.into(), vec![key.into()], vec![]);
        let results = forwarded(
            vec![
                shape("x", &["a", "b"]),
                shape("y", &["b", "c"]),
                shape("z", &["d"]),
            ],
            &Names::new(),
            vec![bridge("a", "x"), bridge("b", "y"), bridge("d", "z")],
            &Names::new(),
            &Names::new(),
        );
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, "d");
    }
    #[test]
    fn no_crossing_a_wait_or_unknown_body() {
        let sites = |key: &str| (key.into(), vec![], vec![], strings(&[key]));
        let result = closed(
            vec![
                sites("a"),
                sites("unknown"),
                sites("WaitForFuture"),
                sites("b"),
            ],
            vec![
                ("a".into(), strings(&["sleep"]), false),
                ("sleep".into(), vec![], true),
                ("b".into(), vec![], false),
            ],
            Names::new(),
            &["WaitForFuture".into()].into(),
            &Names::new(),
        );
        assert_eq!(result, vec![("b".into(), vec![])]);
    }
}
