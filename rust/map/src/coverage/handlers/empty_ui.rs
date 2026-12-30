//! Compile only UI declarations whose empty state is established by Recovery.
//! Keep the original kind for diagnostics. Bank keys follow the integer codec
//! chosen by the shared projection rather than the live-control registry.
use super::{inventory::Inventory, Failure};
use serde_json::{json, Value};
use ums_galaxy::{
    inventory::{
        policy::{Declarations, Field, Widget, Widgets},
        projection::{Notice, Projection},
        selection::{Route, Selected},
        slots::Candidates,
    },
    transfer::{
        registry::layout::declaration,
        router::{Route as Transfer, Router},
        Names, Phase, Plan, Routes,
    },
};

pub(super) fn compile(
    inventory: &Inventory,
    pins: &Routes,
    includes: &Names,
    external: Routes,
) -> Result<Value, Failure> {
    let domains = &inventory.domains;
    let ui = &inventory.dormant;
    let declarations = Declarations {
        expanded: true,
        pins: pins.clone(),
        exports: domains.exports.clone(),
        hints: inventory
            .handles
            .hints
            .iter()
            .map(|(k, v)| (k.clone(), v.to_string()))
            .collect(),
        ..Default::default()
    };
    let widgets = Widgets {
        external,
        include_names: includes.clone(),
        dormant: ui.dormant.clone(),
        sentinel: ui.readers.clone(),
        vacant: ui.vacant.clone(),
        ..Default::default()
    };
    let mut result =
        project(&domains.fields, &declarations, &widgets).map_err(Failure::InvalidPlan)?;
    result["external"] = json!(widgets.external);
    Ok(result)
}

/// Re-run the storage pass on a typed inventory without loading the Galaxy VM.
pub fn project(
    input: &[Field],
    declarations: &Declarations,
    widgets: &Widgets,
) -> Result<Value, String> {
    let fields = input
        .iter()
        .filter(|f| {
            widgets.sentinel.contains_key(&f.path)
                || widgets.dormant.contains_key(&f.path)
                || widgets.vacant.contains_key(&declaration(&f.path))
        })
        .map(|f| Field {
            path: f.path.clone(),
            kind: f.kind.clone(),
            axes: f.axes.clone(),
        })
        .collect::<Vec<_>>();
    emit(&fields, declarations, widgets)
}

fn emit(fields: &[Field], decl: &Declarations, widgets: &Widgets) -> Result<Value, String> {
    let mut selected = vec![];
    for decision in decl.classify(fields, widgets, vec![])? {
        let widget = decision
            .widget
            .filter(|w| matches!(w, Widget::Vacant | Widget::Dormant(_) | Widget::Sentinel(_)));
        selected.push(Selected {
            kind: widget.as_ref().and(decision.kind),
            note: None,
            managed: false,
            route: widget.map(Route::Widget),
        });
    }
    let out = Projection::build(fields, selected, &Default::default(), &Default::default())?;
    let rows = out
        .rows
        .iter()
        .map(|(index, kind)| Field {
            path: fields[*index].path.clone(),
            kind: kind.clone(),
            axes: fields[*index].axes.clone(),
        })
        .collect::<Vec<_>>();
    let layout = Candidates::collect(&rows, &Names::new(), true)?.resolve(
        Default::default(),
        &out.absent,
        true,
    )?;
    let plan = Plan {
        expanded: true,
        empty_controls: out.empty,
        sparse: layout.sparse,
        ..Default::default()
    };
    let mut router = Router::default();
    router.widgets.dormant = out.dormant.into_iter().collect();
    let mut steps = vec![];
    for field in rows {
        let mut phases = vec![];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan.row(&field.path, &field.kind, field.axes.clone(), phase)?;
            let (route, mut stmt) = router.route(&plan, &row)?;
            if route != Transfer::Native {
                return Err(format!("Missing empty UI transfer for {}", field.path));
            }
            let mut lines = router.opening(&plan, &row, &mut stmt)?;
            if row.compact() {
                lines.pop();
            }
            lines.extend(row.finish(&stmt.code)?);
            phases.push(json!([lines.join("\n"), stmt.checks.join("\n")]));
        }
        steps.push(json!([field.path, field.axes, phases]));
    }
    let report = out
        .notices
        .into_iter()
        .filter_map(|n| {
            if let Notice::Text(row) = n {
                Some(row)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    Ok(json!({"steps":steps,"report":report}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_proven_empty_handles_are_lowered_and_dimensions_survive() {
        let fields = [
            Field {
                path: "gv_cells[i0][i1]".into(),
                kind: "int".into(),
                axes: vec![("i0".into(), "17".into()), ("i1".into(), "31".into())],
            },
            Field {
                path: "gv_button".into(),
                kind: "int".into(),
                axes: vec![],
            },
        ];
        let hints = Routes::from([
            ("gv_cells[][]".into(), "Control".into()),
            ("gv_button".into(), "Control".into()),
        ]);
        let decl = Declarations {
            expanded: true,
            hints: hints.clone(),
            ..Default::default()
        };
        let mut widgets = Widgets {
            vacant: hints,
            ..Default::default()
        };
        widgets
            .external
            .insert("gv_button".into(), "Control".into());
        let record = emit(&fields, &decl, &widgets).unwrap();
        assert_eq!(record["steps"].as_array().unwrap().len(), 1);
        let save = record["steps"][0][2][0][0].as_str().unwrap();
        assert!(save.contains("i0<17") && save.contains("i1<31") && save.contains("p==526"));
        assert!(record["steps"][0][2][1][0]
            .as_str()
            .unwrap()
            .contains("gv_cells[i0][i1]=0"));
    }
}
