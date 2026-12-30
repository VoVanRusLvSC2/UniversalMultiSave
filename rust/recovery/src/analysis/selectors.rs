//! The desktop compiler and extension must agree on listener ordinals.
use super::{Analysis, Failure};
use ums_galaxy::events::selectors::{Output, Selector};
impl Analysis<'_> {
    pub fn selectors(
        &mut self,
        original: &str,
        mut code: String,
        mut runtime: String,
        libraries: &[String],
        regions: &[i64],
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
            let plans: std::collections::BTreeMap<String, String> =
                serde_json::from_value(self.startup_input(original.into(), ids)?)
                    .map_err(|e| Failure::Query(e.to_string()))?;
            if plans.is_empty() {
                continue;
            }
            let mut sites =
                |s: &str| -> Result<Option<Vec<ums_galaxy::vision::hooks::Site>>, Failure> {
                    serde_json::from_value(self.calls(
                        s.into(),
                        vec![kind.event().into()],
                        false,
                    )?)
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
