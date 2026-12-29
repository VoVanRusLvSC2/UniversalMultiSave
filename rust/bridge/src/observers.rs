//! Recovery owns the syntax tree. Rust owns context selection and every edit.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashSet;
use ums_galaxy::{observers as obs, recovery::Site};

#[pyfunction]
fn observer_sites(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    source: &str,
    wanted: HashSet<String>,
) -> PyResult<Vec<Site>> {
    ast.with(py, move |a| a.observer_sites(source, &wanted))
}
#[pyfunction]
fn observer_route(source: &str, sites: Vec<Site>) -> PyResult<String> {
    obs::route(source, &sites).map_err(PyValueError::new_err)
}
#[pyfunction]
fn observer_id(name: &str) -> String {
    obs::adapter_id(name)
}

use crate::{effects::Effects, queries::analysis::RecoveryAnalysis};
use ums_recovery::analysis::library_observers::{LibraryChanges, Sources};

#[pyfunction]
fn observer_report(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    source: &str,
) -> PyResult<String> {
    ast.with(py, |a| a.observer_report(&effects.0, source))
}
#[pyfunction]
fn observer_audit(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    source: Sources,
    generated: Sources,
    libraries: HashSet<String>,
) -> PyResult<String> {
    ast.with(py, move |a| {
        a.observer_audit(&effects.0, source, &generated, &libraries)
    })
}

#[pyfunction]
fn route_libraries(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    source: &str,
    ids: Vec<String>,
    custom: Vec<String>,
    snippets: Vec<String>,
) -> PyResult<LibraryChanges> {
    ast.with(py, move |a| {
        a.route_libraries(&effects.0, source, ids, custom, snippets)
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("OBSERVER_API", obs::API)?;
    module.add("OBSERVER_GUI", obs::catalog::GUI.to_vec())?;
    module.add("OBSERVER_TARGETS", obs::targets().collect::<Vec<_>>())?;
    module.add_function(wrap_pyfunction!(observer_sites, module)?)?;
    module.add_function(wrap_pyfunction!(observer_route, module)?)?;
    module.add_function(wrap_pyfunction!(observer_id, module)?)?;
    module.add_function(wrap_pyfunction!(route_libraries, module)?)?;
    module.add_function(wrap_pyfunction!(observer_report, module)?)?;
    module.add_function(wrap_pyfunction!(observer_audit, module)?)?;
    Ok(())
}
