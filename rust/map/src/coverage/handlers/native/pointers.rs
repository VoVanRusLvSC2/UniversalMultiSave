//! Match markers on the original map, then resolve timed writes and release
//! sites again in the final workers. Offsets change when waits are lifted.
use super::{Analysis, Hooks, Module, Names};
use ums_galaxy::{inventory::domains::root, markers, transfer::registry::layout::declaration};
use ums_recovery::Failure;

#[derive(Default)]
pub(in crate::coverage::handlers) struct Pointers {
    // Scheduled storage paths use loop axes. The marker codec uses literal cells.
    fields: Names,
    module: String,
    report: Vec<String>,
}

impl Pointers {
    // Legacy marker banks have no serial, history or remaining-time payload.
    // Keep unrelated maps on their existing schema.
    pub(super) fn array_signature(&self) -> Option<String> {
        self.report
            .iter()
            .any(|r| r.starts_with("MarkerArray50\t"))
            .then(|| {
                self.report
                    .iter()
                    .filter(|r| {
                        r.starts_with("MarkerArray50\t")
                            || r.starts_with("MarkerClock50\t")
                            || r.starts_with("MarkerSeries50\t")
                    })
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("\n")
            })
    }

    pub(super) fn owns(&self, path: &str) -> bool {
        self.fields.contains(path)
    }
    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        hooks: &mut Hooks,
        report: &mut Vec<String>,
    ) {
        if self.module.is_empty() {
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
        let mut patch = ast.marker_clocks(origin, units, &libraries, &names, 0)?;
        markers::arrays::track(origin, &libraries, &plan.fields, &mut patch)
            .map_err(Failure::InvalidPlan)?;
        let mut checked = plan.checked;
        let mut finite = plan.finite;
        for (field, _) in &patch.clocks {
            if markers::arrays::cell(field).is_some() {
                checked.insert(field.clone());
                finite.insert(field.clone());
            }
        }
        [self.output.code, *runtime] = patch.units;
        let clocks = patch.clocks.into_iter().collect::<markers::Clocks>();
        let (mut module, fields) =
            markers::emit(plan.fields, &clocks, &checked, &finite).map_err(Failure::InvalidPlan)?;
        module += &markers::preflight(fields.clone(), &clocks);
        // A direct array may use a computed cursor only if every slot has a
        // factory. Sparse record members require literal uses covered by the
        // emitted cells. Both cases must account for releases in final workers.
        let excluded: Names = fields
            .iter()
            .map(|p| root(p))
            .filter(|name| libraries.iter().any(|body| body.contains(*name)))
            .map(String::from)
            .collect();
        let evidence = markers::owners::Inputs {
            original: origin,
            transformed: &format!("{}\n{runtime}", self.output.code),
            code: &module,
            workers: runtime,
            excluded,
            clocks,
            ..Default::default()
        };
        let (fields, report) = ownership(
            &evidence,
            &fields,
            &self.inventory.domains.fields,
            &self.inventory.handles,
        );
        self.linking.markers = Pointers {
            module,
            report,
            fields,
        };
        Ok(())
    }
}

fn ownership(
    evidence: &markers::owners::Inputs<'_>,
    fields: &[String],
    domains: &[ums_galaxy::inventory::policy::Field],
    handles: &ums_galaxy::handles::Evidence,
) -> (Names, Vec<String>) {
    let claims = evidence.classify(fields.iter().cloned().collect());
    let mut report = vec![];
    for p in fields {
        report.push(format!(
            "PersistentMarker\tPing\t{p}\tManaged objective pointer"
        ));
        if let Some(c) = evidence.clocks.get(p) {
            if let Some((root, 0)) = markers::arrays::cell(p) {
                if let Some(receipt) = markers::arrays::receipt(evidence.workers, root) {
                    report.push(format!("MarkerArray50\tPing\t{root}\t{receipt}"));
                }
            }
            if let Some(model) = &c.model {
                report.push(format!("MarkerSeries50\tPing\t{p}\t{model}"));
            }
            report.push(format!("MarkerClock50\tPing\t{p}\t{}\t{}", c.id, c.span));
        }
    }
    let mut storage = Names::new();
    for field in domains {
        let path = &field.path;
        let family = declaration(path);
        let Some(detail) = claims.owners.get(&family) else {
            continue;
        };
        if field.axes.is_empty() && !fields.contains(path) {
            continue;
        }
        // The original map proof does not cover writes from an include.
        if !field.axes.is_empty() && evidence.excluded.contains(root(path)) {
            continue;
        }
        if field.kind != "Ping"
            && (field.kind != "int"
                || handles
                    .hints
                    .get(&family)
                    .is_some_and(|kind| *kind != "Ping"))
        {
            continue;
        }
        let status = if claims.verified.contains(&family) {
            "Supported"
        } else {
            "Partial"
        };
        report.push(format!("{status}\tPing\t{path}\t{detail}"));
        storage.insert(path.clone());
    }
    (storage, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::inventory::policy::Field;

    fn array(path: &str) -> Field {
        Field {
            path: path.into(),
            kind: "int".into(),
            axes: vec![("i0".into(), "2".into())],
        }
    }

    #[test]
    fn dynamic_ownership_needs_all_cells_and_matching_worker_release() {
        let domains = [array("gv_markers[i0]")];
        let slots = ["gv_markers[0]".into(), "gv_markers[1]".into()];
        let mut evidence = markers::owners::Inputs {
            original: "int[2] gv_markers; void Clear() { PingDestroy(gv_markers[EventPlayer()]); }",
            transformed: "UMSR47_Drop_gv_markers(uwEventPlayer);",
            ..Default::default()
        };
        let resolve = |facts: &markers::owners::Inputs, fields: &[String]| {
            ownership(facts, fields, &domains, &Default::default())
        };
        let (fields, report) = resolve(&evidence, &slots);
        assert!(fields.contains("gv_markers[i0]"));
        assert_eq!(
            report
                .iter()
                .filter(|l| l.starts_with("PersistentMarker\t"))
                .count(),
            2
        );
        assert!(report
            .iter()
            .any(|l| l.starts_with("Partial\tPing\tgv_markers[i0]\t")));
        assert!(resolve(&evidence, &slots[..1]).0.is_empty());
        evidence.transformed = "PingDestroy(gv_markers[uwEventPlayer]);";
        assert!(resolve(&evidence, &slots).0.is_empty());
    }

    #[test]
    fn sparse_member_claims_only_proven_literals_with_readback() {
        let domains = [array("gv_menu.lv_pin[i0]"), array("gv_menu.lv_other[i0]")];
        let path = "gv_menu.lv_pin[0]";
        let (code, fields) = markers::emit(
            vec![(path.into(), "Create();".into())],
            &Default::default(),
            &Names::from([path.into()]),
            &Names::new(),
        )
        .unwrap();
        let mut evidence = markers::owners::Inputs {
            original: "void Set() { gv_menu.lv_pin[0] = PingLastCreated(); }",
            code: &code,
            ..Default::default()
        };
        let (owned, report) = ownership(&evidence, &fields, &domains, &Default::default());
        assert_eq!(owned, Names::from(["gv_menu.lv_pin[i0]".into()]));
        assert!(report
            .iter()
            .any(|l| l.starts_with("Supported\tPing\tgv_menu.lv_pin[i0]\t")));
        evidence.original = "void Set() { gv_menu.lv_pin[1] = PingLastCreated(); }";
        assert!(ownership(&evidence, &fields, &domains, &Default::default())
            .0
            .is_empty());
    }
}
