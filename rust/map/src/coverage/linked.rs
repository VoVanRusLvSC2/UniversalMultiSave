//! Link the map and its dependencies in a single semantic project. Only local
//! function bodies count towards the action ledger. Dependency declarations
//! participate in type resolution and the state graph without double counting.
use super::failed;
use crate::{components::invalid, dependencies::Sources};
use serde_core::Deserialize;
use serde_json::{json, Value};
use std::{fs, io, path::Path};
use ums_galaxy::{
    audit,
    consequences::{self, ledger, Definition, Ledger, Node, Unit},
    effects::Function,
};
use ums_recovery::{
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

#[derive(Default)]
pub(super) struct Audit(Vec<ledger::Source>);

fn unit(path: String, source: String, row: &Value) -> io::Result<Unit> {
    let mut types = Default::default();
    if let Some(rows) = row["semantic"].get("types") {
        // Recovery can infer a type for a synthetic token without a node.
        // Dropping the token keeps the actual node at offset zero distinct.
        types = Vec::<(Option<usize>, String)>::deserialize(rows)?
            .into_iter()
            .filter_map(|(id, kind)| Some((id?, kind)))
            .collect();
    }
    Ok(Unit {
        path,
        source,
        definitions: Vec::<Definition>::deserialize(&row["functions"])?,
        nodes: Vec::<Node>::deserialize(&row["nodes"])?,
        types,
        triggers: Vec::<Value>::deserialize(&row["triggers"])?,
        errors: Vec::<Value>::deserialize(&row["errors"])?,
    })
}

impl Audit {
    pub fn record(&mut self, path: String, source: String, functions: Vec<Function>) {
        let bodies = functions
            .into_iter()
            .map(|f| (f.name, f.body.0, f.body.1, f.calls, !f.waits.is_empty()))
            .collect();
        self.0.push((path, source, bodies));
    }

    pub fn attach(
        self,
        output: &mut Value,
        data: &Path,
        tools: &Frontend,
        cache: &Cache,
        policy: Policy<'_>,
        inputs: &Sources,
    ) -> io::Result<()> {
        let read = |file: &str| fs::read_to_string(data.join("catalog").join(file));
        let editor = read("signatures.json")?;
        let sdk = read("sdk_types.json")?;
        let gui: Value = serde_json::from_str(&read("gui_types.json")?)?;
        let classes = audit::native_classes(&editor, &sdk).map_err(invalid)?;
        output["dataClasses"] = json!({"galaxy":classes, "editor":gui});
        let actions = ledger::audit(&editor, &sdk, &self.0).map_err(invalid)?;
        let catalog: Ledger = actions["catalog"]
            .as_object()
            .ok_or_else(|| invalid("Missing action catalog"))?
            .iter()
            .filter(|(_, row)| row.as_object().is_some_and(|o| !o.is_empty()))
            .map(|(name, row)| {
                let effect = row["effect"].as_str().unwrap_or("Unclassified");
                (name.clone(), effect.to_owned())
            })
            .collect();
        output["audit"] = actions;

        let mut files: Vec<_> = self.0.into_iter().map(|(p, s, _)| (p, s)).collect();
        for (number, name, text) in &inputs.1 {
            files.push((format!("@dependency/{number}/{name}"), text.clone()));
        }
        let raw = Session::new(tools.bundle("project").map_err(invalid)?, true)
            .project(cache, policy, files.clone(), tools.signatures())
            .map_err(failed)?;
        let rows: Vec<Value> = serde_json::from_str(&raw)?;
        drop(raw);
        if rows.len() != files.len() {
            return Err(invalid("Recovery returned an incomplete semantic project"));
        }
        let mut trees = serde_json::Map::new();
        let mut units = Vec::with_capacity(files.len());
        for ((path, source), row) in files.into_iter().zip(rows) {
            units.push(unit(path.clone(), source, &row)?);
            if trees.insert(path, row).is_some() {
                return Err(invalid("Ambiguous Recovery project path"));
            }
        }
        output["stateDependencies"] = consequences::graph(&units, &catalog).map_err(invalid)?;
        output["syntaxTrees"] = Value::Object(trees);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_tokens_do_not_replace_node_zero() {
        let mut row = json!({"functions":[], "nodes":[], "triggers":[], "errors":[],
            "semantic":{"types":[[0,"unit"],[null,"point"]]}});
        let f = unit("lib".into(), String::new(), &row).unwrap();
        assert_eq!(f.types.get(&0).unwrap(), "unit");
        row["nodes"] = Value::Null;
        assert!(unit("lib".into(), String::new(), &row).is_err());
    }
}
