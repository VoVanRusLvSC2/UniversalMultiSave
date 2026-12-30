//! Resolve UserData writes through the linked syntax tree. Category and
//! field literals retain their Galaxy quoting because they are emitted again.
use super::{input, literal, Analysis, Failure, Scalar};
use serde_json::json;
use ums_galaxy::transfer::{
    user_fields::Field,
    user_selectors::{self, Manifest},
};

impl Analysis<'_> {
    pub fn user_fields(
        &mut self,
        source: &str,
        manifest: &Manifest,
        notes: &mut Vec<String>,
    ) -> Result<Vec<Field>, Failure> {
        let writers = user_selectors::names(self.frontend.symbols())
            .map_err(|e| Failure::InvalidPlan(e.to_string()))?;
        let args = [
            Scalar::Text(input(source.to_owned())),
            Scalar::Text(literal(&json!(writers))),
        ];
        let sites = self.result("umsCatalogTargets", &args)?;
        if sites.is_null() {
            notes.push("UserDataReview\tAST diagnostics prevent selector resolution".into());
            return Ok(vec![]);
        }
        let sites = serde_json::from_value(sites).map_err(|e| Failure::Query(e.to_string()))?;
        Ok(user_selectors::resolve(
            sites,
            self.frontend.symbols(),
            manifest,
            notes,
        ))
    }
}
