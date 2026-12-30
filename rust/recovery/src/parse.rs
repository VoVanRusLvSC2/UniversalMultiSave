//! Syntax and linked-project queries share the same source and offset rules.
use crate::{
    frontend::literal,
    query::{Cache, Policy, Session},
    Failure, Scalar,
};
use serde_json::Value;
use ums_galaxy::{
    positions::Positions,
    source::{self, View},
};

pub(crate) fn input(source: String) -> String {
    if source.contains("/*") {
        source::mask(&source, View::Recovery)
    } else {
        source
    }
}
fn text(result: Scalar) -> Result<String, Failure> {
    match result {
        Scalar::Text(s) => Ok(s),
        _ => Err(Failure::Query("Recovery returned no tree".into())),
    }
}
pub(crate) fn decode(raw: &str) -> Result<Value, Failure> {
    serde_json::from_str(raw).map_err(|e| Failure::Query(e.to_string()))
}
impl Session {
    /// Return scalar offsets. Most sources can pass straight through.
    pub fn tree(
        &mut self,
        cache: &Cache,
        policy: Policy<'_>,
        source: String,
    ) -> Result<String, Failure> {
        let source = input(source);
        let positions = Positions::new(&source);
        let raw = text(self.analyze(
            cache,
            policy,
            "umsTree",
            &[Scalar::Text(source), Scalar::Boolean(false)],
        )?)?;
        if positions.identity() {
            return Ok(raw);
        }
        let mut tree = decode(&raw)?;
        positions.tree(&mut tree).map_err(Failure::Query)?;
        Ok(tree.to_string())
    }

    /// Keep a projection for each source in include order, never one global offset table.
    pub fn project(
        &mut self,
        cache: &Cache,
        policy: Policy<'_>,
        files: Vec<(String, String)>,
        signatures: String,
    ) -> Result<String, Failure> {
        if files.is_empty() {
            return Ok("[]".into());
        }
        let mut offsets = Vec::with_capacity(files.len());
        let inputs = Value::Array(
            files
                .into_iter()
                .map(|(name, source)| {
                    let source = input(source);
                    offsets.push(Positions::new(&source));
                    Value::Array(vec![Value::String(name), Value::String(source)])
                })
                .collect(),
        );
        let body = literal(&inputs);
        drop(inputs);
        let raw = text(self.analyze(
            cache,
            policy,
            "umsProject",
            &[Scalar::Text(body), Scalar::Text(signatures)],
        )?)?;
        if offsets.iter().all(Positions::identity) {
            return Ok(raw);
        }
        let mut data = decode(&raw)?;
        let rows = data
            .as_array_mut()
            .filter(|rows| rows.len() == offsets.len())
            .ok_or_else(|| Failure::Query("Recovery project size mismatch".into()))?;
        for (row, positions) in rows.iter_mut().zip(offsets) {
            if !positions.identity() {
                positions.tree(row).map_err(Failure::Query)?;
            }
        }
        Ok(data.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::Frontend;
    use std::path::Path;
    #[test]
    fn bounded_syntax_retry_uses_the_same_unmodified_bundle() {
        let cache = Cache::default();
        let mut syntax = Session::new(
            r#"let exhausted=false;
               function umsWarmup(){exhausted=true;return true;}
               function umsTree(){
                   if(exhausted) throw Error("interrupted");
                   return '{"errors":[]}';
               }"#
            .into(),
            false,
        );
        // Model a previously used VM hitting its deadline. Only a fresh
        // engine can finish and cache this query.
        syntax
            .query(&cache, Policy::Disabled, "umsWarmup", &[])
            .unwrap();
        let tree = syntax
            .tree(&cache, Policy::Memory, "int p;".into())
            .unwrap();
        assert_eq!(decode(&tree).unwrap()["errors"], serde_json::json!([]));
        assert_eq!(cache.stats().entries, 1);
    }

    #[test]
    fn native_tree_and_linked_project() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let read = |name: &str| std::fs::read_to_string(root.join("catalog").join(name)).unwrap();
        let tools = Frontend::load(
            &root.join("frontend/recovery"),
            &read("sdk_types.json"),
            &read("signatures.json"),
        )
        .unwrap();
        assert!(tools.bundle("../parser").is_err());
        assert!(tools.boards(&["BankSave".to_string()]).is_none());
        let bundle = tools.bundle("project").unwrap();
        let cache = Cache::default();
        let mut syntax = Session::new(bundle.clone(), false);
        let mut full = Session::new(bundle, true);
        let a = "// 🚀\n/*a*/ void DoWork(){}";
        let b = "void Main(){ DoWork(); }";
        let parsed = syntax.tree(&cache, Policy::Disabled, a.into()).unwrap();
        let tree = decode(&parsed).unwrap();
        assert_eq!(tree["errors"], serde_json::json!([]));
        assert_eq!(tree["functions"].as_array().unwrap().len(), 1);
        let raw = full
            .project(
                &cache,
                Policy::Disabled,
                vec![("a.galaxy".into(), a.into()), ("b.galaxy".into(), b.into())],
                tools.signatures(),
            )
            .unwrap();
        let linked = decode(&raw).unwrap();
        assert_eq!(linked[0]["functions"], tree["functions"]);
        assert_eq!(linked[1]["calls"].as_array().unwrap().len(), 1);
    }
}
