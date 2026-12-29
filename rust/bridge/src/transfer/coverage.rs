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
type Checked = (bool, bool, Names, Routes);
#[pyfunction]
fn verify_registered(
    rows: Vec<String>,
    mixed: Names,
    routes: std::collections::HashSet<(String, String)>,
    words: &Bound<'_, pyo3::types::PyList>,
) -> PyResult<Checked> {
    let plan = ums_galaxy::transfer::registry::packed::Witness::from_rows(&rows, &mixed, &routes)
        .map_err(PyValueError::new_err)?;
    let result = (
        plan.private_only,
        plan.check_lists,
        plan.selections.clone(),
        plan.child_lists.clone(),
    );
    if !plan.private_only {
        // Hold references during the scan instead of copying every Galaxy
        // token into a second owned string on large maps.
        let objects: Vec<_> = words.iter().collect();
        let text = objects
            .iter()
            .map(|t| t.extract::<&str>())
            .collect::<PyResult<Vec<_>>>()?;
        plan.verify(&text).map_err(PyValueError::new_err)?;
    }
    Ok(result)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify_registered, module)?)?;
    module.add_function(wrap_pyfunction!(registered_report, module)?)?;
    module.add_function(wrap_pyfunction!(registered_families, module)?)?;
    module.add_function(wrap_pyfunction!(verify_sequences, module)?)?;
    module.add_function(wrap_pyfunction!(relative_checks, module)?)?;
    Ok(())
}
