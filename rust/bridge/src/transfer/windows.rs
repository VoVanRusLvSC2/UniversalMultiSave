//! Keep Recovery queries on the existing worker. All merging, clock
//! validation and constructor emission use the same Rust recipe reader.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    window_recipes::{self, Clocks, Templates},
    Names,
};

#[pyfunction]
fn window_styles() -> PyResult<String> {
    serde_json::to_string(window_recipes::PRESENTATION)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}
#[pyfunction]
fn window_templates(items: &str) -> PyResult<Templates> {
    let records = serde_json::from_str(items)
        .map_err(|e| PyValueError::new_err(format!("Invalid window origins: {e}")))?;
    window_recipes::merge(records).map_err(PyValueError::new_err)
}
#[pyfunction]
fn window_startup(
    origins: Clocks,
    templates: Templates,
    started: Names,
) -> PyResult<(Clocks, Clocks)> {
    window_recipes::startup(&origins, &templates, &started).map_err(PyValueError::new_err)
}
#[pyfunction]
fn guarded_constructor(recipe: &str, target: &str) -> PyResult<String> {
    window_recipes::guarded(recipe, target).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(window_styles, module)?)?;
    module.add_function(wrap_pyfunction!(window_templates, module)?)?;
    module.add_function(wrap_pyfunction!(window_startup, module)?)?;
    module.add_function(wrap_pyfunction!(guarded_constructor, module)?)?;
    Ok(())
}
