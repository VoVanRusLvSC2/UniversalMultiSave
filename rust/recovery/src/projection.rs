//! Syntax facts consumed by native compilation and the read-only CLI.
use crate::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
    Failure,
};
use serde_json::Value;
use ums_galaxy::{effects::Recovery, observers, recovery::Error};

fn number(value: &Value) -> Result<usize, Failure> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| Failure::Query("Invalid Recovery offset or owner".into()))
}
fn name(value: &Value) -> Result<String, Failure> {
    value
        .as_str()
        .map(String::from)
        .ok_or_else(|| Failure::Query("Missing Recovery symbol".into()))
}
fn rows<'a>(tree: &'a Value, key: &str) -> Result<&'a [Value], Failure> {
    tree[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| Failure::Query(format!("Missing Recovery {key}")))
}
fn project(tree: &Value) -> Result<Option<Recovery>, Failure> {
    if !rows(tree, "errors")?.is_empty() {
        return Ok(None);
    }
    let mut defs = vec![];
    let mut calls = vec![];
    for row in rows(tree, "functions")? {
        defs.push((number(&row[0])?, name(&row[2])?));
    }
    for row in rows(tree, "calls")? {
        calls.push((number(&row[0])?, number(&row[2])?, name(&row[3])?));
    }
    Ok(Some((defs, calls)))
}

impl Session {
    pub fn syntax(
        &mut self,
        cache: &Cache,
        policy: Policy<'_>,
        source: &str,
    ) -> Result<Option<Recovery>, Failure> {
        if !source.contains('{') {
            return Ok(None);
        }
        let raw = self.tree(cache, policy, source.to_owned())?;
        project(&crate::parse::decode(&raw)?)
    }
}

impl Analysis<'_> {
    pub fn observed_names(&mut self, text: &str) -> Result<Vec<String>, Failure> {
        let targets = observers::targets().map(String::from).collect();
        let sites = observers::sites(text, &targets, |source| {
            let rows = self.calls(
                source.into(),
                observers::targets().map(String::from).collect(),
                true,
            )?;
            serde_json::from_value(rows).map_err(|e| Failure::Query(e.to_string()))
        })
        .map_err(|e| match e {
            Error::Host(f) => f,
            Error::Invalid(message) => Failure::Query(message),
        })?;
        Ok(sites.into_iter().map(|(_, _, name)| name).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_diagnostics_select_fragment_fallback() {
        assert_eq!(project(&json!({"errors":["invalid"]})).unwrap(), None);
        for tree in [
            json!({"functions":[],"calls":[]}),
            json!({"errors":[],"calls":null,"functions":[]}),
            json!({"errors":[],"functions":[],"calls":[[0,3,-1,"bad",0]]}),
        ] {
            assert!(project(&tree).is_err());
        }
    }
}
