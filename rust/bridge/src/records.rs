//! Adapt TriggerData shape projections to the same Recovery session as storage.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;
use ums_galaxy::storage::Field;
use ums_map::gui::records::{self, Bindings, Object, Pins, Shape, Variable};

#[pyfunction]
#[pyo3(signature=(ast,source,reference,nodes,variables))]
fn pin_records(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    source: &str,
    reference: Option<&str>,
    nodes: Vec<Vec<String>>,
    variables: Vec<Variable>,
) -> PyResult<Pins> {
    ast.with(py, |a| {
        let Some(schema) = a.schema(source)? else {
            return Ok(Pins::default());
        };
        let other = if let Some(text) = reference {
            let Some(other) = a.schema(text)? else {
                return Ok(Pins::default());
            };
            Some(other)
        } else {
            None
        };
        records::pin(&schema, other.as_ref(), &nodes, &variables)
            .map_err(ums_recovery::Failure::InvalidPlan)
    })
}
#[pyfunction]
fn record_globals(
    py: Python<'_>,
    rows: Vec<Field>,
    nodes: Vec<Object>,
    locales: Vec<String>,
    revision: &str,
) -> (Bindings, Bindings) {
    py.allow_threads(|| records::globals(&rows, &nodes, locales, revision))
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
    module.add_function(wrap_pyfunction!(record_globals, module)?)?;
    module.add_function(wrap_pyfunction!(record_compatible, module)?)?;
    module.add_function(wrap_pyfunction!(trigger_identities, module)?)?;
    module.add_function(wrap_pyfunction!(member_ownership, module)?)?;
    Ok(())
}
