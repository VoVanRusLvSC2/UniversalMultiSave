//! A Recovery XML verdict applies only to the transfer that implements it.
//! Check the final field loops and both guard lists before replacing a fallback.
use super::{strings, ui, Module};
use ums_galaxy::{
    inventory::stock,
    transfer::{
        pipeline::{Field, Pipeline, Program},
        surface::Control,
        Phase,
    },
};

fn check_transfer(
    field: &Field,
    control: &Control,
    pipeline: &Pipeline<'_>,
    body: &Program,
) -> Result<(), String> {
    let path = &field.path;
    for phase in [Phase::Save, Phase::Prepare] {
        let row = pipeline
            .plan
            .row(path, "Control", field.axes.clone(), phase)?;
        let transfer = if row.save() {
            control.capture(pipeline.plan, &row, &row.key_line)?
        } else {
            control.prepare(pipeline.plan, &row)
        };
        if !body.confirms(pipeline, &row, &transfer)? {
            return Err(format!("Incomplete XML {phase:?} transfer for {path}"));
        }
    }
    Ok(())
}

pub(super) fn verified(
    module: &Module,
    routes: &ui::Routes,
    pipeline: &Pipeline<'_>,
    body: &Program,
) -> Result<Vec<String>, String> {
    let linked = &module.linking.xml_owners;
    for field in &pipeline.schedule.fields {
        if !routes.existing.menu_button(&field.path) {
            continue;
        }
        for phase in [Phase::Save, Phase::Prepare] {
            let row = pipeline
                .plan
                .row(&field.path, "Control", field.axes.clone(), phase)?;
            let expected = routes
                .existing
                .guard_menu(&row, module.widget_step(pipeline.plan, &row, false)?)?;
            if routes.codec(module, &field.path) != "startup-menu-v1"
                || !body.confirms(pipeline, &row, &expected)?
            {
                return Err(format!(
                    "Incomplete startup button {phase:?} transfer for {}",
                    field.path
                ));
            }
        }
    }
    if linked.approvals.is_empty() {
        return Ok(vec![]);
    }
    let mut verified = vec![];
    for field in &pipeline.schedule.fields {
        let path = &field.path;
        let Some(verdict) = linked.approvals.get(path) else {
            continue;
        };
        if field.kind != "Control" || routes.codec(module, path) != "direct" {
            continue;
        }
        let control = linked
            .controls
            .get(path)
            .ok_or_else(|| format!("Missing XML owner for {path}"))?;
        check_transfer(field, control, pipeline, body)?;
        verified.push(verdict.clone());
    }

    // Attached children rely on both a proven parent and a non-vacant slot.
    // Reconstruct these from the bindings actually published by preparation.
    let mut evidence = strings(&module.triggers["report"])?;
    evidence.extend_from_slice(&verified);
    evidence.extend_from_slice(&linked.notes);
    evidence.extend_from_slice(&body.report);
    let families = stock::report::verify(&evidence)?;
    for (path, slots) in families.arrays {
        if !linked.checks.contains(&slots.guard(&path, 1))
            || !linked.readback.contains(&slots.guard(&path, 2))
        {
            return Err(format!("Incomplete XML slot guards for {path}"));
        }
    }
    for part in families.children {
        if !linked.checks.contains(&part.guard(true))
            || !linked.readback.contains(&part.guard(false))
        {
            return Err(format!(
                "Incomplete XML attachment guards for {}",
                part.path
            ));
        }
    }
    Ok(verified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::transfer::{
        closing::Closing, phases::Setup, pipeline::Schedule, router::Router, surface::Frame,
        Output, Plan,
    };

    #[test]
    fn missing_preflight_readback_or_prepare_cannot_certify_a_passive_binding() {
        exercise_binding("c_triggerControlTypePanel", None);
    }

    #[test]
    fn caption_recipe_must_survive_lowering_to_the_correct_control() {
        exercise_binding(
            "c_triggerControlTypeLabel",
            Some("\"Param/Value/Test\"".into()),
        );
    }

    fn exercise_binding(kind: &str, initial_caption: Option<String>) {
        let schedule = Schedule {
            fields: vec![Field {
                path: "hud".into(),
                kind: "Control".into(),
                axes: vec![],
            }],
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
            closing: &Closing {
                labels: [("k".into(), "umsLocal_k".into())].into(),
                ..Default::default()
            },
            router: &Router::default(),
        };
        let control = Control {
            external: true,
            passive: true,
            initial_caption,
            frames: Some(vec![Frame {
                axes: vec![],
                kind: kind.into(),
                layout: "\"GameUI/Test\"".into(),
            }]),
            ..Default::default()
        };
        let mut body = pipeline
            .compile(vec![], vec![], vec![], |site, _| {
                let row = site.row;
                match row.phase {
                    Phase::Save => control.capture(pipeline.plan, row, &row.key_line),
                    Phase::Prepare => Ok(control.prepare(pipeline.plan, row)),
                    _ => Ok(Output::default()),
                }
            })
            .unwrap();
        let verify =
            |program: &Program| check_transfer(&schedule.fields[0], &control, &pipeline, program);
        assert!(body.lines.iter().any(|s| s.contains("umsLocal_k=")));
        verify(&body).unwrap();
        let saved = body.lines.clone();
        if control.initial_caption.is_some() {
            let item = body
                .lines
                .iter_mut()
                .find(|line| line.contains("libNtve_gf_SetDialogItemText(hud,StringExternal("))
                .unwrap();
            assert!(item.contains("\"Param/Value/Test\""));
            *item = item.replace("Param/Value/Test", "Param/Value/Wrong");
            assert!(verify(&body).is_err());
            body.lines.clone_from(&saved);
        }
        // Keep every original line present but move the capture outside its
        // assigned phase. Searching the whole program would still pass.
        body.lines.splice(0..0, vec![String::new(); saved.len()]);
        assert!(verify(&body).is_err());
        body.lines.clone_from(&saved);
        body.lines
            .retain(|line| !line.contains("UMSF49_SaveLayout("));
        assert!(verify(&body).is_err());
        body.lines = saved;
        let checks = std::mem::take(&mut body.checks);
        assert!(verify(&body).is_err());
        body.checks = checks;
        let probes = std::mem::take(&mut body.readback);
        assert!(verify(&body).is_err());
        body.readback = probes;
        body.lines
            .retain(|line| !line.contains("UMSX_DialogControlHookupStandard("));
        assert!(verify(&body).is_err());
    }
}
