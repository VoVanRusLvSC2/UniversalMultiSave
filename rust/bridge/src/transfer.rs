//! Copy routing data once per map. Native UI emitters and scalar transfers
//! share a checked array envelope and the same plan for resolving owners.
mod area_audit;
mod art_order;
mod bindings;
mod builder_surfaces;
mod cells;
mod clicks;
mod contracts;
mod coverage;
mod cursor;
mod cursors;
mod dialog_projection;
mod dialogs;
pub(crate) mod domains;
mod events;
mod factories;
mod graph_controls;
mod journals;
mod layers;
mod linked;
mod lists;
mod live_owners;
mod origins;
mod owner_checks;
mod packed_ui;
mod panels;
mod pipeline;
mod policy;
mod profiles;
mod projection;
mod publication;
mod publications;
pub(crate) mod readers;
pub(crate) mod region_keys;
mod registered;
mod registry;
mod scalar_widgets;
mod selections;
mod selectors;
mod shared;
mod shared_hosts;
mod shared_projection;
mod shared_retirement;
mod shared_routes;
mod staged;
mod startup;
mod startup_controls;
mod startup_windows;
mod stock;
mod subscriptions;
mod surface;
mod values;
mod widget_sites;
mod widgets;
mod windows;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    references,
    router::{Router, Widgets},
    Names, Plan, DEFAULTS,
};

fn names(obj: &Bound<'_, PyAny>, key: &str) -> PyResult<Names> {
    obj.getattr(key)?
        .try_iter()?
        .map(|k| k?.extract::<String>())
        .collect()
}
struct TransferPlan(Plan, Router);
type Lines = Vec<String>;

impl TransferPlan {
    fn new(
        layout: &Bound<'_, PyAny>,
        ui: &Bound<'_, PyAny>,
        world: &Bound<'_, PyAny>,
        events: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let scripts = layout.getattr("scripts")?;
        let plan = Plan {
            expanded: layout.getattr("expanded")?.extract()?,
            conflicts: names(layout, "conflicts")?,
            sparse: names(layout, "sparse")?,
            absent: names(layout, "absent")?,
            static_refs: targets(&scripts)?,
            derived: layout.getattr("derived")?.extract()?,
            literal_handles: scripts.getattr("literal_handles")?.extract()?,
            area_aliases: names(&scripts, "area_aliases")?,
            empty_controls: names(ui, "empty_controls")?,
            provider_clocks: Default::default(),
            clock_ages: scripts.getattr("clock_ages")?.extract()?,
            checked_boards: names(world, "checked_boards")?,
            boards: names(world, "boards")?,
            visual_paths: names(world, "visual_paths")?,
            retire_timers: names(world, "retire_timers")?,
            startup_timers: names(world, "startup_timers")?,
            // Conflicting recipes are explicit None entries in the inventory.
            // Keep their rows and bank checks, but never replay either creator.
            windows: world
                .getattr("windows")?
                .extract::<ums_galaxy::transfer::window_recipes::Templates>()?
                .into_iter()
                .filter_map(|(family, body)| body.map(|source| (family, source)))
                .collect(),
            owned_windows: names(world, "owned_windows")?,
            window_records: names(world, "window_records")?,
            window_clocks: world.getattr("window_clocks")?.extract()?,
            checked_windows: world.getattr("checked_windows")?.extract()?,
            goals: names(world, "goals")?,
            ordered_goals: Default::default(),
            member_goals: names(world, "member_goals")?,
            destroyed_all: names(world, "destroyed_all")?,
            geometries: world.getattr("geometries")?.extract()?,
            bindings: names(world, "bindings")?,
            bank_ordinals: Default::default(),
            // These ownership proofs are produced only by the native linker.
            dialog_mirrors: Default::default(),
            owned_sounds: Default::default(),
            owned_films: Default::default(),
            cleanup_actors: Default::default(),
            placed_fields: names(world, "placed_fields")?,
            startup_fields: names(world, "startup_fields")?,
            region_args: world.getattr("region_args")?.extract()?,
        };
        let graph = ui.getattr("graph")?;
        let mut dialogs = names(ui, "seat_pairs")?;
        dialogs.extend(names(ui, "paired")?);
        for source in [
            "windows",
            "fixed_windows",
            "private_windows",
            "builder_surfaces",
        ] {
            dialogs.extend(names(&graph, source)?);
        }
        let widgets = Widgets {
            // Only the native linker can attest a closed provider and emit
            // the publication wrapper before compiling the transfer plan.
            provider_windows: Default::default(),
            index: layout.getattr("index_controls")?.is_truthy()?,
            dialogs,
            copies: names(ui, "copies")?,
            seat_children: names(ui, "seat_children")?,
            heads: names(&graph, "player_heads")?,
            selectors: names(&graph, "selectors")?,
            clicks: names(&graph, "delayed_clicks")?,
            shared: names(ui, "shared")?,
            images: names(ui, "image_recipes")?,
            grids: names(ui, "grids")?,
            rebuild: names(ui, "rebuild")?,
            observed: names(ui, "observed")?,
            isolated: names(ui, "isolated")?,
            borrowed: names(&scripts, "borrowed_controls")?,
            external: names(&scripts, "external_widgets")?,
            dormant: ui.getattr("dormant")?.extract()?,
            click_ids: names(ui, "click_ids")?,
            aliases: names(ui, "aliases")?,
            unbound: names(ui, "unbound_cells")?,
        };
        let router = Router {
            events: events::project_events(events, &scripts)?,
            widgets,
            visuals: world.getattr("visuals")?.is_truthy()?,
            cinema: world.getattr("cinema")?.is_truthy()?,
        };
        Ok(Self(plan, router))
    }
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(publication::scenario_inputs, module)?)?;
    module.add_function(wrap_pyfunction!(publication::retain_controls, module)?)?;
    module.add_function(wrap_pyfunction!(callback_guards, module)?)?;
    module.add_function(wrap_pyfunction!(checkpoint_ref, module)?)?;
    module.add_function(wrap_pyfunction!(area_witness, module)?)?;
    module.add_function(wrap_pyfunction!(area_notes, module)?)?;
    module.add_function(wrap_pyfunction!(null_statement, module)?)?;
    linked::register(module)?;
    cursors::register(module)?;
    live_owners::register(module)?;
    registered::register(module)?;
    registry::register(module)?;
    origins::register(module)?;
    readers::register(module)?;
    area_audit::register(module)?;
    region_keys::register(module)?;
    startup::register(module)?;
    startup_controls::register(module)?;
    cursor::register(module)?;
    dialog_projection::register(module)?;
    builder_surfaces::register(module)?;
    dialogs::register(module)?;
    domains::register(module)?;
    factories::register(module)?;
    contracts::register(module)?;
    coverage::register(module)?;
    subscriptions::register(module)?;
    clicks::register(module)?;
    cells::register(module)?;
    owner_checks::register(module)?;
    panels::register(module)?;
    publications::register(module)?;
    startup_windows::register(module)?;
    packed_ui::register(module)?;
    stock::register(module)?;
    staged::register(module)?;
    art_order::register(module)?;
    selectors::register(module)?;
    windows::register(module)?;
    surface::register(module)?;
    widgets::register(module)?;
    widget_sites::register(module)?;
    journals::register(module)?;
    layers::register(module)?;
    scalar_widgets::register(module)?;
    selections::register(module)?;
    shared::register(module)?;
    shared_hosts::register(module)?;
    shared_projection::register(module)?;
    shared_retirement::register(module)?;
    shared_routes::register(module)?;
    profiles::register(module)?;
    graph_controls::register(module)?;
    pipeline::register(module)?;
    policy::register(module)?;
    module.add("FIELD_DEFAULTS", DEFAULTS.to_vec())
}

fn keys(ids: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    ids.try_iter()?
        .map(|id| {
            let id = id?;
            if let Ok(value) = id.extract::<i64>() {
                Ok(value.to_string())
            } else {
                id.extract::<String>()
            }
        })
        .collect()
}
fn targets(scripts: &Bound<'_, PyAny>) -> PyResult<std::collections::HashMap<String, Vec<String>>> {
    let refs = scripts.getattr("static_refs")?;
    refs.try_iter()?
        .map(|key| {
            let key = key?;
            Ok((key.extract::<String>()?, keys(&refs.get_item(&key)?)?))
        })
        .collect()
}
#[pyfunction]
fn callback_guards(
    fixed: ums_galaxy::transfer::Routes,
    external: ums_galaxy::transfer::Routes,
    modes: ums_galaxy::transfer::Routes,
    aliases: std::collections::BTreeMap<String, Vec<String>>,
) -> (Lines, ums_galaxy::transfer::Routes) {
    references::callback_guards(&fixed, &external, &modes, &aliases)
}
#[pyfunction]
fn checkpoint_ref(
    kind: &str,
    value: &str,
    ids: &Bound<'_, PyAny>,
    save: bool,
    line: &str,
) -> PyResult<(String, Lines)> {
    let out = references::reference(kind, value, &keys(ids)?, save, line);
    Ok((out.code, out.checks))
}
#[pyfunction]
fn area_notes(name: &str, ids: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    Ok(ums_galaxy::inventory::projection::alias_notes(name, &keys(ids)?).into())
}
#[pyfunction]
fn area_witness(name: &str, ids: &Bound<'_, PyAny>, line: &str) -> PyResult<(String, Lines)> {
    let out = references::witness(name, &keys(ids)?, line).map_err(PyValueError::new_err)?;
    Ok((out.code, out.checks))
}
#[pyfunction]
fn null_statement(phase: &str, kind: &str, value: &str) -> PyResult<String> {
    references::empty(phase, kind, value).map_err(PyValueError::new_err)
}

fn fields(input: &Bound<'_, PyAny>) -> PyResult<ums_galaxy::transfer::Fields> {
    input
        .try_iter()?
        .map(|item| {
            let row = item?;
            Ok((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                selections::axes(&row.get_item(2)?)?,
            ))
        })
        .collect()
}
