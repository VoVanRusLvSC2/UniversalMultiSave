//! Replay proofs must follow every surviving entry, including calls from
//! editable includes and helper names passed to the engine as strings.
use super::{name, number, rows, Analysis, Failure, Value};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    effects::Range,
    frames::residual::{self, Finding, Site},
};

type Pair = (String, String);

pub(super) fn pairs(tree: &Value, key: &str) -> Result<Vec<Pair>, Failure> {
    rows(tree, key)?
        .iter()
        .map(|row| Ok((name(&row[0])?, name(&row[1])?)))
        .collect()
}

fn references(tree: &Value, refs: &mut HashSet<String>) -> Result<bool, Failure> {
    for entry in rows(tree, "helperRefs")? {
        refs.insert(name(entry)?);
    }
    Ok(!rows(tree, "errors")?.is_empty())
}

fn sites(tree: &Value) -> Result<Vec<Site>, Failure> {
    rows(tree, "calls")?
        .iter()
        .map(|row| {
            // A global initializer has owner -1. It is an entry into the graph.
            let owner = row[2]
                .as_i64()
                .and_then(|n| isize::try_from(n).ok())
                .filter(|n| *n >= -1)
                .ok_or_else(|| Failure::Query("Invalid Recovery call owner".into()))?;
            Ok((number(&row[0])?, number(&row[1])?, owner, name(&row[3])?))
        })
        .collect()
}

#[derive(Default)]
pub struct Lazy {
    pub private: HashMap<String, String>,
    pub closed: Vec<Pair>,
}

impl Analysis<'_> {
    pub fn lazy_routes(
        &mut self,
        source: &str,
        exported: &HashSet<String>,
        closed: bool,
    ) -> Result<Lazy, Failure> {
        let mut result = Lazy::default();
        if exported.is_empty() && (!closed || !source.contains("TriggerCreate")) {
            return Ok(result);
        }
        let tree = self.callback_tree(source)?;
        if !rows(&tree, "errors")?.is_empty() {
            return Ok(result);
        }
        for (key, value) in pairs(&tree, "lazy")? {
            if exported.contains(&key) {
                result.private.insert(key, value);
            }
        }
        if closed {
            result.closed = pairs(&tree, "closedLazy")?;
        }
        Ok(result)
    }

    pub fn residual_waits(
        &mut self,
        source: &str,
        includes: &[String],
        patches: &[Range],
        converted: &HashSet<String>,
    ) -> Result<Vec<Finding>, Failure> {
        let tree = self.callback_tree(source)?;
        let functions = rows(&tree, "functions")?
            .iter()
            .map(|row| name(&row[2]))
            .collect::<Result<Vec<_>, _>>()?;
        if !functions.iter().any(|n| n.starts_with("gf_")) {
            return Ok(vec![]);
        }
        let mut refs = HashSet::new();
        let mut incomplete = references(&tree, &mut refs)?;
        let calls = sites(&tree)?;
        drop(tree);
        for code in includes {
            let external = self.callback_tree(code)?;
            incomplete |= references(&external, &mut refs)?;
            for row in rows(&external, "calls")? {
                refs.insert(name(&row[3])?);
            }
        }
        residual::residual(&functions, &calls, refs, incomplete, patches, converted)
            .map_err(Failure::InvalidPlan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn global_initializers_remain_reachable_after_rewriting_another_call() {
        let calls =
            sites(&json!({"calls":[[0,6,-1,"gf_A",0],[13,19,0,"Wait",0],[22,28,1,"gf_A",0]]}))
                .unwrap();
        let converted = HashSet::from(["gf_A".to_owned()]);
        let findings = residual::residual(
            &["gf_A".into(), "Other".into()],
            &calls,
            HashSet::new(),
            false,
            &[(22, 28)],
            &converted,
        )
        .unwrap();
        assert_eq!(findings[0].0, "NativeWait");
        assert!(sites(&json!({"calls":[[0,1,-2,"gf_A"]]})).is_err());
    }
}
