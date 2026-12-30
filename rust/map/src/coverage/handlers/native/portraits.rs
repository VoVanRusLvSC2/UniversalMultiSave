//! Restore non-owning selections only after the owning arrays have been bound.
//! The destination and owner may have different axes, even for one selected cell.
use super::{strings, Module, Order, Output, Router};
use serde_json::Value;
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    selections::{proof, Selection},
    Axes, Phase, Plan, Row,
};

#[derive(Default)]
pub(super) struct Portraits {
    plans: proof::Plans,
    fields: proof::Fields,
    index: BTreeMap<String, usize>,
    helpers: Vec<String>,
    readback: BTreeMap<String, String>,
    pub slots: usize,
}

impl Portraits {
    pub(super) fn collect(module: &Module) -> Result<Self, String> {
        let dimensions = module
            .inventory
            .domains
            .fields
            .iter()
            .map(|f| (f.path.as_str(), &f.axes))
            .collect();
        Self::bind(&module.inventory.dialogs["live"], &dimensions)
    }

    fn bind(live: &Value, dims: &BTreeMap<&str, &Axes>) -> Result<Self, String> {
        let selected = &live["selected"];
        let mut out = Self::default();
        let mut steps = super::transfer_paths(selected)?;
        let mut checks = strings(&selected["checks"])?.into_iter();
        let mut reads = Vec::new();
        for line in strings(&selected["report"])? {
            let cols = line.split('\t').collect::<Vec<_>>();
            if let ["SelectionReadback50", _, path, _, _] = cols.as_slice() {
                let check = checks.next().ok_or("Missing selection readback")?;
                if out.readback.insert(path.to_string(), check).is_some() {
                    return Err(format!("Duplicate selection readback for {path}"));
                }
                reads.push(line);
                continue;
            }
            let [tag @ ("DialogSelection50" | "SelectionBinding48"), path, target, owner] =
                cols.as_slice()
            else {
                continue;
            };
            let dialog = *tag == "DialogSelection50";
            let kind = if dialog { "Dialog" } else { "Control" };
            if !steps.remove(*path)
                || path == target
                || out
                    .index
                    .insert(path.to_string(), out.plans.len())
                    .is_some()
            {
                return Err(format!("Invalid selection transfer for {path}"));
            }
            let axes = dims
                .get(*path)
                .ok_or_else(|| format!("Missing selection field {path}"))?;
            let slots = dims
                .get(*target)
                .ok_or_else(|| format!("Missing selection owner {target}"))?;
            let link = live["links"]
                .as_array()
                .ok_or("Missing control links")?
                .iter()
                .find(|r| r[0] == *target);
            let parent = link.and_then(|r| r[1].as_str());
            if parent.unwrap_or("-") != *owner
                || dialog
                    && (link.is_some()
                        || !live["startup"]["steps"]
                            .as_array()
                            .is_some_and(|rows| rows.iter().any(|r| r[0] == *target)))
            {
                return Err(format!("Unverified selection owner for {path}"));
            }
            out.slots = out.slots.max(slots.len());
            out.fields
                .push((path.to_string(), kind.into(), (**axes).clone()));
            out.plans.push((
                path.to_string(),
                Selection {
                    target: target.to_string(),
                    axes: (**slots).clone(),
                    dialog,
                    parent: parent.map(str::to_owned),
                    native: link.and_then(|r| r[3].as_str()).map(str::to_owned),
                },
            ));
        }
        if !steps.is_empty()
            || checks.next().is_some()
            || out
                .plans
                .iter()
                .any(|(_, p)| out.index.contains_key(&p.target))
        {
            return Err("Incomplete selection ownership".into());
        }
        // Verify that the inventory still describes the same target dimensions
        // and native type as the helpers compiled during inspection.
        let (mut helpers, _) = proof::emit(&out.plans)?;
        let mut evidence = proof::Evidence::default();
        for ((path, plan), (_, _, axes)) in out.plans.iter().zip(&out.fields) {
            if plan.dialog || plan.native.is_some() && plan.parent.is_some() {
                evidence.readback(path, plan, axes)?;
            }
        }
        helpers.extend(evidence.helpers);
        if evidence.notes != reads
            || evidence.checks != strings(&selected["checks"])?
            || helpers != strings(&selected["helpers"])?
        {
            return Err("Selection proofs disagree with the scheduled fields".into());
        }
        out.helpers = helpers;
        Ok(out)
    }

    pub(super) fn kind(&self, path: &str) -> Option<&'static str> {
        let i = *self.index.get(path)?;
        Some(if self.plans[i].1.dialog {
            "Dialog"
        } else {
            "Control"
        })
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router.widgets.aliases.extend(self.index.keys().cloned());
    }

    pub(super) fn order(&self, order: &mut Order) {
        order.aliases.extend(self.index.keys().cloned());
    }

    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        _checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        if self.plans.is_empty() {
            return Ok(());
        }
        // SelectionUse50 can come from either a projected or a split child.
        // Certify only after both sets of owner evidence have been installed.
        for (path, plan) in &self.plans {
            let target = &plan.target;
            report.push(if plan.dialog {
                format!("Partial\tDialog\t{path}\tPage reference into {target}. Slot and presence checked. Requires restored owner.")
            } else {
                format!("Partial\tControl\t{path}\tSelection into {target}. Requires restored owner.")
            });
        }
        let proof = proof::certify(&self.plans, &self.fields, report)?;
        for (i, line) in proof.edits {
            report[i] = line;
        }
        lines.extend_from_slice(&self.helpers);
        Ok(())
    }

    pub(super) fn step(&self, plan: &Plan, row: &Row, _index: bool) -> Result<Output, String> {
        let i = *self.index.get(&row.path).ok_or("Unknown selection")?;
        let (_, kind, axes) = &self.fields[i];
        if axes != &row.axes || kind != &row.kind {
            return Err(format!("Changed selection layout for {}", row.path));
        }
        let (code, checks) = self.plans[i].1.transfer(
            row.phase,
            &row.field,
            axes,
            &row.key_line,
            &plan.conflicts,
        )?;
        let mut out = Output {
            code,
            checks,
            ..Default::default()
        };
        if row.phase == Phase::Save {
            out.readback.extend(self.readback.get(&row.path).cloned());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn selected_page_uses_owner_slots_and_preserves_vacancy() {
        let path = "page[i0]";
        let target = "panels[i0][i1]";
        let axes = vec![("i0".into(), "4".into())];
        let slots = vec![("i0".into(), "2".into()), ("i1".into(), "5".into())];
        let dims = BTreeMap::from([(path, &axes), (target, &slots)]);
        let plans = vec![(
            path.into(),
            Selection {
                target: target.into(),
                axes: slots.clone(),
                parent: None,
                native: None,
                dialog: true,
            },
        )];
        let (mut helpers, mut report) = proof::emit(&plans).unwrap();
        let mut evidence = proof::Evidence::default();
        evidence.readback(path, &plans[0].1, &axes).unwrap();
        helpers.extend(evidence.helpers);
        report.extend(evidence.notes);
        report.push(format!("PageUses50\t{path}\t{target}\t-"));
        let mut live = json!({
            "selected":{"report":report,"helpers":helpers,"checks":evidence.checks,"steps":[[path]]},
            "links":[], "startup":{"steps":[[target]]}
        });
        let ui = Portraits::bind(&live, &dims).unwrap();
        assert_eq!(ui.slots, 2);
        let mut order = Order {
            rows: vec![
                (path.into(), "Dialog".into()),
                (target.into(), "Dialog".into()),
            ],
            ..Default::default()
        };
        ui.order(&mut order);
        assert_eq!(order.indices(true).unwrap().0, vec![1, 0]);
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let emit = |phase| {
            let row = plan.row(path, "Dialog", axes.clone(), phase).unwrap();
            ui.step(&plan, &row, false).unwrap()
        };
        let save = emit(Phase::Save);
        assert_eq!(save.readback.len(), 1);
        assert!(save.checks.join("\n").contains("Empty50"));
        assert!(emit(Phase::Prepare)
            .code
            .contains("page[i0]=panels[slot0][slot1]"));
        ui.install(&mut vec![], &mut vec![], &mut report).unwrap();
        assert!(report
            .last()
            .unwrap()
            .starts_with("Supported\tDialog\tpage[i0]\t"));
        live["startup"]["steps"] = json!([]);
        assert!(Portraits::bind(&live, &dims).is_err());
    }
}
