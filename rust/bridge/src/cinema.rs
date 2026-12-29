use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::frames::cinema;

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
#[pyo3(signature=(source, id, adapter, workers, events, cinema))]
fn link_scenario(
    source: &str,
    id: &str,
    adapter: &str,
    workers: &str,
    events: &str,
    cinema: Option<bool>,
) -> PyResult<(String, String)> {
    let plan = ums_galaxy::linker::Scenario {
        id,
        adapter,
        workers,
        events,
        cinema,
    };
    let out = plan.link(source).map_err(PyValueError::new_err)?;
    Ok((out.game, out.editor))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(link_scenario, module)?)?;
    module.add_function(wrap_pyfunction!(film_module, module)?)?;
    module.add_function(wrap_pyfunction!(film_instrument, module)?)?;
    module.add_function(wrap_pyfunction!(campaign_sites, module)?)?;
    module.add_function(wrap_pyfunction!(film_waits, module)?)?;
    Ok(())
}
