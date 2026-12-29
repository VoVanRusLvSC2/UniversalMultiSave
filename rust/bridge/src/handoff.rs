//! Native continuation storage. Only the final emission rows and the
//! evidence used by other compiler passes leave this module.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::frames::handoff::stage::{self, Plans};

#[pyfunction]
fn index_checks(plans: Plans, owners: BTreeSet<usize>) -> PyResult<Vec<String>> {
    stage::checks(&plans, &owners).map_err(PyValueError::new_err)
}
#[pyfunction]
fn emit_staging(plans: Plans, workers: BTreeMap<usize, String>) -> PyResult<String> {
    stage::emit(&plans, &workers).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(index_checks, module)?)?;
    module.add_function(wrap_pyfunction!(emit_staging, module)?)?;
    Ok(())
}
