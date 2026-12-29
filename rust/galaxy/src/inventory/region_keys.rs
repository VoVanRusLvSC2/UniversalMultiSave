//! A single ordered region namespace shared by suspended executions, live
//! fields, startup arguments and batch validation. Keys 0 and 1 are reserved.
use crate::{keys::binding_key, transfer::Names};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Startup = (String, String);
pub type Argument = (String, String, Vec<String>);
pub struct Keys {
    placed: Vec<i32>,
    pub startup: Vec<(String, String, i32)>,
}
#[derive(Default)]
pub struct Owners {
    pub startup: BTreeMap<String, String>,
    pub batches: Names,
    pub sources: BTreeMap<String, (String, Vec<i32>)>,
}

pub fn address(path: &str) -> String {
    if let Some((base, index)) = path.split_once('[') {
        if let Some(index) = index
            .strip_suffix(']')
            .filter(|s| !s.is_empty() && s.chars().all(crate::decimal))
        {
            return format!("{}_{index}", binding_key(&format!("{base}[i0]"), "region"));
        }
    }
    binding_key(path, "region")
}

impl Keys {
    pub fn new(mut placed: Vec<i32>, anchors: Vec<Startup>) -> Result<Self, String> {
        placed.sort_unstable();
        placed.dedup();
        if placed.iter().any(|id| !(0..=i32::MAX - 2).contains(id)) {
            return Err("Invalid placed region ID".into());
        }
        let mut candidate = i32::MAX;
        let mut startup = Vec::with_capacity(anchors.len());
        let mut used = HashSet::new();
        for (path, recipe) in anchors {
            if !used.insert(path.clone()) {
                return Err(format!("Duplicate startup region {path}"));
            }
            while placed.binary_search(&(candidate - 2)).is_ok() {
                candidate -= 1;
            }
            if candidate < 2 {
                return Err("No free startup region key".into());
            }
            startup.push((path, recipe, candidate));
            candidate -= 1;
        }
        Ok(Self { placed, startup })
    }

    /// Allocate every key first. Delegating a row to a union or batch owner
    /// must never renumber a later region already referenced by a wait frame.
    pub fn owners(&self, unions: &Names, mutable: &Names, arguments: Vec<Argument>) -> Owners {
        let mut out = Owners::default();
        let mut codes = HashMap::new();
        for (path, recipe, key) in &self.startup {
            if recipe.starts_with("Batch49:") {
                out.batches.insert(path.clone());
                continue;
            }
            if !unions.contains(path) {
                out.startup.insert(path.clone(), recipe.clone());
            }
            if !mutable.contains(path) {
                codes.insert(path, *key);
            }
        }
        for (slot, source, targets) in arguments {
            if targets.is_empty() || targets.len() > 64 {
                continue;
            }
            if let Some(keys) = targets
                .iter()
                .map(|name| codes.get(name).copied())
                .collect::<Option<Vec<_>>>()
            {
                out.sources.insert(slot, (source, keys));
            }
        }
        out
    }

    pub fn keys(&self) -> String {
        let mut enc = vec![];
        let mut dec = vec![];
        let mut pending = vec![];
        for (field, recipe, key) in &self.startup {
            if recipe.starts_with("Batch49:") {
                let bank = address(field);
                pending.push(format!(
                    "if (key=={key}) {{ return UMS_LoadInt(\"{bank}\")==key; }}"
                ));
            }
            enc.push(format!("    if (area=={field}) {{ return {key}; }}"));
            dec.push(format!("    if (key=={key}) {{ return {field}; }}"));
        }
        enc.extend(
            self.placed
                .iter()
                .map(|id| format!("    if (area==RegionFromId({id})) {{ return {}; }}", id + 2)),
        );
        dec.push(decoder(&self.placed, "    "));
        galaxy!("RegionKeys")
            .replace(
                "@checkDynamic",
                &format!("@checkDynamic{}", pending.join(" ")),
            )
            .replace("@regionKeys", &enc.join("\n"))
            .replace("@regionValues", &dec.join("\n"))
    }

    pub fn fields(&self) -> String {
        let keys = self
            .keys()
            .replace("@checkDynamic", "")
            .replace("UMSW_", "UMSF47_")
            .replace("uwRecentRegionKey", "uf47RecentRegionKey")
            .replace("uwRegionCursor", "uf47RegionCursor");
        galaxy!("DynamicRegions").replace("@state", "ums47")
            + &galaxy!("WaitRegionSession").replace("uw47SameBankSession", "ums47SameBankSession")
            + &keys
            + galaxy!("FieldRegions")
    }

    pub fn waits(&self) -> String {
        galaxy!("DynamicRegions").replace("@state", "uw47")
            + galaxy!("WaitRegionSession")
            + &self
                .keys()
                .replace("@checkDynamic", galaxy!("WaitRegionCheck"))
            + galaxy!("WaitRegions")
    }
}

// Balanced comparisons keep large sparse ID sets cheap. The leaf checks
// each actual ID rather than admitting every number between the extremes.
fn decoder(ids: &[i32], pad: &str) -> String {
    if ids.len() <= 6 {
        return ids
            .iter()
            .map(|id| format!("{pad}if (key=={}) {{ return RegionFromId({id}); }}", id + 2))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let (left, right) = ids.split_at(ids.len() / 2);
    let next = format!("{pad}    ");
    format!(
        "{pad}if (key<{}) {{\n{}\n{pad}}} else {{\n{}\n{pad}}}",
        right[0] + 2,
        decoder(left, &next),
        decoder(right, &next)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delegated_anchors_still_reserve_a_slot() {
        let keys = Keys::new(
            vec![i32::MAX - 2, 7, 5, 7],
            vec![
                ("area[i]".into(), "Union".into()),
                ("table[3]".into(), "Batch49:4".into()),
                ("mobile".into(), "moving".into()),
                ("fixed".into(), "constant".into()),
            ],
        )
        .unwrap();
        let owners = keys.owners(
            &Names::from(["area[i]".into()]),
            &Names::from(["mobile".into()]),
            vec![
                (
                    "good".into(),
                    "Send".into(),
                    vec!["fixed".into(), "area[i]".into()],
                ),
                (
                    "bad".into(),
                    "Send".into(),
                    vec!["fixed".into(), "mobile".into()],
                ),
            ],
        );
        assert_eq!(owners.sources["good"].1, [i32::MAX - 4, i32::MAX - 1]);
        assert!(!owners.sources.contains_key("bad"));
        assert!(!owners.startup.contains_key("area[i]"));
        let word = format!("if (key=={}) {{ return fixed; }}", i32::MAX - 4);
        for source in [keys.fields(), keys.waits()] {
            assert!(source.contains(&word));
            assert!(source.contains(&address("table[3]")));
            assert!(!source.contains("RegionFromId(6)"));
        }
    }
    #[test]
    fn reserved_or_ambiguous_keys_are_never_emitted() {
        assert!(Keys::new(vec![-1], vec![]).is_err());
        assert!(Keys::new(vec![i32::MAX - 1], vec![]).is_err());
        let pair = ("same".into(), "recipe".into());
        assert!(Keys::new(vec![], vec![pair.clone(), pair]).is_err());
    }
}
