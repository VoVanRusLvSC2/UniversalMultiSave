//! Adapt one projected family without rebuilding the Recovery tree for
//! each member. The registry owns the proof of a broadcast's writer.
use super::{
    live_owners::names,
    registry::WidgetRegistry,
    shared_routes::{evidence, SharedRoutes},
};
use pyo3::{
    prelude::*,
    types::{PyDict, PyList},
};
use ums_galaxy::transfer::{
    shared_projection::{Descriptor, Role},
    shared_retirement::Effects,
};

fn property(role: Role) -> &'static str {
    match role {
        Role::Window => "windows",
        Role::Owner => "owner_checks",
        Role::Edit => "edits",
        Role::SeatCaption => "seat_captions",
        Role::NativeLabel => "native_labels",
        Role::Label => "labels",
        Role::Check => "checkboxes",
        Role::RawButton => "raw_buttons",
        Role::Button => "buttons",
        Role::Broadcast => "broadcast_buttons",
    }
}
fn scalar(registry: &Bound<'_, PyAny>, name: &str, parent: &str) -> PyResult<Option<Effects>> {
    let surfaces = registry.getattr("surfaces")?;
    let effects = registry.getattr("effects")?;
    if !surfaces.contains(parent)? || !effects.contains(name)? {
        return Ok(None);
    }
    let host = surfaces.get_item(parent)?;
    if host.get_item(0)?.extract::<usize>()? != 1
        || host.get_item(2)?.is_truthy()?
        || host.get_item(3)?.is_truthy()?
        || !names(&host.get_item(1)?)?
            .iter()
            .all(|op| op == "DialogSetVisible")
    {
        return Ok(None);
    }
    let facts = effects.get_item(name)?;
    Ok(Some(Effects {
        makers: facts.get_item(0)?.extract()?,
        writes: names(&facts.get_item(1)?)?,
        read: facts.get_item(2)?.is_truthy()?,
        opaque: facts.get_item(3)?.is_truthy()?,
    }))
}
#[pyfunction]
fn shared_construct(
    routes: &SharedRoutes,
    recipes: &Bound<'_, PyDict>,
    registry: &Bound<'_, PyAny>,
    report: &Bound<'_, PyList>,
    entry: (String, String, String, String, usize),
    info: &Bound<'_, PyAny>,
    context: &Bound<'_, PyDict>,
) -> PyResult<()> {
    let (name, path, kind, parent_path, width) = (
        entry.0.as_str(),
        entry.1.as_str(),
        entry.2.as_str(),
        entry.3.as_str(),
        entry.4,
    );
    let parent = info.get_item("parent")?.extract::<String>()?;
    let flag = |key: &str| info.call_method1("get", (key,))?.is_truthy();
    let scope = context.as_any();
    let uses = scope.get_item("uses")?;
    let known = uses.contains(name)?;
    let parent_known = uses.contains(&parent)?;
    let hosts = recipes.getattr("hosts")?;
    let derived = hosts.contains(parent_path)?;
    let single = flag("single")?;
    let constructor = info.get_item("create")?.extract::<String>()?;
    let tracked = !scope.get_item("unknown")?.is_truthy()?;
    let scalar = if tracked && single && parent == parent_path && !parent.is_empty() {
        scalar(registry, name, &parent)?
    } else {
        None
    };
    let excluded = scope.get_item("excluded")?;
    let broadcast = if tracked
        && known
        && !parent_known
        && constructor == "libNtve_gf_CreateDialogItemButton"
        && !scope.get_item("opaque")?.is_truthy()?
        && (parent == parent_path || derived)
    {
        let native = registry.getattr("_native")?;
        let native = native.extract::<PyRef<'_, WidgetRegistry>>()?;
        native.0.broadcast_owner(
            name,
            &parent,
            "c_triggerControlTypeButton",
            &names(&scope.get_item("startup")?)?,
            &names(&excluded)?,
            derived,
        )
    } else {
        false
    };
    let effects = if known {
        uses.get_item(name)?.extract()?
    } else {
        vec![]
    };
    let writes = if parent_known {
        uses.get_item(&parent)?.extract()?
    } else if broadcast && !derived {
        registry
            .getattr("surfaces")?
            .get_item(&parent)?
            .get_item(1)?
            .extract()?
    } else {
        vec![]
    };
    let before = if flag("before")? {
        info.get_item("before")?.extract::<Vec<Vec<String>>>()?
    } else {
        vec![]
    };
    let count = before.len();
    let descriptor = Descriptor {
        name: name.into(),
        path: path.into(),
        kind: kind.into(),
        parent,
        parent_path: parent_path.into(),
        width,
        constructor,
        derived,
        single,
        known,
        parent_known,
        broadcast,
        scalar,
        before,
        data: evidence(info, effects, writes)?,
        caption: flag("caption")?,
        style: flag("captionStyle")?,
        excluded: excluded.contains(name)?,
        parent_window: recipes.getattr("windows")?.contains(parent_path)?,
        host: hosts.call_method1("get", (path,))?.extract()?,
    };
    let (result, claims) = descriptor.plan(&routes.0);
    for role in claims.roles {
        recipes
            .getattr(property(role))?
            .call_method1("add", (path,))?;
    }
    if let Some(art) = claims.artwork {
        recipes.getattr("artwork")?.set_item(path, art)?;
    }
    recipes.set_item(path, (result.body, result.guard, count))?;
    for note in claims.notes {
        report.append(note)?;
    }
    Ok(())
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(shared_construct, module)?)?;
    Ok(())
}
