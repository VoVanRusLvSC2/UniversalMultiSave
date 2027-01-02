//! Collect the original listener contracts separately from registrations emitted
//! by the storage adapter. Both queries use the bounded Recovery session.
use super::{input, invalid, literal, Analysis};
use crate::{Failure, Scalar};
use serde_json::json;
use ums_galaxy::events::rewind::Facts;

impl Analysis<'_> {
    pub fn rewind_facts(&mut self, source: &str, points: Vec<i64>) -> Result<Facts, Failure> {
        self.rewind_with_placements(source, points, vec![], vec![])
    }

    pub fn rewind_with_placements(
        &mut self,
        source: &str,
        mut points: Vec<i64>,
        mut regions: Vec<i64>,
        mut units: Vec<i64>,
    ) -> Result<Facts, Failure> {
        points.sort_unstable();
        regions.sort_unstable();
        units.sort_unstable();
        self.rewind_query(&[
            Scalar::Text(input(source.to_owned())),
            Scalar::Text(self.frontend.events().into()),
            Scalar::Null,
            Scalar::Null,
            Scalar::Text(literal(&json!(points))),
            Scalar::Text(literal(&json!(regions))),
            Scalar::Text(literal(&json!(units))),
        ])
    }

    fn rewind_query(&mut self, args: &[Scalar]) -> Result<Facts, Failure> {
        let raw = self
            .request("umsRewindFacts", args)?
            .ok_or_else(|| invalid("Missing placed listener facts"))?;
        serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))
    }

    pub fn registered_handlers(&mut self, adapter: &str) -> Result<Vec<String>, Failure> {
        Ok(self
            .rewind_query(&[Scalar::Text(input(adapter.to_owned()))])?
            .0)
    }
}
