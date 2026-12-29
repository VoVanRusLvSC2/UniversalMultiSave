//! Copy routing data once per map. Native UI emitters and scalar transfers
//! share a checked array envelope and the same plan for resolving owners.
mod events;
mod linked;
mod registered;
mod selections;
mod shared;
mod shared_hosts;
mod shared_routes;
mod surface;
mod widgets;
mod windows;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    references,
    router::{Route, Router, Widgets},
    Axes, Names, Phase, Plan, Row, Statement, DEFAULTS,
};

fn names(obj: &Bound<'_, PyAny>, key: &str) -> PyResult<Names> {
    obj.getattr(key)?
        .try_iter()?
        .map(|k| k?.extract::<String>())
        .collect()
}
#[pyclass(frozen, module = "_ums_native")]
struct TransferPlan(Plan, Router);
type Lines = Vec<String>;

#[pymethods]
impl TransferPlan {
    #[new]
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
            window_clocks: world.getattr("window_clocks")?.extract()?,
            checked_windows: world.getattr("checked_windows")?.extract()?,
            goals: names(world, "goals")?,
            member_goals: names(world, "member_goals")?,
            destroyed_all: names(world, "destroyed_all")?,
            geometries: world.getattr("geometries")?.extract()?,
            bindings: names(world, "bindings")?,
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
    fn route(
        &self,
        path: &str,
        kind: &str,
        axes: Axes,
        action: &str,
    ) -> PyResult<Option<TransferStep>> {
        let phase = Phase::parse(action).map_err(PyValueError::new_err)?;
        let row = self
            .0
            .row(path, kind, axes, phase)
            .map_err(PyValueError::new_err)?;
        let (route, mut stmt) = self.1.route(&self.0, &row).map_err(PyValueError::new_err)?;
        let mode = match route {
            Route::Skip => return Ok(None),
            Route::Inline(_) => "Inline",
            Route::Shared => "Shared",
            Route::Alias => "Alias",
            Route::Registered => "Registered",
            Route::IndexGrid => "IndexGrid",
            Route::Prepare => "Prepare",
            Route::Control => "Control",
            Route::Window => "Window",
            Route::Native => "Native",
        };
        let opening = match route {
            Route::Inline(code) => vec![code],
            Route::Shared => vec![],
            _ => self
                .1
                .opening(&self.0, &row, &mut stmt)
                .map_err(PyValueError::new_err)?,
        };
        Ok(Some(TransferStep {
            row,
            mode,
            opening,
            stmt,
        }))
    }
}
#[pyclass(frozen, module = "_ums_native")]
struct TransferStep {
    row: Row,
    #[pyo3(get)]
    mode: &'static str,
    #[pyo3(get)]
    opening: Lines,
    stmt: Statement,
}
#[pymethods]
impl TransferStep {
    fn payload(&self) -> (&str, &str, &str, &str, Lines, Lines) {
        (
            &self.row.key,
            &self.row.field,
            &self.row.pad,
            &self.stmt.code,
            self.stmt.checks.clone(),
            self.stmt.report.clone(),
        )
    }
    #[getter]
    fn compact(&self) -> bool {
        self.row.compact()
    }
    fn finish(&self, stmt: &str) -> PyResult<Lines> {
        self.row.finish(stmt).map_err(PyValueError::new_err)
    }
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(checkpoint_ref, module)?)?;
    module.add_function(wrap_pyfunction!(area_witness, module)?)?;
    module.add_function(wrap_pyfunction!(null_statement, module)?)?;
    linked::register(module)?;
    registered::register(module)?;
    windows::register(module)?;
    surface::register(module)?;
    widgets::register(module)?;
    selections::register(module)?;
    shared::register(module)?;
    shared_hosts::register(module)?;
    shared_routes::register(module)?;
    module.add_class::<TransferPlan>()?;
    module.add_class::<TransferStep>()?;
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
fn area_witness(name: &str, ids: &Bound<'_, PyAny>, line: &str) -> PyResult<(String, Lines)> {
    let out = references::witness(name, &keys(ids)?, line).map_err(PyValueError::new_err)?;
    Ok((out.code, out.checks))
}
#[pyfunction]
fn null_statement(phase: &str, kind: &str, value: &str) -> PyResult<String> {
    references::empty(phase, kind, value).map_err(PyValueError::new_err)
}
