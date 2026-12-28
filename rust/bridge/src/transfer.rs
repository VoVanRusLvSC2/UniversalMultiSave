//! Copy routing data once per map. Python retains only unresolved UI and event
//! branches and appends their statements to the same checked array envelope.
mod events;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{references, Axes, Names, Phase, Plan, Row, DEFAULTS};

fn names(obj: &Bound<'_, PyAny>, key: &str) -> PyResult<Names> {
    obj.getattr(key)?
        .try_iter()?
        .map(|k| k?.extract::<String>())
        .collect()
}
#[pyclass(frozen, module = "_ums_native")]
struct TransferPlan(Plan);
#[pyclass(frozen, module = "_ums_native")]
struct TransferRow(Row);
type Lines = Vec<String>;
type Opening = (TransferRow, String, String, String, Lines, Lines);

#[pymethods]
impl TransferPlan {
    #[new]
    fn new(
        layout: &Bound<'_, PyAny>,
        ui: &Bound<'_, PyAny>,
        world: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let scripts = layout.getattr("scripts")?;
        Ok(Self(Plan {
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
            windows: world.getattr("windows")?.extract()?,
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
        }))
    }
    fn opening(&self, path: &str, kind: &str, axes: Axes, action: &str) -> PyResult<Opening> {
        let phase = Phase::parse(action).map_err(PyValueError::new_err)?;
        let r = self
            .0
            .row(path, kind, axes, phase)
            .map_err(PyValueError::new_err)?;
        let checks = self.0.preflight(&r).map_err(PyValueError::new_err)?;
        let (key, field, pad, begin) = (r.key.clone(), r.field.clone(), r.pad.clone(), r.begin());
        Ok((TransferRow(r), key, field, pad, begin, checks))
    }
    fn handle(&self, row: &TransferRow) -> PyResult<Option<(String, Lines)>> {
        Ok(self
            .0
            .handle(&row.0)
            .map_err(PyValueError::new_err)?
            .map(|s| (s.code, s.checks)))
    }
    fn statement(&self, row: &TransferRow) -> PyResult<(String, Lines, Lines)> {
        let out = self.0.statement(&row.0).map_err(PyValueError::new_err)?;
        Ok((out.code, out.checks, out.report))
    }
}
#[pymethods]
impl TransferRow {
    #[getter]
    fn compact(&self) -> bool {
        self.0.compact()
    }
    fn finish(&self, stmt: &str) -> PyResult<Lines> {
        self.0.finish(stmt).map_err(PyValueError::new_err)
    }
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(checkpoint_ref, module)?)?;
    module.add_function(wrap_pyfunction!(area_witness, module)?)?;
    module.add_function(wrap_pyfunction!(null_statement, module)?)?;
    module.add_class::<events::TriggerTransfer>()?;
    module.add_class::<TransferPlan>()?;
    module.add_class::<TransferRow>()?;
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
