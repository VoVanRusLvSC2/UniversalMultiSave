//! Match markers on the original map, then resolve timed writes and release
//! sites again in the final workers. Offsets change when waits are lifted.
use super::{Analysis, Hooks, Module, Names};
use ums_galaxy::markers;
use ums_recovery::Failure;

#[derive(Default)]
pub(in crate::coverage::handlers) struct Pointers {
    fields: Names,
    module: String,
    report: Vec<String>,
}

impl Pointers {
    pub(super) fn owns(&self, path: &str) -> bool {
        self.fields.contains(path)
    }
    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        hooks: &mut Hooks,
        report: &mut Vec<String>,
    ) {
        if self.fields.is_empty() {
            return;
        }
        lines.insert(0, self.module.clone());
        report.extend_from_slice(&self.report);
        for (slot, call) in [
            ("capture", "UMSR_SavePings();"),
            ("restore", "UMSR_LoadPings();"),
            (
                "install",
                r#"UMSX_Bind(24,TriggerCreate("UMSR_CheckMarkers"));"#,
            ),
        ] {
            hooks.entry(slot.into()).or_default().push(call.into());
        }
    }
}

impl Module {
    pub(super) fn bind_pointers(&mut self, ast: &mut Analysis) -> Result<(), Failure> {
        let origin = &self.linking.marker_origin;
        let plan = std::mem::take(&mut self.linking.marker_plan);
        if plan.fields.is_empty() {
            return Ok(());
        }
        let fields = plan
            .fields
            .iter()
            .map(|(p, _)| p.clone())
            .collect::<Vec<_>>();
        let names = fields.iter().cloned().collect();
        let runtime = &mut self.output.runtime.frames.script;
        let workers = ast.marker_drops(runtime, &fields)?;
        let units = [std::mem::take(&mut self.output.code), workers];
        let libraries = self
            .includes
            .iter()
            .map(|(_, body)| body.clone())
            .collect::<Vec<_>>();
        let patch = ast.marker_clocks(origin, units, &libraries, &names, 0)?;
        [self.output.code, *runtime] = patch.units;
        let clocks = patch.clocks.into_iter().collect::<markers::Clocks>();
        let (mut module, fields) = markers::emit(plan.fields, &clocks, &plan.checked, &plan.finite)
            .map_err(Failure::InvalidPlan)?;
        module += &markers::preflight(fields.clone(), &clocks);
        let mut report = vec![];
        for p in &fields {
            report.push(format!(
                "PersistentMarker\tPing\t{p}\tManaged objective pointer"
            ));
            report.push(format!("Partial\tPing\t{p}\tManaged marker transfer"));
            if let Some(c) = clocks.get(p) {
                if let Some(model) = &c.model {
                    report.push(format!("MarkerSeries50\tPing\t{p}\t{model}"));
                }
                report.push(format!("MarkerClock50\tPing\t{p}\t{}\t{}", c.id, c.span));
            }
        }
        self.linking.markers = Pointers {
            module,
            report,
            fields: fields.into_iter().collect(),
        };
        Ok(())
    }
}
