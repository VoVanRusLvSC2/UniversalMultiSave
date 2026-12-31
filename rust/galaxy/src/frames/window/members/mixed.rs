//! Some control arrays span ordinary dialog factories and a local dialog
//! captured by a wait worker. Claims stay on the original dynamic keys.
//! Never classify the whole array from evidence for just one owner.
use super::{declaration, index, Names, Syntax};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Split {
    pub cells: Names,
    pub parents: HashMap<String, usize>,
}

pub(super) fn candidates(syntax: &Syntax) -> HashMap<String, Split> {
    let mut families = HashMap::<String, Split>::new();
    let mut bad = syntax.invalid.clone();
    for (field, kind, parent) in &syntax.owners {
        if !field.ends_with("[]") || field.matches('[').count() != 1 {
            continue;
        }
        if kind != "Control" || parent.is_empty() || parent.contains('?') {
            bad.insert(field.clone());
        }
        *families
            .entry(field.clone())
            .or_default()
            .parents
            .entry(parent.clone())
            .or_default() += 1;
    }
    for (f, _, _) in &syntax.direct {
        bad.insert(f.clone());
    }
    for (_, fields, _) in &syntax.borrowed {
        bad.extend(fields.iter().cloned());
    }
    bad.extend(syntax.borrowed_only.iter().cloned());
    let mut sites = HashSet::new();
    for (field, kind, at) in &syntax.registrations {
        if kind != "Control" || !sites.insert((field, at)) {
            bad.insert(field.clone());
        }
    }
    for (field, n, at) in &syntax.literals {
        let Some(group) = families.get_mut(field) else {
            continue;
        };
        if !sites.remove(&(field, at))
            || !n.parse::<usize>().is_ok_and(|v| v.to_string() == *n)
            || !group
                .cells
                .insert(field.replacen("[]", &format!("[{n}]"), 1))
        {
            bad.insert(field.clone());
        }
    }
    for (field, _) in sites {
        bad.insert(field.clone());
    }
    families.retain(|f, s| {
        !bad.contains(f)
            && s.parents.len() > 1
            && s.parents.values().sum::<usize>() == s.cells.len()
    });
    families
}

impl Split {
    pub(super) fn eligible(&self, path: &str, axes: &[(String, String)], occupied: &Names) -> bool {
        let [(axis, limit)] = axes else {
            return false;
        };
        let Ok(width) = limit.parse::<usize>() else {
            return false;
        };
        let key = declaration(path);
        axis == "i0"
            && path.ends_with("[i0]")
            && self.cells.iter().all(|c| {
                index(c)
                    .and_then(|n| n.parse::<usize>().ok())
                    .is_some_and(|n| n < width)
            })
            && occupied
                .iter()
                .filter(|c| declaration(c) == key)
                .all(|c| self.cells.contains(c))
    }
}
