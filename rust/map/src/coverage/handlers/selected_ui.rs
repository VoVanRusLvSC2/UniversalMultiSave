//! Selections borrow an entry in an owning array. Store the complete peer
//! chain because multiple cells can reference the same engine object.
use super::{
    dialog_families::{text, Inputs},
    Analysis, Failure,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::policy::Field,
    layout,
    transfer::{
        registry::layout::declaration,
        selections::{proof, Selection},
        Axes, Names, Phase, Plan, Routes,
    },
};

#[derive(Default)]
pub(super) struct Aliases {
    pub routes: Routes,
    pub(super) bindings: BTreeMap<String, (Axes, String, Axes)>,
}

impl Aliases {
    pub fn resolve(fields: &[Field], aliases: &[(String, usize)]) -> Result<Self, Failure> {
        let mut out = Self::default();
        let paths: BTreeMap<_, _> = fields.iter().map(|f| (&f.path, &f.axes)).collect();
        for (dest, index) in aliases {
            let axes = paths
                .get(dest)
                .ok_or_else(|| Failure::InvalidPlan(format!("Missing selection {dest}")))?;
            let target = &fields[*index];
            if out
                .routes
                .insert(declaration(dest), target.path.clone())
                .is_some()
            {
                return Err(Failure::InvalidPlan(format!("Ambiguous selection {dest}")));
            }
            out.bindings.insert(
                dest.clone(),
                ((*axes).clone(), target.path.clone(), target.axes.clone()),
            );
        }
        Ok(out)
    }
}

pub(super) fn compile(
    ast: &mut Analysis<'_>,
    input: &Inputs<'_>,
    fields: &[Field],
    reserved: &Names,
    live: &Value,
) -> Result<Value, Failure> {
    let rows: proof::Fields = fields
        .iter()
        .map(|f| (f.path.clone(), f.kind.clone(), f.axes.clone()))
        .collect();
    let mut links = BTreeMap::new();
    let mut children = vec![];
    for item in live["links"]
        .as_array()
        .ok_or_else(|| Failure::Query("Missing live links".into()))?
    {
        let path = text(&item[0])?;
        let parent = text(&item[1])?;
        let kind = item[3].as_str().map(str::to_owned);
        if kind.is_some() {
            children.push((path.clone(), parent.clone()));
        }
        links.insert(path, (parent, kind));
    }
    let edges = layout::owners(
        &rows,
        &children,
        &reserved.iter().cloned().collect::<Vec<_>>(),
    );
    let mut windows = BTreeMap::new();
    let mut report = vec![];
    let mut projections = vec![];
    for edge in edges {
        let expr = &links[&edge.child].0;
        report.push(format!(
            "WindowEdge49\tControl\t{}\t{}\t{expr}",
            edge.child, edge.parent
        ));
        *windows.entry(edge.parent.clone()).or_insert(0usize) += 1;
        projections.push(json!([edge.child, edge.parent, edge.axes, edge.capacity]));
    }
    for (parent, n) in &windows {
        report.push(format!("WindowRoot49\tDialog\t{parent}\t{n}"));
    }
    let mut plans = proof::Plans::new();
    let mut dimensions = BTreeMap::new();
    for (path, (axes, target, dims)) in &input.selections.bindings {
        let owner = links.get(target);
        plans.push((
            path.clone(),
            Selection {
                target: target.clone(),
                axes: dims.clone(),
                parent: owner.map(|x| x.0.clone()),
                native: owner.and_then(|x| x.1.clone()),
                dialog: false,
            },
        ));
        dimensions.insert(path.clone(), axes.clone());
    }
    // Only unclaimed windows may borrow a slot. Keep constructor-owned
    // windows on their own lifecycle even if assigned through an alias.
    let windows = windows.into_keys().collect();
    let mut pages = vec![];
    if let Some(scan) = proof::Pages::new(&rows, &windows, reserved) {
        let (links, uses) = serde_json::from_value(ast.origins(
            input.source.to_owned(),
            scan.dimensions(&rows),
            input.imports.iter().cloned().collect(),
            true,
            true,
        )?)
        .map_err(|e| Failure::Query(e.to_string()))?;
        pages = scan.bindings(&rows, &windows, links, uses);
    }
    for (dest, owner, usage) in pages {
        if reserved.contains(&rows[dest].0) {
            continue;
        }
        let (path, _, axes) = &rows[dest];
        let (target, _, dims) = &rows[owner];
        report.extend(usage);
        plans.push((
            path.clone(),
            Selection {
                target: target.clone(),
                axes: dims.clone(),
                parent: None,
                native: None,
                dialog: true,
            },
        ));
        dimensions.insert(path.clone(), axes.clone());
    }
    let (mut helpers, bindings) = proof::emit(&plans).map_err(Failure::InvalidPlan)?;
    report.extend(bindings);
    let mut evidence = proof::Evidence::default();
    let mut steps = vec![];
    for (path, selection) in plans {
        let axes = &dimensions[&path];
        let kind = if selection.dialog {
            "Dialog"
        } else {
            "Control"
        };
        let (save, prepare, check) =
            transfer(&path, kind, axes, &selection).map_err(Failure::InvalidPlan)?;
        if selection.dialog || selection.parent.is_some() && selection.native.is_some() {
            evidence
                .readback(&path, &selection, axes)
                .map_err(Failure::InvalidPlan)?;
        }
        steps.push(json!([path, save, prepare, check]));
    }
    report.extend(evidence.notes);
    helpers.extend(evidence.helpers);
    Ok(
        json!({"edges":projections,"report":report,"steps":steps,"helpers":helpers,"checks":evidence.checks}),
    )
}

fn transfer(
    path: &str,
    kind: &str,
    axes: &Axes,
    selection: &Selection,
) -> Result<(String, String, String), String> {
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let emit = |phase| {
        let row = plan.row(path, kind, axes.clone(), phase)?;
        let (code, checks) =
            selection.transfer(phase, &row.field, axes, &row.key_line, &plan.conflicts)?;
        let mut lines = row.begin();
        lines.extend(row.finish(&code)?);
        Ok::<_, String>((lines.join("\n"), checks.join("\n")))
    };
    let (save, check) = emit(Phase::Save)?;
    let (prepare, _) = emit(Phase::Prepare)?;
    Ok((save, prepare, check))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_cell_decodes_the_owner_axes_independently_of_the_player() {
        let selection = Selection {
            target: "buttons[i0][i1]".into(),
            axes: vec![("i0".into(), "3".into()), ("i1".into(), "5".into())],
            parent: Some("panels[i1]".into()),
            native: Some("c_triggerControlTypeButton".into()),
            dialog: false,
        };
        let (save, prepare, check) = transfer(
            "chosen[i0]",
            "Control",
            &vec![("i0".into(), "4".into())],
            &selection,
        )
        .unwrap();
        assert!(save.contains("while (i0<4)") && save.contains("buttons[slot0][slot1]"));
        assert!(prepare.contains("chosen[i0]=buttons[slot0][slot1]"));
        assert!(prepare.contains("panels[slot1]"));
        assert!(check.contains("CheckSelection") && check.contains(",15)"));
    }
}
