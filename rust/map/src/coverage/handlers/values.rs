//! Classify before lowering. An integer with a UI owner, board identity or
//! control selection must never use the plain integer bank codec.
use super::{inventory::Inventory, Analysis, Failure};
use serde_json::{json, Value};
use ums_galaxy::{
    codecs,
    inventory::{
        policy::{Declarations, Field, Widgets},
        slots::Candidates,
    },
    transfer::{
        registry::layout::declaration,
        router::{Route as Transfer, Router},
        Names, Phase, Plan,
    },
};

pub(super) fn steps(rows: Vec<Field>, plan: &Plan, router: &Router) -> Result<Vec<Value>, String> {
    let mut steps = vec![];
    for field in rows {
        let mut phases = vec![];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan.row(&field.path, &field.kind, field.axes.clone(), phase)?;
            let (route, mut stmt) = router.route(plan, &row)?;
            if route != Transfer::Native {
                return Err(format!("Missing native transfer for {}", field.path));
            }
            let mut lines = router.opening(plan, &row, &mut stmt)?;
            if row.compact() {
                lines.pop();
            }
            lines.extend(row.finish(&stmt.code)?);
            phases.push(json!([lines.join("\n"), stmt.checks.join("\n")]));
        }
        steps.push(json!([field.path, field.axes, phases]));
    }

    Ok(steps)
}

/// Classify once, before the value and object emitters select bank codecs.
/// Controls remain in the value candidate set until integer aliases are resolved.
#[derive(Default)]
pub struct Groups {
    pub(super) values: Vec<Field>,
    pub clocks: Vec<Field>,
    pub(super) dialogs: Vec<Field>,
    pub(super) areas: Vec<Field>,
    pub(super) media: Vec<Field>,
}

pub fn classify(fields: &[Field], decl: &Declarations) -> Result<Groups, String> {
    let mut groups = Groups::default();
    let decisions = decl.classify(fields, &Widgets::default(), vec![])?;
    for (f, decision) in fields.iter().zip(decisions) {
        let Some(kind) = decision.kind else { continue };
        let group = match kind.as_str() {
            "region" => &mut groups.areas,
            "timer" | "TimerWindow" => &mut groups.clocks,
            "sound" | "actor" | "Cutscene" | "Objective" => &mut groups.media,
            "Dialog" => &mut groups.dialogs,
            "Control" => &mut groups.values,
            _ if codecs::policy(&kind) == "ValueCodec" => &mut groups.values,
            _ => continue,
        };
        group.push(Field {
            path: f.path.clone(),
            kind,
            axes: f.axes.clone(),
        });
    }
    Ok(groups)
}

pub(super) fn compile(
    inventory: &Inventory,
    ages: &crate::library::widgets::ByName,
    fields: Vec<Field>,
    includes: &Names,
    source: &str,
    ast: &mut Analysis,
) -> Result<(Value, ums_galaxy::transfer::Routes), Failure> {
    let candidates = Candidates::collect(&fields, &inventory.handles.boards, true)
        .map_err(Failure::InvalidPlan)?;
    let dims = candidates
        .dimensions
        .iter()
        .map(|(name, n)| (name.to_string(), *n))
        .collect();
    let mut links = ast.origins(
        source.to_string(),
        dims,
        includes.iter().cloned().collect(),
        false,
        false,
    )?;
    let origins =
        serde_json::from_value(links[0].take()).map_err(|e| Failure::Query(e.to_string()))?;
    let layout = candidates
        .resolve(origins, &Names::new(), true)
        .map_err(Failure::InvalidPlan)?;
    let selections = layout
        .aliases
        .iter()
        .map(|(dest, i)| (declaration(dest), fields[*i].path.clone()))
        .collect();
    project(
        fields,
        &inventory.handles.boards,
        &layout.inferred,
        layout.sparse,
        ages,
    )
    .map(|v| (v, selections))
    .map_err(Failure::InvalidPlan)
}

fn project(
    fields: Vec<Field>,
    boards: &Names,
    aliases: &Names,
    sparse: Names,
    ages: &crate::library::widgets::ByName,
) -> Result<Value, String> {
    let rows = fields
        .into_iter()
        .filter(|f| {
            codecs::policy(&f.kind) == "ValueCodec"
                && !(f.kind == "int"
                    && (boards.contains(&declaration(&f.path)) || aliases.contains(&f.path)))
        })
        .collect::<Vec<_>>();
    let types = rows
        .iter()
        .map(|f| (&f.path, &f.kind))
        .collect::<std::collections::BTreeMap<_, _>>();
    if types.len() != rows.len() {
        return Err("Duplicate typed value path".into());
    }
    for path in ages.keys() {
        if !types.get(path).is_some_and(|kind| kind.as_str() == "fixed") {
            return Err(format!("Missing fixed timestamp field {path}"));
        }
    }
    let types = json!(types);
    let plan = Plan {
        expanded: true,
        sparse,
        clock_ages: ages
            .iter()
            .map(|(path, timer)| (path.clone(), timer.clone()))
            .collect(),
        ..Default::default()
    };
    let steps = steps(rows, &plan, &Router::default())?;
    Ok(json!({"types":types,"steps":steps}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamps_require_their_provider_clock_and_one_dimension() {
        let run = |kind: &str, axes| {
            project(
                vec![Field {
                    path: "last[i0]".into(),
                    kind: kind.into(),
                    axes,
                }],
                &Names::new(),
                &Names::new(),
                Names::new(),
                &crate::library::widgets::ByName::from([(
                    "last[i0]".into(),
                    "providerClock".into(),
                )]),
            )
        };
        let axes = vec![("i0".into(), "11".into())];
        assert!(run("int", axes.clone()).is_err());
        assert!(run("fixed", vec![]).is_err());
        let plan = run("fixed", axes).unwrap();
        let phases = &plan["steps"][0][2];
        for phase in [0, 1] {
            assert!(phases[phase][0].as_str().unwrap().contains("providerClock"));
        }
        assert!(!phases[0][1].as_str().unwrap().is_empty());
    }
    #[test]
    fn plain_integer_storage_excludes_boards_and_control_selections() {
        let fields = ["score", "board", "selected"]
            .into_iter()
            .map(|p| Field {
                path: p.into(),
                kind: "int".into(),
                axes: vec![],
            })
            .collect();
        let data = project(
            fields,
            &Names::from(["board".into()]),
            &Names::from(["selected".into()]),
            Names::new(),
            &Default::default(),
        )
        .unwrap();
        assert_eq!(data["types"], json!({"score":"int"}));
        let phases = &data["steps"][0][2];
        assert!(phases[0][0].as_str().unwrap().contains("UMS_SaveInt"));
        assert!(phases[1][0].as_str().unwrap().contains("UMS_LoadInt"));
    }
}
