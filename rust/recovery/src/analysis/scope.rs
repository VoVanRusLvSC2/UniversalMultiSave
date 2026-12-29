//! Resolve declarations and private handles using the project grammar.
//! Never apply per-file ownership to names used by sibling includes.
use super::{invalid, Analysis};
use crate::{parse::decode, Failure};
use serde_json::Value;
use std::collections::BTreeMap;
use ums_galaxy::inventory::{
    project::Source,
    scope::{self, Facts, Scope},
};

fn rows<'a>(tree: &'a Value, key: &str) -> Result<&'a [Value], Failure> {
    match tree.get(key) {
        None => Ok(&[]),
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(invalid("Invalid scope evidence")),
    }
}

fn name(item: &Value) -> Result<String, Failure> {
    item.as_str()
        .map(String::from)
        .ok_or_else(|| invalid("Invalid scope identifier"))
}

fn pairs(tree: &Value, key: &str) -> Result<BTreeMap<String, String>, Failure> {
    rows(tree, key)?
        .iter()
        .map(|r| Ok((name(&r[0])?, name(&r[1])?)))
        .collect()
}

fn project(tree: &Value, init: bool) -> Result<Facts, Failure> {
    if !tree["errors"]
        .as_array()
        .ok_or_else(|| invalid("Missing scope diagnostics"))?
        .is_empty()
    {
        return Ok(Facts {
            errors: true,
            ..Facts::default()
        });
    }
    let state = &tree["state"];
    let mut facts = Facts {
        aliases: rows(state, "aliases")?
            .iter()
            .map(|r| {
                Ok((
                    name(&r[0])?,
                    name(&r[1])?,
                    serde_json::from_value(r[2].clone())
                        .map_err(|_| invalid("Invalid Recovery alias dimensions"))?,
                ))
            })
            .collect::<Result<_, Failure>>()?,
        literal: pairs(state, "literalHandles")?,
        derived: pairs(state, "unitHandles")?,
        reset: pairs(tree, "resetOnlyMembers")?,
        ..Facts::default()
    };
    if init {
        let mut roots = rows(tree, "functions")?
            .iter()
            .enumerate()
            .filter(|(_, r)| r[2] == "InitMap");
        if let (Some((id, _)), None) = (roots.next(), roots.next()) {
            for call in rows(tree, "calls")? {
                if call[2] == id && call[4] == 0 {
                    facts.startup.push(name(&call[3])?);
                }
            }
        }
    }
    Ok(facts)
}

// Keep lexer errors distinct from Recovery VM failures.
struct ScopeError(Failure);
impl From<String> for ScopeError {
    fn from(reason: String) -> Self {
        Self(Failure::InvalidPlan(reason))
    }
}

impl Analysis<'_> {
    pub fn script_scope(&self, sources: &[String]) -> Result<Scope, Failure> {
        let mut vm = self.project_session()?;
        scope::resolve::<ScopeError>(sources, |i, init| {
            vm.tree(self.cache, self.policy, sources[i].clone())
                .and_then(|s| decode(&s))
                .and_then(|tree| project(&tree, init))
                .map_err(ScopeError)
        })
        .map_err(|e| e.0)
    }

    /// Keep a bank live unless the declaring include parsed successfully.
    /// The inventory subsequently checks other files and the main export.
    pub fn storage_sources(&self, sources: Vec<String>) -> Result<Vec<Source>, Failure> {
        let mut vm = self.project_session()?;
        sources
            .into_iter()
            .map(|body| {
                let mut unused = Default::default();
                if body.contains("bank") {
                    let tree = decode(&vm.tree(self.cache, self.policy, body.clone())?)?;
                    if tree["errors"].as_array().is_some_and(Vec::is_empty) {
                        unused = rows(&tree, "unreferenced")?
                            .iter()
                            .map(name)
                            .collect::<Result<_, _>>()?;
                    }
                }
                Ok((body, unused))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_a_unique_entry_can_import_startup_calls() {
        let mut tree = json!({"errors":[], "state":{"aliases":[["Key","int",[],7]],"unitHandles":[["w","leader"]]},
            "functions":[[0,9,"Other"],[10,50,"InitMap"]],
            "calls":[[0,1,0,"Wrong",0],[10,14,1,"Open",0],[14,20,1,"Args",1]]});
        let facts = project(&tree, true).unwrap();
        assert_eq!(facts.startup, ["Open"]);
        assert_eq!(facts.derived["w"], "leader");
        assert_eq!(facts.aliases[0].0, "Key");
        tree["functions"]
            .as_array_mut()
            .unwrap()
            .push(json!([51, 60, "InitMap"]));
        assert!(project(&tree, true).unwrap().startup.is_empty());
        tree["errors"] = json!(["unfinished"]);
        let failed = project(&tree, true).unwrap();
        assert!(failed.errors && failed.derived.is_empty());
    }
}
