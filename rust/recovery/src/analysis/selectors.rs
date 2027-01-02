//! The desktop compiler and extension must agree on listener ordinals.
use super::{Analysis, Failure};
use ums_galaxy::events::selectors::{Output, Selector};
impl Analysis<'_> {
    pub fn selectors(
        &mut self,
        original: &str,
        code: String,
        runtime: String,
        libraries: &[String],
        regions: &[i64],
    ) -> Result<Output, Failure> {
        self.selectors_with_points(original, code, runtime, libraries, regions, None)
    }

    pub fn selectors_with_points(
        &mut self,
        original: &str,
        mut code: String,
        mut runtime: String,
        libraries: &[String],
        regions: &[i64],
        points: Option<&[i32]>,
    ) -> Result<Output, Failure> {
        let mut keys = Default::default();
        let mut units = Default::default();
        for (kind, ids, out) in [
            (Selector::Key, None, &mut keys),
            (Selector::Unit, Some(regions.to_vec()), &mut units),
        ] {
            if !kind.eligible(original, &code, &runtime, libraries) {
                continue;
            }
            let plans: std::collections::BTreeMap<String, String> = serde_json::from_value(
                self.startup_input_with_points(original.into(), ids, points)?,
            )
            .map_err(|e| Failure::Query(e.to_string()))?;
            if plans.is_empty() {
                continue;
            }
            let mut sites =
                |s: &str| -> Result<Option<Vec<ums_galaxy::vision::hooks::Site>>, Failure> {
                    serde_json::from_value(self.calls(s.into(), kind.events(), false)?)
                        .map_err(|e| Failure::Query(e.to_string()))
                };
            let (Some(a), Some(b)) = (sites(original)?, sites(&code)?) else {
                continue;
            };
            *out = kind
                .apply(
                    (original, &mut code, &mut runtime, libraries),
                    plans,
                    (a, b),
                )
                .map_err(Failure::InvalidPlan)?;
        }
        Ok((code, runtime, keys, units))
    }
}

impl Analysis<'_> {
    pub fn named_selectors(
        &mut self,
        original: &str,
        mut code: String,
        mut runtime: String,
        libraries: &[String],
        regions: &[i64],
        known: &[String],
    ) -> Result<ums_galaxy::events::named::Output, Failure> {
        use super::triggers::Startup;
        use ums_galaxy::events::named::{self, Groups};
        let mut bindings = named::Bindings::new();
        if named::eligible(original, &code, &runtime, libraries, regions) {
            let sites =
                |ast: &mut Self,
                 s: &str|
                 -> Result<Option<Vec<ums_galaxy::vision::hooks::Site>>, Failure> {
                    serde_json::from_value(ast.calls(
                        s.into(),
                        vec![named::EVENT.into(), named::WRAPPED.into()],
                        false,
                    )?)
                    .map_err(|e| Failure::Query(e.to_string()))
                };
            if let Some(before) =
                sites(self, original)?.and_then(|calls| Groups::parse(original, calls))
            {
                let labels = before.labels();
                let mut missing = labels.clone();
                for label in known {
                    missing.remove(label);
                }
                if !missing.is_empty() {
                    // Additional labels are local to this proof. A later load still
                    // has to match every observed region in the same order.
                    let facts = Startup {
                        names: labels.into_iter().collect(),
                        ..Default::default()
                    };
                    let owners = before.owners(&self.startup(original.into(), facts)?["triggers"]);
                    if !owners.is_empty() {
                        if let Some(after) = sites(self, &code)? {
                            bindings = before
                                .bind(
                                    after,
                                    &mut code,
                                    &mut runtime,
                                    libraries,
                                    (regions, &missing),
                                    &owners,
                                )
                                .map_err(Failure::InvalidPlan)?;
                        }
                    }
                }
            }
        }
        Ok((code, runtime, bindings))
    }
}
