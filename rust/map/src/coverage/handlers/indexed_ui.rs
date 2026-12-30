//! Bind indexed constructors to real bank axes before generating any code.
//! A missing sibling invalidates the whole family, including event proofs.
use super::{
    dialog_families::{invalid, Inputs},
    Failure,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::{
        policy::Field,
        widget_sites::projection::{self, Projection, Recipe},
    },
    transfer::{
        order::Order,
        registered::{Creator, Target, Widget},
        registry::{factories::Factories, layout::declaration, subscriptions::Owners},
        router::{Route, Router},
        Names, Phase, Plan, Routes,
    },
};

pub(super) fn compile(input: &Inputs<'_>, fields: &[Field]) -> Result<Value, Failure> {
    let slots = input.indexed;
    if slots.recipes.is_empty() {
        return Ok(Value::Null);
    }
    let recipes: Vec<_> = slots
        .recipes
        .iter()
        .map(|(key, parent, args, _, offset, creator)| Recipe {
            key: key.clone(),
            parent: parent.clone(),
            args: args.clone(),
            offset: *offset,
            creator: creator.clone(),
        })
        .collect();
    let mut axes = HashMap::new();
    let mut by_path = HashMap::new();
    let mut selected = vec![];
    for field in fields {
        let next = axes.len();
        let layout = *axes.entry(&field.axes).or_insert(next);
        by_path.insert(&field.path, field);
        selected.push(projection::Field {
            path: field.path.clone(),
            kind: field.kind.clone(),
            layout,
        });
    }
    let projection = Projection::build(
        &selected,
        &recipes,
        &slots.anonymous.iter().cloned().collect(),
    );
    let rows = &projection.bindings;
    let mut notes = projection.diagnostics;
    let evidence = &input.private.subscriptions;
    let mut origins = evidence.origins.clone();
    origins.extend(slots.effects.iter().cloned());
    let triggers: Vec<(String, String)> =
        serde_json::from_value(input.triggers["fixed"].clone()).map_err(invalid)?;
    let factories = Factories {
        rebuild: rows
            .iter()
            .map(|b| (b.path.clone(), b.parent.clone()))
            .collect(),
        owners: Owners::from_triggers(&triggers.into_iter().collect::<Routes>()),
        emit: true,
        sampling: true,
        ..Default::default()
    };
    let mut profiles = HashMap::new();
    for p in factories.resolve(
        rows.iter().map(|b| b.path.clone()).collect(),
        &origins,
        &evidence.bindings,
    ) {
        notes.extend(p.report);
        notes.push(format!(
            "RegisteredControl49\tControl\t{}\t{}\t{}\t{}",
            p.path, p.parent, p.native, p.operations
        ));
        profiles.insert(p.path, (p.native, p.mask));
    }
    let images: HashMap<_, _> = slots.images.iter().cloned().collect();
    let order = Order {
        rows: rows
            .iter()
            .map(|b| (b.path.clone(), by_path[&b.path].kind.clone()))
            .collect(),
        families: rows
            .iter()
            .map(|b| {
                (
                    b.path.clone(),
                    (b.parent.clone(), recipes[b.recipe].offset as i64),
                )
            })
            .collect(),
        ..Default::default()
    };
    let (indices, bounds) = order.indices(true).map_err(Failure::InvalidPlan)?;
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut router = Router::default();
    let paths: Names = factories.rebuild.keys().cloned().collect();
    router.widgets.rebuild = paths.clone();
    router.widgets.observed = paths;
    router.widgets.index = true;
    let mut steps = vec![];
    let fades = ums_galaxy::transfer::registered::fades::Fades {
        factories: router.widgets.rebuild.clone(),
        ..Default::default()
    };
    for i in indices {
        let b = &rows[i];
        let path = &b.path;
        let f = by_path[path];
        let recipe = &recipes[b.recipe];
        let args = recipe
            .args
            .iter()
            .filter(|a| a.starts_with('@'))
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        let label = |s: &String| {
            if s.is_empty() {
                "-".to_owned()
            } else {
                s.clone()
            }
        };
        notes.push(format!(
            "IndexedWidget48\t{path}\t{}\t{}\t{}",
            label(&b.parent),
            recipe.creator,
            label(&args)
        ));
        let window = evidence
            .windows
            .get(&declaration(path))
            .filter(|_| b.parent.is_empty());
        if let Some(effects) = window {
            notes.push(format!("RegisteredWindow49\tDialog\t{path}\t{effects}"));
        }
        if let Some(mode) = images.get(path) {
            notes.push(format!("IndexedImageCheck49\tControl\t{path}\t{mode}"));
        }
        let mut checks = vec![];
        let mut readback = vec![];
        let mut links = vec![];
        let mut step = vec![path.clone()];
        for phase in [Phase::Save, Phase::Prepare, Phase::Refresh] {
            let row = plan
                .row(path, &f.kind, f.axes.clone(), phase)
                .map_err(Failure::InvalidPlan)?;
            let (route, mut stmt) = router.route(&plan, &row).map_err(Failure::InvalidPlan)?;
            if matches!(route, Route::Skip) && phase == Phase::Refresh {
                step.push(String::new());
                continue;
            }
            let mut lines = router
                .opening(&plan, &row, &mut stmt)
                .map_err(Failure::InvalidPlan)?;
            checks.extend(stmt.checks);
            notes.extend(stmt.report);
            let code = match route {
                Route::Registered => {
                    let target = Target::Observed(Box::new(Widget {
                        parent: b.parent.clone(),
                        creator: Some(Creator::Indexed {
                            function: recipe.creator.clone(),
                            args: recipe.args.clone(),
                        }),
                        native: profiles.get(path).map(|p| p.0.clone()),
                        sample: profiles
                            .get(path)
                            .and_then(|p| (p.1 != 0).then_some(p.1 as usize)),
                        positioned: !b.parent.is_empty(),
                        private_image: images.contains_key(path),
                        window: window.is_some(),
                        indexed_repair: if phase == Phase::Prepare {
                            bounds.get(path).copied()
                        } else {
                            None
                        },
                        ..Default::default()
                    }));
                    let out = target
                        .emit(&row, &row.key_line, None)
                        .map_err(Failure::InvalidPlan)?;
                    checks.extend(out.checks);
                    readback.extend(out.readback);
                    links.extend(out.links);
                    notes.extend(out.report);
                    out.code
                }
                Route::Native if phase == Phase::Refresh => stmt.code,
                _ => {
                    return Err(Failure::InvalidPlan(format!(
                        "Unexpected indexed UI route for {path}"
                    )))
                }
            };
            lines.extend(row.finish(&code).map_err(Failure::InvalidPlan)?);
            step.push(lines.join("\n"));
        }
        step.extend([checks.join("\n"), readback.join("\n"), links.join("\n")]);
        if !b.parent.is_empty() {
            notes.push(format!("OwnedPosition\tControl\t{path}"));
            let (code, note) = fades.fragment(path, &f.axes).ok_or_else(|| {
                Failure::InvalidPlan(format!("Missing fade ownership for {path}"))
            })?;
            notes.push(note);
            step.push(code);
        } else {
            step.push(String::new())
        }
        steps.push(step);
    }
    Ok(json!({"steps":steps,"report":notes,"artwork":projection.artwork}))
}
