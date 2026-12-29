use super::live_owners::names;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    registry::coverage::{self, Controls, Role, Updates, Windows},
    Names, Routes,
};

#[pyfunction]
fn registered_report(
    rows: Vec<String>,
    slots: Vec<(usize, String, String)>,
    profiles: Controls,
    windows: Windows,
) -> PyResult<Updates> {
    coverage::finalize(&rows, &slots, &profiles, &windows).map_err(PyValueError::new_err)
}
#[pyfunction(signature=(rows,covered,role="Control"))]
fn registered_families(
    rows: Vec<String>,
    covered: &Bound<'_, PyAny>,
    role: &str,
) -> PyResult<Names> {
    let role =
        Role::parse(role).ok_or_else(|| PyValueError::new_err("Unknown registered widget type"))?;
    Ok(coverage::families(&rows, &names(covered)?, role))
}
#[pyfunction]
fn verify_sequences(rows: Vec<String>) -> PyResult<()> {
    coverage::verify_sequences(&rows).map_err(PyValueError::new_err)
}
#[pyfunction]
fn relative_checks(rows: Vec<String>, windows: Names) -> PyResult<Routes> {
    coverage::relative_checks(&rows, &windows).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(registered_report, module)?)?;
    module.add_function(wrap_pyfunction!(registered_families, module)?)?;
    module.add_function(wrap_pyfunction!(verify_sequences, module)?)?;
    module.add_function(wrap_pyfunction!(relative_checks, module)?)?;
    Ok(())
}
