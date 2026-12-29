//! Preserve the difference between a complete script with no storage and
//! editor fragments where only a complete declaration prefix is available.
use super::{input, literal, Analysis, Failure, Scalar};
use serde_json::json;
use ums_galaxy::{
    fragment,
    storage::{self, Field},
};

impl Analysis<'_> {
    /// Reuse the same cached AST declaration query before field expansion.
    pub fn schema(&mut self, source: &str) -> Result<Option<storage::Schema>, Failure> {
        let Some(raw) = self.request(
            "umsStorage",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Text(literal(&json!([]))),
            ],
        )?
        else {
            return Ok(None);
        };
        serde_json::from_str(&raw)
            .map(Some)
            .map_err(|error| Failure::Query(error.to_string()))
    }

    pub fn declarations(
        &mut self,
        source: &str,
        sizes: Vec<(String, i32)>,
        all_globals: bool,
        allow_fragment: bool,
    ) -> Result<Option<Vec<Field>>, Failure> {
        let mut args = vec![
            Scalar::Text(input(source.to_owned())),
            Scalar::Text(literal(&json!(sizes))),
        ];
        if all_globals {
            args.push(Scalar::Boolean(true));
        }
        let result = self.request("umsStorage", &args)?;
        let rows = if let Some(raw) = result.filter(|v| !v.is_empty()) {
            storage::from_recovery(&raw)
        } else if allow_fragment {
            fragment::fields(source, sizes.into_iter().collect())
        } else {
            return Ok(None);
        };
        rows.map(Some).map_err(Failure::Query)
    }
}
