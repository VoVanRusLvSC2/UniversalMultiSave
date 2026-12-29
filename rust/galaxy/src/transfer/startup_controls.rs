//! Emit checks from the same plan that determines UMS12 schema membership.
use crate::{
    inventory::startup_controls::{Array, Plan},
    keys::binding_key,
    templates::{fill, render, sections},
};
use std::collections::HashMap;
use std::sync::LazyLock;
static CHECKS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("StartupChecks")));

#[derive(Default)]
pub struct Output {
    pub lines: Vec<String>,
    pub checks: Vec<String>,
    pub notes: Vec<String>,
    pub verdicts: Vec<(usize, String)>,
}

#[derive(Default)]
struct Slots {
    calls: Vec<String>,
    choices: bool,
}

impl Slots {
    fn emit(&mut self, array: &Array, result: &mut Output) {
        let Array {
            field,
            callback,
            slots,
            parent,
            width,
            verdict,
        } = array;
        let path = format!("{field}[i0]");
        let key = binding_key(&path, "Control");
        let sibling = parent
            .clone()
            .unwrap_or_else(|| format!("{field}[{}]", slots[0].0));
        let mut known = vec![];
        for i in 0..*width {
            let var = format!("{field}[{i}]");
            let index = i.to_string();
            let kind = slots
                .iter()
                .find(|(slot, _)| slot == &index)
                .map(|(_, kind)| kind.as_str());
            let guard = if kind.is_some() {
                known
                    .iter()
                    .map(|other| format!("{var}=={other}"))
                    .collect::<Vec<_>>()
                    .join(" || ")
            } else {
                format!("{var}!=c_invalidDialogControlId")
            };
            if !guard.is_empty() {
                self.calls.push(fill(
                    CHECKS["invalid"],
                    &[("condition", &guard), ("var", &var)],
                ));
            }
            let Some(kind) = kind else { continue };
            let cell = format!("{key}_{i}");
            let values = [
                ("key", cell.as_str()),
                ("var", &var),
                ("sibling", &sibling),
                ("kind", kind),
            ];
            self.calls.push(fill(CHECKS["control"], &values));
            if parent.is_some()
                && matches!(
                    kind,
                    "c_triggerControlTypePulldown" | "c_triggerControlTypeListBox"
                )
            {
                self.choices = true;
                self.calls.push(fill(CHECKS["choice"], &values));
                result
                    .notes
                    .push(format!("ChoiceRows\t{path}\t{i}\t{cell}\t{sibling}"));
            }
            known.push(var);
        }
        let count = slots.len();
        let detail=format!("Single startup dialog, {count} immutable slots. Type, common parent and seat flags checked.");
        result
            .verdicts
            .push((*verdict, format!("Supported\tControl\t{path}\t{detail}")));
        result
            .notes
            .push(format!("StartupSlots\t{path}\t{callback}\t{count}"));
    }
}

pub fn emit(plan: &Plan, workers: &[String]) -> Output {
    let mut result = Output::default();
    for host in &plan.hosts {
        let values = [
            ("key", host.key.as_str()),
            ("child", &host.child),
            ("kind", &host.kind),
        ];
        result.lines.push(render(galaxy!("LocalPanel"), &values));
        result.checks.push(fill(CHECKS["panel"], &values));
        result.notes.push(format!(
            "LocalPanel\t{}\t{}\t{}\tUMSW_Run{}\t{}",
            host.trigger, host.local, host.child, workers[host.owner], host.key
        ));
    }
    let mut slots = Slots::default();
    for array in &plan.arrays {
        slots.emit(array, &mut result);
    }
    if !plan.arrays.is_empty() {
        if slots.choices {
            result.lines.push(galaxy!("StartupChoice").into())
        }
        result.lines.push(render(
            galaxy!("StartupSlots"),
            &[("checks", &slots.calls.join("\n"))],
        ));
        result.checks.push(CHECKS["verify"].into());
    }
    result
}
