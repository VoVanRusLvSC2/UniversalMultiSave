//! Plan control ownership from AST expressions and resolve relative placements.
//! Missing endpoints and cross-window anchors must not confer restoration evidence.
use crate::ownership::{parse, resolve};
use crate::storage::Field;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

#[derive(Debug, PartialEq, Eq)]
pub struct Edge {
    pub child: String,
    pub parent: String,
    pub axes: Vec<String>,
    pub capacity: Option<usize>,
}

/// Preserve child order supplied by the compiler. Duplicate declarations are ambiguous.
pub fn owners(fields: &[Field], children: &[(String, String)], excluded: &[String]) -> Vec<Edge> {
    let mut candidates = HashMap::new();
    let mut dims = HashMap::new();
    for (name, kind, dimensions) in fields {
        dims.insert(name, dimensions);
        if kind == "Dialog" {
            if let Some((shape, _)) = parse(name) {
                candidates
                    .entry(shape)
                    .and_modify(|p| *p = None)
                    .or_insert(Some(name));
            }
        }
    }
    let skip: BTreeSet<_> = excluded.iter().collect();
    children
        .iter()
        .filter_map(|(child, expression)| {
            let (shape, _) = parse(expression)?;
            let parent = candidates.get(&shape).copied().flatten()?;
            if skip.contains(child) || skip.contains(parent) {
                return None;
            }
            let child_dims = *dims.get(child)?;
            let axes = resolve(expression, parent, dims[parent], child_dims)?;
            let capacity = match child_dims.as_slice() {
                [(axis, n)] if axis == "i0" && n.bytes().all(|b| b.is_ascii_digit()) => {
                    n.parse().ok()
                }
                _ => None,
            };
            Some(Edge {
                child: child.clone(),
                parent: parent.clone(),
                axes: axes.into_iter().map(str::to_owned).collect(),
                capacity,
            })
        })
        .collect()
}

/// Propagate readiness only from resolved roots. Missing parents, cross-window
/// links and cycles remain pending along with every descendant that needs them.
pub fn anchors(
    windows: &[(String, String)],
    links: &[(String, Option<String>)],
) -> Vec<(String, Vec<String>)> {
    let owners: HashMap<_, _> = windows.iter().map(|(k, v)| (k, v)).collect();
    let mut before: BTreeMap<&String, BTreeSet<Option<&String>>> = BTreeMap::new();
    for (child, parent) in links {
        if let Some(window) = owners.get(child) {
            let valid = parent.as_ref().filter(|p| owners.get(p) == Some(window));
            before.entry(child).or_default().insert(valid);
        }
    }
    let mut users: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let mut needed = HashMap::new();
    let mut ready = VecDeque::new();
    for (&child, parents) in &before {
        let mut pending = parents.len();
        for &parent in parents.iter().flatten() {
            if before.contains_key(parent) {
                users.entry(parent).or_default().push(child);
            } else {
                pending -= 1;
            }
        }
        needed.insert(child, pending);
        if pending == 0 {
            ready.push_back(child);
        }
    }
    let mut result = Vec::new();
    while let Some(field) = ready.pop_front() {
        let parents = before[field]
            .iter()
            .flatten()
            .map(|p| (*p).clone())
            .collect();
        result.push((field.clone(), parents));
        for &child in users.get(field).into_iter().flatten() {
            let count = needed.get_mut(child).expect("edge target was indexed");
            *count -= 1;
            if *count == 0 {
                ready.push_back(child);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_or_excluded_parent() {
        let mut rows = vec![
            (
                "w[i0]".into(),
                "Dialog".into(),
                vec![("i0".into(), "3".into())],
            ),
            (
                "c[i0]".into(),
                "Control".into(),
                vec![("i0".into(), "2".into())],
            ),
        ];
        let children = [("c[i0]".into(), "w[i0]".into())];
        assert_eq!(owners(&rows, &children, &[])[0].capacity, Some(2));
        assert!(owners(&rows, &children, &["w[i0]".into()]).is_empty());
        rows.push(rows[0].clone());
        assert!(owners(&rows, &children, &[]).is_empty());
    }
    #[test]
    fn incomplete_chains_never_unlock() {
        let mut fields: Vec<_> = ("abcdefgh")
            .chars()
            .map(|c| (c.to_string(), "w".into()))
            .collect();
        fields.push(("x".into(), "other".into()));
        let mut links: Vec<_> = [
            ("b", "a"),
            ("b", "a"),
            ("c", "b"),
            ("c", "a"),
            ("d", "e"),
            ("e", "d"),
            ("g", "x"),
            ("h", "g"),
        ]
        .into_iter()
        .map(|(a, b)| (a.into(), Some(b.into())))
        .collect();
        links.push(("f".into(), None));
        assert_eq!(
            anchors(&fields, &links),
            vec![
                ("b".into(), vec!["a".into()]),
                ("c".into(), vec!["a".into(), "b".into()])
            ]
        );
    }
}
