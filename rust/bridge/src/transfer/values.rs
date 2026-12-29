//! Adapt Recovery diagnostics and window recipes to the native field inventory.
use super::{names, policy::RouteRow};
use pyo3::prelude::*;
use ums_galaxy::inventory::{
    regions::{self, Regions},
    values::{self, Values, Windows},
};

fn strings(input: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    input
        .try_iter()?
        .map(|entry| entry?.str()?.extract())
        .collect()
}
pub(super) fn values(life: &Bound<'_, PyAny>, scripts: &Bound<'_, PyAny>) -> PyResult<Values> {
    let windows = life.getattr("timer_ui")?;
    let mut facts = Values {
        actors: names(life, "visual_paths")?,
        conditional: names(scripts, "conditional_actors")?,
        single_use: names(life, "single_use")?,
        cinema: life.getattr("cinema")?.is_truthy()?,
        boards: names(life, "boards")?,
        retiring: names(life, "retiring_boards")?,
        checked: names(life, "checked_boards")?,
        startup: names(life, "startup_timers")?,
        retired: names(&windows, "retired")?,
        windows: Windows {
            direct: names(&windows, "direct")?,
            checked: windows.getattr("checked")?.extract()?,
            owned: names(&windows, "owned")?,
            clocks: windows.getattr("clocks")?.extract()?,
            layouts: windows.getattr("layouts")?.extract()?,
            ..Default::default()
        },
        ..Default::default()
    };
    let recipes = windows.getattr("recipes")?;
    for key in recipes.try_iter()? {
        let key = key?;
        if recipes.get_item(&key)?.is_none() {
            facts.windows.conflicts.insert(key.extract()?);
        }
    }
    let records = windows.getattr("records")?;
    if records.is_truthy()? {
        // Preserve the on-disk window record text, including ASCII escapes.
        let dumps = life.py().import("json")?.getattr("dumps")?;
        for key in records.try_iter()? {
            let key = key?;
            facts.windows.records.insert(
                key.extract()?,
                dumps.call1((records.get_item(&key)?,))?.extract()?,
            );
        }
    }
    let members = life.getattr("member_goals")?;
    for key in members.try_iter()? {
        let key = key?;
        let row = members.get_item(&key)?;
        facts.members.insert(
            key.extract()?,
            values::ObjectiveMember {
                slots: strings(&row.get_item(0)?)?,
                factories: row.get_item(1)?.extract()?,
                chain: row.get_item(2)?.extract()?,
            },
        );
    }
    let ages = scripts.getattr("clock_ages")?;
    for key in ages.try_iter()? {
        let key = key?;
        facts
            .clock_ages
            .insert(key.extract()?, ages.get_item(&key)?.str()?.extract()?);
    }
    Ok(facts)
}

pub(super) fn regions(input: &Bound<'_, PyAny>, scripts: &Bound<'_, PyAny>) -> PyResult<Regions> {
    let mut facts = Regions {
        identities: names(scripts, "identities")?,
        unions: names(scripts, "union_events")?,
        shapes: scripts.getattr("private_shapes")?.extract()?,
        startup: names(input, "startup_fields")?,
        batches: names(input, "batch_fields")?,
        candidates: names(scripts, "rectangle_candidates")?,
        mutable: names(scripts, "mutable_geometry")?,
        placed: names(scripts, "placed_origins")?,
        has_ids: scripts.getattr("region_ids")?.is_truthy()?,
        ..Default::default()
    };
    let sources = input.getattr("sources")?;
    for key in sources.try_iter()? {
        let key = key?;
        let pair = sources.get_item(&key)?;
        facts.sources.insert(
            key.extract()?,
            (pair.get_item(0)?.extract()?, strings(&pair.get_item(1)?)?),
        );
    }
    let rectangles = scripts.getattr("mixed_regions")?;
    for key in rectangles.try_iter()? {
        let key = key?;
        let pair = rectangles.get_item(&key)?;
        if pair.is_truthy()? {
            facts.mixed.insert(
                key.extract()?,
                (strings(&pair.get_item(0)?)?, pair.get_item(1)?.extract()?),
            );
        }
    }
    Ok(facts)
}

pub(super) fn value_row(plan: values::Plan) -> RouteRow {
    use values::Role;
    let role = match plan.role {
        Role::Ordinary => "ordinary",
        Role::Absent => "absent",
        Role::Dispatch => "dispatch",
        Role::Live => "live_value",
        Role::Builder => "builder_value",
    };
    (role, None, plan.notes)
}

pub(super) fn region_row(plan: regions::Plan) -> RouteRow {
    use regions::Role;
    let (role, extra) = match plan.role {
        Role::Identity => ("identity", None),
        Role::Bound => ("region", None),
        Role::Private(form) => ("private_shape", Some(form)),
        Role::Mixed(form) => ("mixed_shape", Some(form)),
        Role::Placed => ("placed", None),
        Role::Argument => ("argument", None),
        Role::Dynamic => ("dynamic", None),
    };
    if plan.probe {
        ("probe_rectangle", Some(role.into()), plan.notes)
    } else {
        (role, extra, plan.notes)
    }
}
#[pyfunction]
fn rectangle_route(path: &str, ids: &Bound<'_, PyAny>, effects: Vec<String>) -> PyResult<RouteRow> {
    Ok(region_row(regions::rectangle(
        path,
        &strings(ids)?,
        &effects,
    )))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(rectangle_route, module)?)?;
    Ok(())
}
