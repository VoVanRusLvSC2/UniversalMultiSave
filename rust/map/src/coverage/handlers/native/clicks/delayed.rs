//! A delayed click stores a bit for each comparison, so the order is part
//! of the bank format. Each referenced slot needs a verified constructor,
//! including its window, before the equality set can be restored.
use super::super::{dialog_proofs::Dialogs, ui, Module};
use super::Clicks;
use std::collections::BTreeMap;
use ums_galaxy::{
    field_schema::{Schema, Value},
    transfer::{
        pipeline::{Field, Pipeline, Program},
        selectors, Output, Phase, Row,
    },
};

impl Clicks {
    pub(in super::super) fn sign_delayed(&self, schema: &mut Schema) {
        for (path, (_, targets)) in &self.delayed {
            schema.add(
                "delayed-clicks49",
                &[
                    Value::Text(path.clone()),
                    Value::List(targets.iter().cloned().map(Value::Text).collect()),
                ],
            );
        }
    }
}

fn approved(report: &[String], kind: &str, path: &str) -> bool {
    let mut verdicts = report.iter().filter_map(|line| {
        let mut cols = line.split('\t');
        let status = cols.next()?;
        (matches!(status, "Supported" | "Partial" | "Unsupported")
            && cols.next()? == kind
            && cols.next()? == path)
            .then_some(status)
    });
    verdicts.next() == Some("Supported") && verdicts.next().is_none()
}

// Every literal is checked, even when multiple bits share one array transfer.
fn buttons<'a>(targets: &[String], fields: &'a [Field]) -> Option<BTreeMap<&'a str, &'a Field>> {
    let mut result = BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    for target in targets {
        if !seen.insert(target) {
            return None;
        }
        let (path, slot) = match target.strip_suffix(']').and_then(|p| p.rsplit_once('[')) {
            Some((head, index)) => (format!("{head}[i0]"), Some(index.parse::<usize>().ok()?)),
            None => (target.clone(), None),
        };
        let mut rows = fields.iter().filter(|f| f.path == path);
        let field = rows.next()?;
        if field.kind != "Control" || rows.next().is_some() {
            return None;
        }
        match (slot, field.axes.as_slice()) {
            (None, []) => {}
            (Some(i), [(axis, width)]) if axis == "i0" && i < width.parse::<usize>().ok()? => {}
            _ => return None,
        }
        result.insert(field.path.as_str(), field);
    }
    (!result.is_empty()).then_some(result)
}

fn verify_transfer(
    field: &Field,
    pipeline: &Pipeline<'_>,
    body: &Program,
    emit: impl Fn(&Row) -> Result<Output, String>,
) -> Result<(), String> {
    for phase in [Phase::Save, Phase::Prepare, Phase::Restore] {
        if phase == Phase::Restore && field.kind == "Control" {
            continue;
        }
        let row = pipeline
            .plan
            .row(&field.path, &field.kind, field.axes.clone(), phase)?;
        let out = emit(&row)?;
        if !body.confirms(pipeline, &row, &out)?
            || (row.save() && field.kind == "Control" && !body.unique_guards(&out))
        {
            return Err(format!(
                "Incomplete delayed click {phase:?} transfer for {}",
                field.path
            ));
        }
    }
    Ok(())
}

// The parent may still be missing unrelated decoration. Require the exact
// projected factory and a dense, identical owner axis for this reference.
fn owners(
    targets: &[String],
    child: &str,
    parent: &str,
    report: &[String],
) -> Option<Vec<(String, String)>> {
    let edge = format!("WindowEdge49\tControl\t{child}\t{parent}\t{parent}");
    let live = format!("LiveOwnerCheck\tControl\t{child}\t{parent}");
    let root = format!("WindowRoot49\tDialog\t{parent}\t");
    if report.iter().filter(|s| **s == edge).count() != 1
        || report.iter().filter(|s| **s == live).count() != 1
        || report.iter().filter(|s| s.starts_with(&root)).count() != 1
    {
        return None;
    }
    let mut result = vec![];
    for target in targets {
        if target == child && !parent.contains('[') {
            result.push((target.clone(), parent.to_string()));
        } else if let Some((head, index)) =
            target.strip_suffix(']').and_then(|s| s.rsplit_once('['))
        {
            if format!("{head}[i0]") == child && index.parse::<usize>().ok()?.to_string() == index {
                result.push((
                    target.clone(),
                    parent.replace("[i0]", &format!("[{index}]")),
                ));
            }
        }
    }
    (!result.is_empty()).then_some(result)
}

impl ui::Routes {
    pub(in super::super) fn certify_delayed(
        &self,
        module: &Module,
        dialogs: &Dialogs,
        pipeline: &Pipeline<'_>,
        body: &mut Program,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        let schedule = pipeline.schedule;
        let fields = &schedule.fields;
        let step = |row: &Row| self.step(module, pipeline.plan, row, pipeline.setup.index_controls);
        let before = |path: &str| {
            schedule
                .prepare
                .iter()
                .position(|&i| fields[i].path == path)
        };
        for (path, (handle, targets)) in &self.clicks.delayed {
            let pending = format!("Partial\tControl\t{path}\tEvent choice rebound after layout");
            let Some(children) =
                buttons(targets, fields).filter(|_| approved(report, "trigger", handle))
            else {
                report.push(pending);
                continue;
            };
            let mut complete = true;
            let mut guards = vec![];
            for (child, field) in children {
                let parent = match self.codec(module, child) {
                    "projected" => self.projected.button_parent(child),
                    "direct" if self.builders.direct(child) => {
                        module.linking.widgets.get(child).and_then(|widget| {
                            let (kind, parent, mode) = widget.built.as_ref()?;
                            (kind == selectors::BUTTON
                                && mode == "Child"
                                && widget.parent.as_ref() == Some(parent)
                                && dialogs.get(parent).is_some())
                            .then_some(parent.as_str())
                        })
                    }
                    _ => None,
                };
                let Some(parent) = parent else {
                    complete = false;
                    break;
                };
                let Some(window) = fields
                    .iter()
                    .find(|f| f.path == parent && f.kind == "Dialog")
                else {
                    complete = false;
                    break;
                };
                if !approved(report, "Control", child)
                    || !matches!((before(parent),before(child)),(Some(p),Some(c)) if p<c)
                    || (!window.axes.is_empty() && window.axes != field.axes)
                    || [child, parent].iter().any(|p| {
                        pipeline.plan.sparse.contains(*p) || schedule.branches.contains_key(*p)
                    })
                {
                    complete = false;
                    break;
                }
                if !approved(report, "Dialog", parent) {
                    if self.codec(module, child) != "projected"
                        || !self.projected.pending_window(parent)
                    {
                        complete = false;
                        break;
                    }
                    let Some(identities) = owners(targets, child, parent, report) else {
                        complete = false;
                        break;
                    };
                    guards.extend(identities);
                }
                // Dialogs::verify already confirmed all scalar builder phases.
                if dialogs.get(parent).is_none() {
                    verify_transfer(window, pipeline, body, step)?;
                }
                verify_transfer(field, pipeline, body, step)?;
            }
            if complete && !guards.is_empty() {
                let key = ums_galaxy::keys::binding_key(path, "Control");
                for (button, parent) in guards {
                    body.readback
                        .push(ums_galaxy::transfer::clicks::owner_guard(
                            &key, &button, &parent,
                        ));
                    report.push(format!("ChoiceOwner52\t{path}\t{button}\t{parent}"));
                }
            }
            report.push(if complete {
                format!("Supported\tControl\t{path}\tComparison-only click. All {} targets, parent transfers and post-layout equality set checked.",targets.len())
            } else {
                pending
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::transfer::{
        closing::Closing, phases::Setup, pipeline::Schedule, router::Router, surface, Plan,
    };

    fn field(path: &str, width: Option<usize>) -> Field {
        Field {
            path: path.into(),
            kind: "Control".into(),
            axes: width
                .into_iter()
                .map(|n| ("i0".into(), n.to_string()))
                .collect(),
        }
    }

    #[test]
    fn projected_clicks_need_the_exact_live_owner_and_factory() {
        let targets = vec!["buttons[2]".into(), "other".into(), "buttons[1]".into()];
        let child = "buttons[i0]";
        let parent = "menus[i0]";
        let lines = vec![
            format!("WindowEdge49\tControl\t{child}\t{parent}\t{parent}"),
            format!("LiveOwnerCheck\tControl\t{child}\t{parent}"),
            format!("WindowRoot49\tDialog\t{parent}\t1"),
        ];
        assert_eq!(
            owners(&targets, child, parent, &lines).unwrap(),
            vec![
                ("buttons[2]".into(), "menus[2]".into()),
                ("buttons[1]".into(), "menus[1]".into())
            ]
        );
        for i in 0..3 {
            let mut bad = lines.clone();
            bad[i] = bad[i].replace("menus[i0]", "menus[1]");
            assert!(owners(&targets, child, parent, &bad).is_none());
        }
    }

    #[test]
    fn every_bit_needs_a_declared_slot_even_when_transfers_are_shared() {
        let fields = [field("menu.buttons[i0]", Some(3)), field("exit", None)];
        let mut targets = vec![
            "exit".into(),
            "menu.buttons[1]".into(),
            "menu.buttons[2]".into(),
        ];
        assert_eq!(buttons(&targets, &fields).unwrap().len(), 2);
        for bad in [
            "missing",
            "exit",
            "exit[0]",
            "menu.buttons",
            "menu.buttons[-1]",
            "menu.buttons[3]",
        ] {
            targets[2] = bad.into();
            assert!(buttons(&targets, &fields).is_none());
        }
        let mut rows = vec!["Supported\tDialog\thost\tBound".into()];
        assert!(approved(&rows, "Dialog", "host"));
        assert!(!approved(&rows, "Control", "host"));
        rows.push("Partial\tDialog\thost\tSurviving only".into());
        assert!(!approved(&rows, "Dialog", "host"));
    }

    #[test]
    fn reordered_bits_change_the_bank_signature() {
        let mut clicks = Clicks::default();
        clicks.delayed.insert(
            "choice".into(),
            ("listener".into(), vec!["first".into(), "second".into()]),
        );
        let signature = |c: &Clicks| {
            let mut schema = Schema::default();
            c.sign_delayed(&mut schema);
            schema.key()
        };
        let original = signature(&clicks);
        clicks.delayed.get_mut("choice").unwrap().1.reverse();
        assert_ne!(original, signature(&clicks));
    }

    #[test]
    fn direct_target_needs_capture_prepare_and_both_binding_guards() {
        let schedule = Schedule {
            fields: vec![field("exit", None)],
            common: vec![0],
            prepare: vec![0],
            bounds: Default::default(),
            branches: Default::default(),
            live: Default::default(),
            images: Default::default(),
        };
        let pipeline = Pipeline {
            plan: &Plan {
                expanded: true,
                ..Default::default()
            },
            schedule: &schedule,
            setup: &Setup::default(),
            closing: &Closing::default(),
            router: &Router::default(),
        };
        let button = surface::Control {
            parent: Some("window".into()),
            built: Some((selectors::BUTTON.into(), "window".into(), "Child".into())),
            position: Some(surface::Position::default()),
            ..Default::default()
        };
        let emit = |row: &Row| match row.phase {
            Phase::Save => button.capture(pipeline.plan, row, &row.key_line),
            Phase::Prepare => Ok(button.prepare(pipeline.plan, row)),
            _ => Ok(Output::default()),
        };
        let mut body = pipeline
            .compile(vec![], vec![], vec![], |site, _| emit(site.row))
            .unwrap();
        let verify = |body: &Program| verify_transfer(&schedule.fields[0], &pipeline, body, emit);
        verify(&body).unwrap();
        let checks = std::mem::take(&mut body.checks);
        assert!(verify(&body).is_err());
        body.checks = checks;
        let probes = std::mem::take(&mut body.readback);
        assert!(verify(&body).is_err());
        body.readback = probes;
        for marker in ["UMSX_Control(k,exit,true)", "UMSX_Child"] {
            let i = body.lines.iter().position(|s| s.contains(marker)).unwrap();
            let original = std::mem::take(&mut body.lines[i]);
            assert!(verify(&body).is_err());
            body.lines[i] = original;
        }
    }
}
