//! Select live-only slots separately from replayable factories. Literal
//! siblings share one complement so restoring a gap cannot clear a live UI ID.
use super::{dialog_families::Inputs, registered_ui::Transfers, Failure};
use serde_json::{json, Value};
use ums_galaxy::{
    inventory::{factories::Expansion, policy::Field},
    transfer::{
        order::Order, registered::Widget, registry::layout::declaration, Fields, Names, Routes,
    },
};

pub(super) fn compile(
    input: &Inputs<'_>,
    fields: &[Field],
    projection: &Expansion,
    scalar: &Names,
) -> Result<Value, Failure> {
    let p = input.private;
    let raw = &p.slots;
    let evidence = &raw.evidence;
    let mut selected = Fields::new();
    let mut live = Names::new();
    let mut isolated = Routes::new();
    let mut declared = Names::new();
    for (i, literal) in &projection.cells {
        let f = &fields[*i];
        let path = literal.as_ref().unwrap_or(&f.path);
        let key = declaration(path);
        if input.worker_images.contains_key(path)
            || scalar.contains(path)
            || p.repairs.iter().any(|r| r.0 == key)
            || p.layers_plan.iter().any(|r| r.path == *path)
        {
            continue;
        }
        if let Some(parent) = raw.isolated.get(&key) {
            isolated.insert(path.clone(), parent.clone());
        } else if projection.fallback.contains_key(path)
            || evidence.cells.contains(path)
            || evidence.direct.contains(&key)
            || evidence.borrowed.contains(&key)
            || evidence.branches.contains_key(&key)
        {
            live.insert(path.clone());
        } else {
            continue;
        }
        if !declared.insert(path.clone()) {
            return Err(Failure::InvalidPlan(format!(
                "Repeated retained slot {path}"
            )));
        }
        selected.push((
            path.clone(),
            f.kind.clone(),
            if literal.is_some() {
                vec![]
            } else {
                f.axes.clone()
            },
        ));
    }
    if !evidence.cells.is_subset(&live) || !projection.fallback.keys().all(|key| live.contains(key))
    {
        return Err(Failure::InvalidPlan(
            "Incomplete occupied or vacant UI cell projection".into(),
        ));
    }
    // A surviving direct claim for this declaration means the complement
    // is still used by a different parent. Keep its dynamic slot and key.
    let gaps = projection
        .fallback
        .keys()
        .filter(|p| !evidence.direct.contains(&declaration(p)))
        .cloned()
        .collect();
    let mut plan = evidence
        .plan(&selected, &live, &isolated, &gaps, &Names::new())
        .map_err(Failure::InvalidPlan)?;
    let surfaces = raw
        .inventory
        .emit(&mut plan, &selected, &isolated, &Names::new())
        .map_err(Failure::InvalidPlan)?;
    let mut notes = raw.notes.clone();
    notes.extend(plan.notes);
    let mut order = Order {
        rows: selected
            .iter()
            .map(|(p, k, _)| (p.clone(), k.clone()))
            .collect(),
        ..Default::default()
    };
    for (path, rank) in &plan.order {
        if let Some((parent, _, _)) = &plan.slots[path].panel {
            order
                .panels
                .insert(path.clone(), (parent.clone(), *rank as i64));
        }
    }
    let (indices, _) = order.indices(true).map_err(Failure::InvalidPlan)?;
    let emitter = Transfers::retained(
        live,
        isolated.clone(),
        projection.fallback.clone(),
        plan.slots,
        evidence.borrowed.clone(),
    );
    let occupied: Names = projection
        .cells
        .iter()
        .filter_map(|(_, id)| id.clone())
        .collect();
    let mut steps = vec![];
    for i in indices {
        let (path, kind, axes) = &selected[i];
        let field = Field {
            path: path.clone(),
            kind: kind.clone(),
            axes: axes.clone(),
        };
        let key = declaration(path);
        let frame = if kind == "Control"
            && (evidence.direct.contains(&key) || evidence.borrowed.contains(&key))
            && !isolated.contains_key(path)
            && !projection.fallback.contains_key(path)
            && !p.subscriptions.bindings.contains_key(&key)
        {
            let origins = if evidence.borrowed.contains(&key) {
                &p.frame_workers
            } else {
                &p.subscriptions.origins
            };
            origins
                .get(&key)
                .and_then(|origin| p.frame_windows.resolve(path, axes, origin))
        } else {
            None
        };
        let frame = if frame.is_some() && evidence.borrowed.contains(&key) {
            let record = p.frame_windows.borrow_record(path, |cb, local| {
                p.locals.get(cb).is_some_and(|ids| ids.contains(local))
            });
            if let Some(record) = record {
                notes.push(record);
                frame
            } else {
                None
            }
        } else {
            frame
        };
        // Only direct, generation-checked references may share a declaration
        // with a frame. Factory cells keep their existing literal keys.
        let subset = if frame.is_none()
            && kind == "Control"
            && projection.fallback.contains_key(path)
            && evidence.direct.contains(&key)
            && !isolated.contains_key(path)
            && !evidence.borrowed.contains(&key)
            && !p.subscriptions.bindings.contains_key(&key)
        {
            p.subscriptions
                .origins
                .get(&key)
                .and_then(|origin| p.frame_windows.subset(path, axes, origin, &occupied))
        } else {
            None
        };
        let frame_subset = subset.is_some();
        let frame = frame.or(subset);
        steps.push(emitter.emit(&field, &mut notes, None, |_| Widget {
            frame_subset,
            frame: frame.clone(),
            ..Default::default()
        })?);
    }
    Ok(
        json!({"steps":steps,"report":notes,"checks":plan.preflight,"verification":plan.verify,"links":plan.links,"surfaces":surfaces.code,"signatures":surfaces.signatures,"isolated":isolated}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::inventory::factories::expand;

    #[test]
    fn mixed_control_array_preserves_the_direct_claim_complement() {
        let field = Field {
            kind: "Control".into(),
            path: "art[i0]".into(),
            axes: vec![("i0".into(), "5".into())],
        };
        let slots = std::collections::HashMap::from([(
            field.path.clone(),
            ums_galaxy::transfer::registered::Slot {
                kind: field.kind.clone(),
                ..Default::default()
            },
        )]);
        let emitter = Transfers::retained(
            Names::from([field.path.clone()]),
            Routes::new(),
            Routes::from([(field.path.clone(), "i0!=3".into())]),
            slots,
            Names::new(),
        );
        let mut notes = vec![];
        let steps = emitter
            .emit(&field, &mut notes, None, |_| Widget::default())
            .unwrap();
        for phase in [1, 2] {
            assert!(steps[phase].contains("if (i0!=3)"));
            assert!(steps[phase].contains("UMSL47_Owns(k,true,art[i0])"));
            assert!(!steps[phase].contains("art[i0]=0"));
        }
        assert!(notes
            .iter()
            .any(|s| s.starts_with("DirectClaim48\tControl\tart[i0]")));
        assert!(!notes.iter().any(|s| s.starts_with("VacantSlot48")));
        assert!(steps[7].contains("UMSL47_Owns("));
    }

    #[test]
    fn mixed_dialog_array_does_not_clear_observed_cells() {
        let field = Field {
            kind: "Dialog".into(),
            path: "panels[i0]".into(),
            axes: vec![("i0".into(), "6".into())],
        };
        let observed = Names::from([field.path.clone()]);
        let compiled = Names::from(["panels[1]".into(), "panels[3]".into(), "panels[4]".into()]);
        let expanded = expand(std::slice::from_ref(&field), &observed, &compiled).unwrap();
        assert_eq!(expanded.cells.len(), 4);
        let emitter = Transfers::retained(
            observed,
            Routes::new(),
            expanded.fallback,
            Default::default(),
            Names::new(),
        );
        let mut notes = vec![];
        let steps = emitter
            .emit(&field, &mut notes, None, |_| unreachable!())
            .unwrap();
        for phase in [1, 2, 4] {
            assert!(steps[phase].contains("i0!=1 && i0!=3 && i0!=4"));
        }
        assert!(steps[1].contains("Unexpected UI reference"));
        assert!(steps[2].contains("panels[i0]=0"));
        assert!(steps[4].contains("UMSL48_VacantRecord"));
        assert!(steps[7].is_empty());
    }
}
