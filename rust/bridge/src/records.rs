//! Adapt TriggerData shape projections to the same Recovery session as storage.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;
use ums_galaxy::storage::Field;
use ums_map::gui::records::{self, Bindings, Shape};

#[pyfunction]
#[pyo3(signature=(ast,xml,source,reference=None))]
fn pin_records(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    xml: &str,
    source: &str,
    reference: Option<&str>,
) -> PyResult<(Vec<ums_map::gui::transaction::Patch>, Bindings)> {
    ast.with(py, |a| {
        let (tx, pins) = records::document::prepare(a, xml, source, reference)?;
        Ok((tx.patches(), pins))
    })
}
#[pyfunction]
fn editor_bindings(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    folder: std::path::PathBuf,
    xml: &str,
    code: &str,
    combined: &str,
    revision: &str,
) -> PyResult<(Vec<ums_map::gui::transaction::Patch>, Bindings)> {
    ast.with(py, |a| {
        let (tx, pins) = records::document::bindings(a, &folder, xml, code, combined, revision)?;
        Ok((tx.patches(), pins))
    })
}

#[pyfunction]
fn record_globals(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    xml: &str,
    code: &str,
    locales: Vec<String>,
    revision: &str,
) -> PyResult<(Bindings, Bindings)> {
    ast.with(py, |a| {
        records::document::globals(a, xml, code, locales, revision)
    })
}
#[pyfunction]
fn record_compatible(kind: &str, dims: Vec<Option<i64>>, shape: Shape, is_record: bool) -> bool {
    records::compatible(kind, &dims, &shape, is_record)
}

use ums_galaxy::inventory::identity;
#[pyfunction]
fn trigger_identities(
    py: Python<'_>,
    source: &str,
    gui: Vec<(String, String)>,
    rows: Vec<Field>,
    revision: &str,
) -> PyResult<Bindings> {
    py.allow_threads(|| identity::trigger_ids(source, gui, &rows, revision))
        .map_err(pyo3::exceptions::PyValueError::new_err)
}
#[pyfunction]
fn member_ownership(
    py: Python<'_>,
    source: &str,
    roots: std::collections::HashSet<String>,
) -> PyResult<identity::Managed> {
    py.allow_threads(|| identity::members(source, &roots))
        .map_err(pyo3::exceptions::PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(pin_records, module)?)?;
    module.add_function(wrap_pyfunction!(editor_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(record_globals, module)?)?;
    module.add_function(wrap_pyfunction!(record_compatible, module)?)?;
    module.add_function(wrap_pyfunction!(trigger_identities, module)?)?;
    module.add_function(wrap_pyfunction!(member_ownership, module)?)?;
    Ok(())
}
