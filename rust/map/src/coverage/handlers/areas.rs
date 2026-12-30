//! A region alias saves a stable placement ordinal and a separate origin
//! witness. Never certify a provider without checking all map consumers.
use super::{Analysis, Failure};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::projection::alias_notes,
    transfer::{Names, Phase, Plan},
};

#[derive(Default)]
pub(super) struct Candidates {
    pub providers: Vec<String>,
    pub targets: BTreeMap<String, Vec<i32>>,
}

impl Candidates {
    pub fn compile(
        mut self,
        ast: &mut Analysis<'_>,
        scripts: &[String],
        placed: &[i32],
        local: &Names,
    ) -> Result<Value, Failure> {
        self.targets
            .retain(|name, ids| !local.contains(name) && !ids.is_empty());
        let mut steps = vec![];
        let mut report = vec![];
        let mut refs = BTreeMap::new();
        if !self.targets.is_empty() && !self.providers.is_empty() {
            self.providers.extend_from_slice(scripts);
            let proven = ast.read_only_areas(self.providers, self.targets.clone(), placed)?;
            let mut plan = Plan {
                expanded: true,
                ..Default::default()
            };
            for path in proven {
                let ids = self.targets[&path]
                    .iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>();
                plan.static_refs.insert(path.clone(), ids.clone());
                plan.area_aliases.insert(path.clone());
                let mut phases = vec![];
                for phase in [Phase::Refresh, Phase::Save, Phase::Restore] {
                    let row = plan
                        .row(&path, "region", vec![], phase)
                        .map_err(Failure::InvalidPlan)?;
                    if phase == Phase::Refresh {
                        phases.push(json!([row.key_line, "", []]));
                        continue;
                    }
                    let action = plan
                        .handle(&row)
                        .map_err(Failure::InvalidPlan)?
                        .ok_or_else(|| Failure::InvalidPlan(format!("No area codec for {path}")))?;
                    phases.push(json!([row.key_line, action.code, action.checks]));
                }
                steps.push(json!([path, [], phases]));
                report.extend(alias_notes(&path, &ids));
                refs.insert(path, ids);
            }
        }
        Ok(json!({"staticRefs":refs,"steps":steps,"report":report}))
    }
}
