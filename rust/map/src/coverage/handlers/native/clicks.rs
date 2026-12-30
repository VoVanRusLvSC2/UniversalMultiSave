//! Click choices carry a selector slot or a set of matching targets. The
//! router saves the choice once, then the readback pass resolves new IDs.
mod delayed;

use super::{builders::Builders, strings, surface, Module, Names, Output, Router};
use serde_json::Value;
use std::collections::BTreeMap;
use ums_galaxy::transfer::{clicks, selectors, Phase, Plan, Row};

#[derive(Default)]
pub(super) struct Clicks {
    selectors: Names,
    delayed: BTreeMap<String, (String, Vec<String>)>,
    windows: BTreeMap<String, Vec<String>>,
    modules: Vec<String>,
    checks: Vec<String>,
    notes: Vec<String>,
    pub readback: Vec<String>,
}

fn read<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid click projection: {e}"))
}

impl Clicks {
    pub(super) fn collect(module: &Module, builders: &mut Builders) -> Result<Self, String> {
        let d = &module.inventory.dialogs;
        let mut report = strings(&d["report"])?;
        let mut out = Self::default();
        let mut plans = BTreeMap::new();
        let mut delayed = clicks::Clicks::new();
        let fields = &module.inventory.domains.fields;
        let field = |path: &str| {
            fields
                .iter()
                .find(|f| f.path == path && f.kind == "int")
                .ok_or_else(|| format!("Missing click storage for {path}"))
        };
        let mut callbacks = Names::new();
        let mut targets = Names::new();
        for line in &report {
            let parts = line.split('\t').collect::<Vec<_>>();
            match parts.as_slice() {
                ["SelectorClick49", "Control", path, _, _, expr, count]
                    if selectors::shape(path) == selectors::shape(expr)
                        && count.parse::<usize>().is_ok_and(|n| n > 0) =>
                {
                    callbacks.insert(path.to_string());
                }
                ["SelectorArray49", "Control", path, owners, widths] => {
                    let f = field(path)?;
                    let buttons = owners.split(',').map(String::from).collect::<Vec<_>>();
                    if !f.axes.iter().map(|(_, n)| n.as_str()).eq(widths.split(','))
                        || !selectors::valid_layout(path, &f.axes, &buttons)
                        || !out.selectors.insert(f.path.clone())
                    {
                        return Err(format!(
                            "Invalid selector dimensions or ownership for {path}"
                        ));
                    }
                    for button in &buttons {
                        let linked = module.linking.widgets.get(button).is_some_and(|widget| {
                            widget.built.as_ref().is_some_and(|(native, parent, mode)| {
                                native == selectors::BUTTON
                                    && mode == "Child"
                                    && widget.parent.as_ref() == Some(parent)
                            })
                        });
                        if !linked || !builders.direct(button) || !targets.insert(button.clone()) {
                            return Err(format!("Invalid selector button {button}"));
                        }
                        out.notes.push(format!("Supported\tControl\t{button}\tBuilder stock control. Selector rebound. Fade interpolation approximate. Staged worker verified."));
                    }
                    plans.insert(f.path.clone(), (f.axes.clone(), buttons));
                    out.notes.push(format!("Supported\tControl\t{path}\tClick selector. Rebind checked scalar owners after layout."));
                }
                ["DelayedClick49", "Control", path, handle, _, _, _, targets] => {
                    let f = field(path)?;
                    if !f.axes.is_empty() || out.delayed.contains_key(*path) {
                        return Err(format!("Invalid delayed click {path}"));
                    }
                    let choices: Vec<_> = targets.split(',').map(String::from).collect();
                    delayed.insert(f.path.clone(), choices.clone());
                    out.delayed
                        .insert(f.path.clone(), (handle.to_string(), choices));
                }
                _ => {}
            }
        }
        if callbacks != out.selectors || out.delayed.keys().any(|path| out.selectors.contains(path))
        {
            return Err("Missing or conflicting click ownership".into());
        }
        out.link(&d["selectors"], selectors::emit(plans.clone())?)?;
        out.link(&d["delayed"], clicks::emit(delayed)?)?;
        if plans.is_empty() {
            return Ok(out);
        }
        let candidates: BTreeMap<String, (Vec<String>, selectors::Tests)> =
            read(&d["recipes"]["selector_windows"])?;
        let candidates = candidates
            .into_iter()
            .map(|(p, (members, tests))| (p, members, tests))
            .collect();
        report.extend_from_slice(builders.verdicts());
        let mut input = selectors::windows::Inputs {
            pending: Default::default(),
            available: Default::default(),
            private: strings(&d["private"])?.into_iter().collect(),
            children: Default::default(),
            includes: module.linking.imports.clone(),
            order: vec![],
            built: Default::default(),
            selectors: plans.into_iter().collect(),
        };
        for (i, line) in report.iter().enumerate() {
            if let ["Partial", "Dialog", name, _] = line.split('\t').collect::<Vec<_>>().as_slice()
            {
                if builders.kind(name) == Some("Dialog") {
                    input.pending.insert(name.to_string(), i);
                    input.available.insert(name.to_string());
                }
            }
        }
        for f in fields {
            if builders.direct(&f.path) {
                input.order.push(f.path.clone());
                input.children.insert(f.path.clone());
                if let Some(binding) = &module.linking.widgets[&f.path].built {
                    input.built.insert(f.path.clone(), binding.clone());
                }
            }
        }
        let (edits, notes, lines, owners) = input.bind(&report, candidates, vec![]);
        if !owners.is_empty() {
            out.modules.push(
                include_str!("../../../../../../src/ums_scenario/galaxy/WindowGraph49.galaxy")
                    .into(),
            );
            out.modules.push(
                include_str!("../../../../../../src/ums_scenario/galaxy/PrivateWindow49.galaxy")
                    .into(),
            );
        }
        for (parent, members) in owners {
            builders.release_window(&parent)?;
            out.windows.insert(parent, members);
        }
        out.notes.extend(edits.into_iter().map(|(_, line)| line));
        out.notes.extend(notes);
        out.modules.extend(lines);
        Ok(out)
    }

    // The analysis snapshot and the final router must agree on every target,
    // including the order of alternatives and both verification phases.
    fn link(&mut self, artifact: &Value, generated: selectors::Emitted) -> Result<(), String> {
        if read::<selectors::Emitted>(artifact)? != generated {
            return Err("Click target list differs from the verified projection".into());
        }
        self.modules.extend(generated.0);
        self.checks.extend(generated.1);
        self.readback.extend(generated.2);
        Ok(())
    }

    pub(super) fn kind(&self, path: &str) -> Option<&'static str> {
        if self.windows.contains_key(path) {
            Some("Dialog")
        } else if self.selectors.contains(path) || self.delayed.contains_key(path) {
            Some("Control")
        } else {
            None
        }
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router
            .widgets
            .selectors
            .extend(self.selectors.iter().cloned());
        router.widgets.clicks.extend(self.delayed.keys().cloned());
        router.widgets.dialogs.extend(self.windows.keys().cloned());
    }

    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        for body in &self.modules {
            if !lines.iter().any(|s| s.trim() == body.trim()) {
                lines.push(body.clone());
            }
        }
        checks.extend_from_slice(&self.checks);
        for line in report.iter_mut() {
            if line.starts_with("EventToken\t")
                && line
                    .split('\t')
                    .nth(2)
                    .is_some_and(|p| self.delayed.contains_key(p))
            {
                *line = line.replace(
                    "Same-session click ID only",
                    "Event choice rebound after layout",
                );
            }
        }
        report.extend_from_slice(&self.notes);
        Ok(())
    }

    pub(super) fn step(&self, plan: &Plan, row: &Row, index: bool) -> Result<Output, String> {
        let members = self
            .windows
            .get(&row.path)
            .ok_or("Click selector bypassed router")?;
        if row.phase == Phase::Refresh {
            return Ok(Output {
                code: surface::refresh(row, index),
                ..Default::default()
            });
        }
        surface::Dialog {
            private: true,
            builder: true,
            private_children: Some(members.clone()),
            ..Default::default()
        }
        .emit(plan, row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selector_readback_uses_the_same_order_as_capture() {
        let mut plans = BTreeMap::from([(
            "choice[i0]".into(),
            (
                vec![("i0".into(), "2".into())],
                vec!["left".into(), "right".into()],
            ),
        )]);
        let emitted = selectors::emit(plans.clone()).unwrap();
        let snapshot = serde_json::json!(&emitted);
        let mut clicks = Clicks::default();
        clicks.link(&snapshot, emitted).unwrap();
        assert_eq!(clicks.checks.len(), 1);
        assert!(clicks.readback[0].contains("(2)"));
        plans.get_mut("choice[i0]").unwrap().1.reverse();
        assert!(clicks
            .link(&snapshot, selectors::emit(plans).unwrap())
            .is_err());
    }
}
