//! Recovery owns the syntax tree. Rust owns context selection and every edit.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashSet;
use ums_galaxy::{
    observers as obs,
    recovery::{Error, Site},
};

#[pyfunction]
fn observer_sites(
    source: &str,
    wanted: HashSet<String>,
    query: &Bound<'_, PyAny>,
) -> PyResult<Vec<Site>> {
    obs::sites(source, &wanted, |text| query.call1((text,))?.extract()).map_err(|e| match e {
        Error::Invalid(message) => PyValueError::new_err(message),
        Error::Host(error) => error,
    })
}
#[pyfunction]
fn observer_route(source: &str, sites: Vec<Site>) -> PyResult<String> {
    obs::route(source, &sites).map_err(PyValueError::new_err)
}
#[pyfunction]
fn observer_id(name: &str) -> String {
    obs::adapter_id(name)
}
#[pyfunction]
fn observer_targets(source: &str) -> bool {
    obs::has_targets(source)
}
#[pyfunction]
fn observer_report(rows: Vec<obs::Body>) -> String {
    obs::report(&rows)
}
#[pyfunction]
fn observer_audit(
    source: Vec<obs::Original>,
    generated: Vec<obs::Generated>,
    libraries: HashSet<String>,
) -> String {
    obs::audit(&source, &generated, &libraries)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("OBSERVER_API", obs::API)?;
    module.add("OBSERVER_GUI", obs::catalog::GUI.to_vec())?;
    module.add("OBSERVER_TARGETS", obs::targets().collect::<Vec<_>>())?;
    module.add_function(wrap_pyfunction!(observer_sites, module)?)?;
    module.add_function(wrap_pyfunction!(observer_route, module)?)?;
    module.add_function(wrap_pyfunction!(observer_id, module)?)?;
    module.add_function(wrap_pyfunction!(observer_targets, module)?)?;
    module.add_function(wrap_pyfunction!(observer_report, module)?)?;
    module.add_function(wrap_pyfunction!(observer_audit, module)?)?;
    Ok(())
}
