//! Bind indexed constructors to real bank axes before generating any code.
//! A missing sibling invalidates the whole family, including event proofs.
use super::{dialog_families::Inputs, Failure};
use serde_json::{json, Value};
use std::collections::HashMap;
use ums_galaxy::{
    inventory::{
        policy::Field,
        widget_sites::projection::{self, Projection, Recipe},
    },
    transfer::{
        order::Order,
        registered::{Creator, Widget},
        registry::{factories::Factories, layout::declaration},
        Phase,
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
    let factories = Factories {
        rebuild: rows
            .iter()
            .map(|b| (b.path.clone(), b.parent.clone()))
            .collect(),
        ..Default::default()
    };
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
    let emitter =
        super::registered_ui::Transfers::new(factories.rebuild.keys().cloned().collect(), true);
    let profiles = super::registered_ui::profiles(input, factories, &origins, &mut notes)?;
    let mut steps = vec![];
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
        let step = emitter.emit(f, &mut notes, None, |phase| Widget {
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
        })?;
        steps.push(step);
    }
    Ok(json!({"steps":steps,"report":notes,"artwork":projection.artwork}))
}
