//! Use one standalone Recovery session for the authored and lowered grids.
//! Cached AST results are keyed by both the caller's source and query type.
use super::{input, invalid, literal, optional, Analysis, Session};
use crate::{Failure, Scalar};
use ums_galaxy::transfer::{
    grids::{candidates, GridPlan, Location, Plans},
    publications::Occupied,
    Names,
};

impl Analysis<'_> {
    pub fn startup_grids(
        &self,
        source: String,
        grids: Names,
        external: Names,
        executable: Option<String>,
        occupied: Occupied,
    ) -> Result<GridPlan, Failure> {
        let fields = candidates(grids, &external);
        if fields.is_empty() || !source.contains("TriggerAddEventMapInit") {
            return Ok(GridPlan::default());
        }
        let mut session = Session::new(
            self.frontend
                .bundle("startup_grids")
                .map_err(Failure::Query)?,
            false,
        );
        let mut query = |name: &str, code: &str, keys: Vec<&String>| {
            let args = [
                Scalar::Text(code.into()),
                Scalar::Text(literal(&serde_json::json!(keys))),
            ];
            optional(session.query(self.cache, self.policy, name, &args)?)?
                .ok_or_else(|| invalid("Missing startup grid result"))
        };
        let authored = input(source);
        let raw = query("umsStartupGrids", &authored, fields.keys().collect())?;
        let decode = |e: serde_json::Error| Failure::Query(e.to_string());
        let plans: Plans = serde_json::from_str(&raw).map_err(decode)?;
        let mut out = GridPlan::from_ast(&fields, plans, &external);
        if let Some(script) = executable.filter(|_| !out.plans.is_empty()) {
            let lowered = input(script);
            let mut locations = |code: &str| -> Result<Vec<Location>, Failure> {
                let keys = fields
                    .iter()
                    .filter_map(|(k, f)| out.plans.contains_key(f).then_some(k))
                    .collect();
                serde_json::from_str(&query("umsGridSites", code, keys)?).map_err(decode)
            };
            let actual = locations(&lowered)?;
            let original = if lowered == authored {
                actual.clone()
            } else {
                locations(&authored)?
            };
            out.publish(&lowered, &fields, original, actual, occupied);
        }
        Ok(out)
    }
}
