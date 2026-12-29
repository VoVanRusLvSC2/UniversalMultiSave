//! Resolve writable CUser fields from Recovery calls and local map declarations.
use super::user_fields::{Field, CODECS};
use crate::{calls::Syntax, Kind};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Selector = (String, String);
pub type Manifest = BTreeMap<Selector, String>;
pub type Site = (String, String, Vec<String>);

fn literal(s: &str) -> bool {
    Syntax::parse(s).is_ok_and(|tree| {
        tree.items.len() == 1 && tree.items[0].kind == Kind::String && tree.items[0].text == s
    })
}

pub fn names(sdk: &Value) -> Result<Vec<&str>, String> {
    let table = sdk["core"].as_object().ok_or("missing Galaxy signatures")?;
    let mut keys: Vec<_> = table
        .keys()
        .map(String::as_str)
        .filter(|s| {
            ["UserDataSet", "UserDataLoad", "UserDataReset"]
                .iter()
                .any(|prefix| s.starts_with(prefix))
        })
        .collect();
    keys.sort_unstable();
    Ok(keys)
}

fn codec(sdk: &Value, kind: &str) -> Option<&'static str> {
    if kind == "User" {
        return Some("Pair");
    }
    let result = sdk["core"][format!("UserDataGet{kind}")][0].as_str()?;
    CODECS
        .iter()
        .find_map(|&(ty, codec)| (ty == result).then_some(codec))
}

pub fn resolve(
    sites: Vec<Site>,
    sdk: &Value,
    manifest: &Manifest,
    notices: &mut Vec<String>,
) -> Vec<Field> {
    let mut fields: BTreeMap<Selector, BTreeSet<String>> = BTreeMap::new();
    for (owner, name, args) in sites {
        let kind = name.strip_prefix("UserDataSet");
        if let Some(kind) =
            kind.filter(|_| args.len() >= 5 && literal(&args[0]) && literal(&args[2]))
        {
            fields
                .entry((args[0].clone(), args[2].clone()))
                .or_default()
                .insert(kind.into());
            continue;
        }
        // A reset or import can affect fields other than those explicitly
        // assigned in the map. A dynamic setter can only affect its own type.
        for (pair, ty) in manifest {
            if !ty.is_empty()
                && kind.is_none_or(|k| k == ty)
                && sdk["core"].get(format!("UserDataSet{ty}")).is_some()
            {
                fields.entry(pair.clone()).or_default().insert(ty.clone());
            }
        }
        notices.push(format!("UserDataReview\t{name}\t{owner}\tDynamic selector, load or reset. Local CUser projection only"));
    }
    let mut rows = vec![];
    for (pair, kinds) in fields {
        let (category, field) = &pair;
        let mut review =
            |msg: &str| notices.push(format!("UserDataReview\t{category}\t{field}\t{msg}"));
        if manifest.get(&pair).is_some_and(|ty| !kinds.contains(ty)) {
            review("Writer differs from catalog type");
        } else if kinds.len() != 1 {
            review("Conflicting writer types");
        } else if let Some(kind) = kinds.into_iter().next() {
            if let Some(codec) = codec(sdk, &kind) {
                rows.push((pair.0, pair.1, kind, codec.into()));
            } else {
                review("Missing readable SDK type or bank codec");
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn selector_is_one_string_node() {
        assert!(literal(r#""a\"b""#));
        assert!(!literal(r#""a"+""#));
        assert!(!literal("Next()"));
    }
    #[test]
    fn dynamic_selector_never_crosses_types() {
        let sdk = json!({"core":{"UserDataSetInt":[],"UserDataGetInt":["int"],"UserDataSetFixed":[],"UserDataGetFixed":["fixed"]}});
        let manifest = BTreeMap::from([
            (("A".into(), "i".into()), "Int".into()),
            (("A".into(), "f".into()), "Fixed".into()),
        ]);
        let mut notes = vec![];
        let site = (
            "Apply".to_string(),
            "UserDataSetInt".to_string(),
            vec!["runtime".to_string(); 5],
        );
        let rows = resolve(vec![site], &sdk, &manifest, &mut notes);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, "i");
        assert_eq!(notes.len(), 1);
        let reset = ("Reset".to_string(), "UserDataReset".to_string(), vec![]);
        let rows = resolve(vec![reset], &sdk, &manifest, &mut notes);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].3, "Real");
    }
}
