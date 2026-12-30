//! Derive helper declarations and constant array dimensions from project ASTs.
//! Keep integer guards bounded independently of array extent expressions.
use super::{rows, Analysis, Failure, Value};
use ums_galaxy::{
    effects::Effects,
    frames::{barriers::Constants, recursive::inventory},
};

pub(crate) fn constants(tree: &Value, digits: usize) -> Result<Constants, Failure> {
    let mut result = Constants::new();
    if !rows(tree, "errors")?.is_empty() {
        return Ok(result);
    }
    for row in rows(tree, "intConstants")? {
        if let (Some(key), Some(raw)) = (row[0].as_str(), row[1].as_str()) {
            if raw.len() <= digits && raw.bytes().all(|c| c.is_ascii_digit()) {
                if let Ok(value) = raw.parse() {
                    result.insert(key.into(), value);
                }
            }
        }
    }
    Ok(result)
}

impl Analysis<'_> {
    pub fn dimensions(&mut self, source: &str) -> Result<Constants, Failure> {
        if !source.contains("const") {
            return Ok(Constants::new());
        }
        constants(&self.callback_tree(source)?, 18)
    }

    pub fn helper_graph(
        &mut self,
        effects: &Effects,
        map: &str,
        includes: &str,
        libraries: Vec<inventory::Named>,
    ) -> Result<inventory::Graph, Failure> {
        let primary = self.worker.syntax(self.cache, self.policy, map)?;
        let local = self.worker.syntax(self.cache, self.policy, includes)?;
        let candidates = inventory::Candidates::collect(effects, (map, primary), (includes, local))
            .map_err(Failure::InvalidPlan)?;
        let globals = if candidates.needs_dimensions()
            && (map.contains("const") || includes.contains("const"))
        {
            self.dimensions(&format!("{map}\n{includes}"))?
        } else {
            Constants::new()
        };
        candidates
            .resolve(&globals, libraries)
            .map_err(Failure::InvalidPlan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dimension_literals_and_guards_keep_separate_limits() {
        let mut tree = serde_json::json!({"errors":[],"intConstants":[["zero","0"],["wide","123456789012345678"],["long","1234567890123456789"],["expr","1+1"]]});
        let extents = constants(&tree, 18).unwrap();
        assert_eq!(extents.len(), 2);
        assert_eq!(extents["wide"], 123456789012345678);
        assert_eq!(
            constants(&tree, 9).unwrap(),
            Constants::from([("zero".into(), 0)])
        );
        tree["errors"] = serde_json::json!(["broken"]);
        assert!(constants(&tree, 18).unwrap().is_empty());
    }
}
