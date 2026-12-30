//! Keep Recovery queries on the existing worker. All merging, clock
//! validation and constructor emission use the same Rust recipe reader.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    window_owners::{self, Constructors},
    window_recipes::{self, Clocks, Templates},
    Names,
};

use crate::queries::analysis::RecoveryAnalysis;
use ums_recovery::analysis::windows::Idle;

#[pyfunction]
fn window_templates(py: Python<'_>, ast: &RecoveryAnalysis, source: &str) -> PyResult<Templates> {
    ast.with(py, |a| a.window_templates(source))
}
#[pyfunction]
fn window_origins(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    source: &str,
    templates: Templates,
    imports: Names,
    records: bool,
) -> PyResult<(Clocks, Clocks)> {
    ast.with(py, |a| {
        a.window_origins(source, &templates, &imports, records)
    })
}
#[pyfunction]
fn idle_windows(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    source: &str,
    fields: Names,
    excluded: Names,
) -> PyResult<Idle> {
    ast.with(py, |a| a.idle_windows(source, &fields, &excluded))
}
type Projection = (
    Templates,
    Clocks,
    Clocks,
    Constructors,
    Names,
    Names,
    Clocks,
    Idle,
);
#[pyfunction]
fn timer_windows(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    source: &str,
    imports: Names,
    actions: Names,
) -> PyResult<Projection> {
    let w = ast.with(py, |a| a.timer_windows(source, &imports, &actions))?;
    Ok((
        w.recipes, w.origins, w.records, w.direct, w.timers, w.retired, w.checked, w.idle,
    ))
}

#[pyfunction]
fn window_startup(
    origins: Clocks,
    templates: Templates,
    started: Names,
    records: Names,
) -> PyResult<(Clocks, Clocks)> {
    window_owners::bind(&origins, &templates, &started, &records).map_err(PyValueError::new_err)
}
#[pyfunction]
fn guarded_constructor(recipe: &str, target: &str) -> PyResult<String> {
    window_recipes::guarded(recipe, target).map_err(PyValueError::new_err)
}

#[pyfunction]
fn close_releases(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    code: &str,
    report: &str,
) -> PyResult<String> {
    ast.with(py, |a| a.close_releases(code, report))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(timer_windows, module)?)?;
    module.add_function(wrap_pyfunction!(window_origins, module)?)?;
    module.add_function(wrap_pyfunction!(idle_windows, module)?)?;
    module.add_function(wrap_pyfunction!(close_releases, module)?)?;
    module.add_function(wrap_pyfunction!(window_templates, module)?)?;
    module.add_function(wrap_pyfunction!(window_startup, module)?)?;
    module.add_function(wrap_pyfunction!(guarded_constructor, module)?)?;
    Ok(())
}
