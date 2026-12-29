use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::frames::{action_section, cinema};

#[pyfunction]
fn film_module(campaign: bool) -> String {
    cinema::module(campaign)
}
#[pyfunction]
fn film_instrument(source: &str) -> PyResult<String> {
    cinema::instrument(source).map_err(PyValueError::new_err)
}
#[pyfunction]
fn campaign_sites(code: &str, paths: Vec<Option<String>>) -> PyResult<cinema::Changes> {
    cinema::campaign(code, &paths).map_err(PyValueError::new_err)
}
#[pyfunction]
fn film_waits(actions: &str, dialog_only: bool) -> PyResult<String> {
    cinema::waits(actions, dialog_only).map_err(PyValueError::new_err)
}
#[pyfunction]
fn action_position(body: &str) -> Option<usize> {
    action_section::position(body)
}
#[pyfunction]
fn worker_section(body: &str) -> PyResult<(String, String, String, bool)> {
    action_section::parts(body).map_err(PyValueError::new_err)
}
#[pyfunction]
fn worker_initial(actions: &str, initial: &str, direct_timer: bool) -> PyResult<(String, String)> {
    action_section::checked(actions, initial, direct_timer).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(film_module, module)?)?;
    module.add_function(wrap_pyfunction!(film_instrument, module)?)?;
    module.add_function(wrap_pyfunction!(campaign_sites, module)?)?;
    module.add_function(wrap_pyfunction!(film_waits, module)?)?;
    module.add_function(wrap_pyfunction!(action_position, module)?)?;
    module.add_function(wrap_pyfunction!(worker_section, module)?)?;
    module.add_function(wrap_pyfunction!(worker_initial, module)?)?;
    Ok(())
}
