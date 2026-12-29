//! Aliases are valid only when their canonical control can be rebuilt.
//! Invalidate a whole private family before emitting any alias checks: one
//! unsafe sibling must not leave the answer dependent on traversal order.
use super::{closing, names, Names, Routes};
use std::collections::{BTreeMap, HashMap};

pub fn filter(
    copies: &Routes,
    available: &Names,
    private: &Names,
    parents: &Routes,
    imports: &Names,
    shared: &Names,
    staged: &Names,
) -> (Names, Names) {
    let safe = |name: &str| {
        available.contains(name)
            && !imports.contains(name)
            && !shared.contains(name)
            && !names::copy_local(name)
    };
    let mut invalid = Names::new();
    for (dest, src) in copies {
        if let Some(parent) = parents.get(src) {
            if dest == src
                || !safe(dest)
                || !safe(src)
                || !staged.contains(src)
                || copies.contains_key(src)
            {
                invalid.insert(parent.clone());
            }
        }
    }
    let discard = copies
        .iter()
        .filter(|(_, src)| {
            !parents
                .get(*src)
                .is_some_and(|parent| private.contains(parent) && !invalid.contains(parent))
        })
        .map(|(dest, _)| dest.clone())
        .collect();
    (invalid, discard)
}

#[derive(Default)]
pub struct Checks {
    pub signature: BTreeMap<String, String>,
    pub remove: Names,
    pub checks: Vec<String>,
    pub notes: Vec<(usize, String)>,
}
pub fn verify(
    copies: Vec<(String, String)>,
    staged: &Names,
    rows: &[String],
) -> Result<Checks, String> {
    let mut slots = HashMap::new();
    for (i, line) in rows.iter().enumerate() {
        if let Some((name, _)) = line
            .strip_prefix("Partial\tControl\t")
            .and_then(|s| s.split_once('\t'))
        {
            slots
                .entry(name)
                .and_modify(|slot| *slot = None)
                .or_insert(Some(i));
        }
    }
    let mut result = Checks::default();
    for (dest, src) in copies {
        if !staged.contains(&src) {
            result.remove.insert(dest);
            continue;
        }
        result.checks.push(closing::copy("Check", &dest, &src)?);
        if let Some(&Some(i)) = slots.get(dest.as_str()) {
            result.notes.push((i,format!("Supported\tControl\t{dest}\tPrivate control copy of {src}. Absent and bound states checked.")));
        }
        result.signature.insert(dest, src);
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_unsafe_alias_disqualifies_every_sibling() {
        let copies = Routes::from([
            ("alias".into(), "icon".into()),
            ("slot2".into(), "icon".into()),
            ("copy".into(), "label".into()),
        ]);
        let parents = Routes::from([
            ("icon".into(), "window".into()),
            ("label".into(), "other".into()),
        ]);
        let available = copies.keys().chain(parents.keys()).cloned().collect();
        let private = parents.values().cloned().collect();
        let (invalid, discard) = filter(
            &copies,
            &available,
            &private,
            &parents,
            &Names::new(),
            &Names::new(),
            &available,
        );
        assert_eq!(invalid, Names::from(["window".into()]));
        assert_eq!(discard, Names::from(["alias".into(), "slot2".into()]));
    }
    #[test]
    fn duplicate_rows_or_missing_canonical_owners_never_promote() {
        let row = String::from("Partial\tControl\tx\tExisting control");
        let routes = vec![("x".into(), "a".into()), ("y".into(), "b".into())];
        let result = verify(routes, &Names::from(["a".into()]), &[row.clone(), row]).unwrap();
        assert_eq!(result.remove, Names::from(["y".into()]));
        assert_eq!(result.checks.len(), 1);
        assert!(result.notes.is_empty());
    }
}
