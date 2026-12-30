//! Expand literal cells from the actual bank domain. A constructor in the
//! include cannot claim a different element or a missing parent.
use super::{
    dialog_families::Inputs,
    registered_ui::{self, Transfers},
    Failure,
};
use serde_json::{json, Value};
use ums_galaxy::{
    inventory::{factories::expand, policy::Field},
    transfer::{
        dialogs,
        order::Order,
        phases::Setup,
        registered::{Creator, Widget},
        registry::{factories::Factories, layout::declaration},
        Names, Phase, Routes,
    },
};

pub(super) fn compile(input: &Inputs<'_>, fields: &[Field]) -> Result<Value, Failure> {
    let private = input.private;
    let scalar: Routes = private
        .factories
        .code
        .iter()
        .map(|(path, (parent, _))| (path.clone(), parent.clone()))
        .collect();
    let slots = &private.slots.evidence;
    if scalar.is_empty()
        && slots.direct.is_empty()
        && slots.borrowed.is_empty()
        && slots.branches.is_empty()
        && private.slots.isolated.is_empty()
    {
        return Ok(Value::Null);
    }
    let observed = fields.iter().map(|f| f.path.clone()).collect();
    let keys: Names = scalar.keys().cloned().collect();
    let mut occupied = keys.clone();
    occupied.extend(slots.cells.iter().cloned());
    let projection = expand(fields, &observed, &occupied).map_err(Failure::InvalidPlan)?;
    let retained = super::retained_ui::compile(input, fields, &projection, &keys)?;
    let mut rows = vec![];
    for (i, literal) in projection.cells {
        let source = &fields[i];
        let path = literal.unwrap_or_else(|| source.path.clone());
        if let Some(parent) = scalar.get(&path) {
            let kind = if parent.is_empty() {
                "Dialog"
            } else {
                "Control"
            };
            if kind != source.kind
                || (!parent.is_empty() && !scalar.get(parent).is_some_and(String::is_empty))
            {
                return Err(Failure::InvalidPlan(format!(
                    "Invalid scalar owner for {path}"
                )));
            }
            rows.push((path, kind.to_string()));
        }
    }
    let paths: Names = rows.iter().map(|r| r.0.clone()).collect();
    if paths != keys || paths.len() != rows.len() {
        return Err(Failure::InvalidPlan(format!(
            "Incomplete scalar projection: {} fields for {} recipes, missing {:?}",
            rows.len(),
            keys.len(),
            keys.difference(&paths).take(4).collect::<Vec<_>>()
        )));
    }
    let (reset, guards, mut notes) = dialogs::inherited(private.inherited.clone(), &scalar);
    let loops = super::loop_ui::Loops::bind(input, fields, &keys)?;
    let profiles = registered_ui::profiles(
        input,
        Factories {
            scalar: scalar.clone(),
            loops: loops.parents.clone(),
            ..Default::default()
        },
        &private.subscriptions.origins,
        &mut notes,
    )?;
    let mut setup = Setup::default();
    let mut order = Order {
        rows,
        scalar: paths.clone(),
        ..Default::default()
    };
    for (i, group) in private.siblings.iter().enumerate() {
        if group.iter().all(|p| paths.contains(p)) {
            notes.push(format!("SiblingOrder49\t{}", group.join("\t")));
            order.delayed.push(group.clone());
            setup.siblings.push((i, group.clone()));
        }
    }
    let repairs = setup
        .header(Phase::Prepare)
        .map_err(Failure::InvalidPlan)?
        .repairs;
    let (indices, _) = order.indices(true).map_err(Failure::InvalidPlan)?;
    let emitter = Transfers::new(paths, false);
    let mut steps = vec![];
    for i in indices {
        let (path, kind) = &order.rows[i];
        let parent = &scalar[path];
        let field = Field {
            path: path.clone(),
            kind: kind.clone(),
            axes: vec![],
        };
        let window = private
            .subscriptions
            .windows
            .get(&declaration(path))
            .filter(|_| parent.is_empty());
        if let Some(profile) = window {
            notes.push(format!("RegisteredWindow49\tDialog\t{path}\t{profile}"));
        }
        let mut borrowed = vec![];
        for (child, host, low, high, _) in &private.repairs {
            if host == path && private.borrowed.contains(child) {
                let convert = |n: i64| {
                    usize::try_from(n).map_err(|_| {
                        Failure::InvalidPlan(format!("Invalid loop bound for {child}"))
                    })
                };
                borrowed.push((child.replace("[]", "[i0]"), convert(*low)?, convert(*high)?));
            }
        }
        steps.push(emitter.emit(&field, &mut notes, None, |phase| {
            Widget {
                parent: parent.clone(),
                creator: Some(Creator::Scalar),
                positioned: !parent.is_empty(),
                native: profiles.get(path).map(|p| p.0.clone()),
                sample: profiles
                    .get(path)
                    .and_then(|p| (p.1 != 0).then_some(p.1 as usize)),
                variants: private.variants.get(path).cloned(),
                window: window.is_some(),
                relative: private.hosts.get(path).cloned(),
                layered: private.layered.contains(path),
                borrowed: if phase == Phase::Prepare {
                    borrowed.clone()
                } else {
                    vec![]
                },
                repair: if phase == Phase::Prepare {
                    repairs.get(path).cloned()
                } else {
                    None
                },
                reset: reset.contains_key(path),
                ..Default::default()
            }
        })?);
    }
    loops.emit(input, fields, &profiles, &mut steps, &mut notes)?;
    Ok(json!({"retained":retained,"steps":steps,"report":notes,"guards":guards}))
}
