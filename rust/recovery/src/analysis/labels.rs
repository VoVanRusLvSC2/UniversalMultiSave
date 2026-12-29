//! Recover scrolling labels from complete callback ASTs with original offsets.
use super::{input, invalid, optional, Analysis};
use crate::{query::Session, Failure, Scalar};
use serde_json::Value;
use ums_galaxy::{
    frames::scroll::{self, Claims, Function, Site},
    positions::Positions,
};

impl Analysis<'_> {
    pub fn publish_labels(
        &self,
        source: &str,
        libraries: &[String],
        functions: &[Function],
        tracked: bool,
    ) -> Result<(String, Claims), Failure> {
        if scroll::shadowed(functions) {
            return Ok((source.into(), Claims::new()));
        }
        let mut sites = vec![];
        let callbacks = scroll::callbacks(source, functions);
        if callbacks.is_empty() {
            return Ok((source.into(), Claims::new()));
        }
        let mut vm = Session::new(
            self.frontend
                .bundle("scroll_targets")
                .map_err(Failure::Query)?,
            false,
        );
        for (start, name, body) in callbacks {
            let masked = input(body.into());
            let positions = Positions::new(&masked);
            let result = vm.query(
                self.cache,
                self.policy,
                "umsScrollTargets",
                &[Scalar::Text(masked), Scalar::Boolean(true)],
            )?;
            let raw = optional(result)?.ok_or_else(|| invalid("Invalid scroll publication"))?;
            let rows: Vec<Vec<Value>> =
                serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
            for row in rows {
                let [Value::String(function), Value::String(owner), refs @ ..] = row.as_slice()
                else {
                    return Err(invalid("Invalid scroll label evidence"));
                };
                if function != name {
                    continue;
                }
                let offsets = refs
                    .iter()
                    .map(|pos| {
                        pos.as_u64()
                            .and_then(|v| usize::try_from(v).ok())
                            .and_then(|v| start.checked_add(positions.scalar(v)))
                            .ok_or_else(|| invalid("Invalid scroll reference"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                sites.push(Site {
                    function: function.clone(),
                    owner: owner.clone(),
                    positions: offsets,
                });
            }
        }
        scroll::publish(source, libraries, sites, tracked).map_err(Failure::Query)
    }
}
