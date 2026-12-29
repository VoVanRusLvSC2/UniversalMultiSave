//! Handle type and array boundaries belong to one file. A declaration with
//! an unresolved bound is still an array and must never become a scalar.
use super::{Names, Publication};
use crate::{declarations::extent, tokens, transfer::Routes};
use std::collections::{BTreeMap, HashMap};
pub type Dimensions = BTreeMap<String, Vec<usize>>;
pub type Counts = HashMap<String, usize>;
pub type Cells = Vec<(String, BTreeMap<String, usize>)>;
pub type Range = (Vec<String>, i64, i64);

pub struct Type {
    pub name: String,
    pub dims: Vec<String>,
}
#[derive(Default)]
pub struct Handles {
    pub globals: HashMap<String, Type>,
    pub fields: HashMap<(String, String), Type>,
    pub whole: Names,
    pub unsafe_names: Names,
    pub constants: HashMap<String, i64>,
}
impl Handles {
    fn leaf(&self, path: &str) -> Option<&Type> {
        let leaf = path.strip_suffix("[]").unwrap_or(path);
        let leaf = leaf.strip_suffix("[]").unwrap_or(leaf);
        if leaf.contains('[')
            || self.unsafe_names.contains(leaf)
            || self.unsafe_names.contains(path)
        {
            return None;
        }
        let mut parts = leaf.split('.');
        let root = parts.next()?;
        if self.unsafe_names.contains(root) || (leaf != root && self.whole.contains(root)) {
            return None;
        }
        let mut ty = self.globals.get(root)?;
        let mut prefix = root.to_owned();
        for part in parts {
            if !ty.dims.is_empty() || self.unsafe_names.contains(&prefix) {
                return None;
            }
            ty = self.fields.get(&(ty.name.clone(), part.into()))?;
            prefix.push('.');
            prefix.push_str(part);
        }
        (ty.name == "int").then_some(ty)
    }
    pub fn resolve(
        &self,
        candidates: &Names,
        records_only: bool,
    ) -> Result<(Dimensions, usize), String> {
        let mut cache = HashMap::new();
        let mut result = Dimensions::new();
        for path in candidates {
            let Some(ty) = self.leaf(path) else { continue };
            if records_only && (!ty.dims.is_empty() || !path.contains('.') || path.contains('[')) {
                continue;
            }
            let mut dims = vec![];
            for expr in &ty.dims {
                let value = if let Some(value) = cache.get(expr) {
                    *value
                } else {
                    let terms = tokens(expr)
                        .map(|t| t.map(|v| v.text))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|e| e.to_string())?;
                    let value = extent(&terms, |k| self.constants.get(k).copied())
                        .unwrap_or_default() as usize;
                    cache.insert(expr, value);
                    value
                };
                dims.push(value);
            }
            result.insert(path.clone(), dims);
        }
        Ok((result, cache.len()))
    }
}

/// Keep controls atomic. A dialog array can have independent windows.
pub fn literal_cells(
    literals: Vec<Publication>,
    dims: &Dimensions,
    counts: &Counts,
    observed: &Routes,
) -> Cells {
    let mut order = vec![];
    let mut groups = HashMap::<String, BTreeMap<String, usize>>::new();
    for (field, slot, _) in literals {
        let Some(base) = field.strip_suffix("[]") else {
            continue;
        };
        let Some([size]) = dims.get(&field).map(Vec::as_slice) else {
            continue;
        };
        let Ok(value) = slot.parse::<usize>() else {
            continue;
        };
        if slot.len() > 10 || value >= *size || value.to_string() != slot {
            continue;
        }
        let name = format!("{base}[{slot}]");
        if !groups.contains_key(&field) {
            order.push(field.clone());
        }
        *groups.entry(field).or_default().entry(name).or_default() += 1;
    }
    let mut cells = vec![];
    for name in order {
        let slots = groups.remove(&name).unwrap();
        let count = counts.get(&name).copied().unwrap_or_default();
        if slots.values().sum::<usize>() == count
            && (observed.get(&name).is_some_and(|k| k == "Dialog") || slots.len() == count)
        {
            cells.push((name, slots));
        }
    }
    cells
}
pub fn loop_members(
    groups: Vec<Range>,
    extra: Vec<String>,
    leaves: &Dimensions,
    counts: &Counts,
    observed: &Routes,
) -> Option<Vec<String>> {
    if groups.is_empty() {
        return None;
    }
    let mut members = vec![];
    for (axes, low, high) in groups {
        if low < 0 || low >= high || high > 512 {
            return None;
        }
        for axis in axes {
            let name = format!("{axis}[]");
            let [extent] = leaves.get(&name)?.as_slice() else {
                return None;
            };
            if *extent < high as usize {
                return None;
            }
            members.push(name);
        }
    }
    for field in extra {
        if !leaves.get(&field)?.is_empty() {
            return None;
        }
        members.push(field);
    }
    if members
        .iter()
        .all(|n| counts.get(n) == Some(&1) && observed.get(n).is_some_and(|k| k == "Control"))
    {
        Some(members)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unresolved_axis_and_shared_expression_stay_local() {
        let mut world = Handles::default();
        world.constants.insert("N".into(), 2);
        world.globals.insert(
            "w".into(),
            Type {
                name: "int".into(),
                dims: vec!["N+1".into(), "N+1".into()],
            },
        );
        world.globals.insert(
            "x".into(),
            Type {
                name: "int".into(),
                dims: vec!["unknown".into()],
            },
        );
        let names = Names::from(["w[][]".into(), "x[]".into()]);
        let (dims, computed) = world.resolve(&names, false).unwrap();
        assert_eq!(computed, 2);
        assert_eq!(dims["w[][]"], [3, 3]);
        assert_eq!(dims["x[]"], [0]);
        world.constants.insert("N".into(), 7);
        assert_eq!(world.resolve(&names, false).unwrap().0["w[][]"], [8, 8]);
    }
    #[test]
    fn loop_requires_one_writer_and_matching_extents() {
        let dims = Dimensions::from([("c[]".into(), vec![2])]);
        let observed = Routes::from([("c[]".into(), "Control".into())]);
        let plan = |end, count| {
            loop_members(
                vec![(vec!["c".into()], 0, end)],
                vec![],
                &dims,
                &Counts::from([("c[]".into(), count)]),
                &observed,
            )
        };
        assert_eq!(plan(2, 1).unwrap(), ["c[]"]);
        assert!(plan(3, 1).is_none());
        assert!(plan(2, 2).is_none());
    }
}
