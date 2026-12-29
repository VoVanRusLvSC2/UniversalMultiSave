//! Export the resolved native ownership facts to the transitional host.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;

#[pyfunction]
fn script_scope(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    ast: &RecoveryAnalysis,
) -> PyResult<()> {
    let scope = ast.with(state.py(), |a| a.script_scope(&sources))?;
    state.setattr("include_names", scope.include)?;
    state.setattr("include_actions", scope.actions)?;
    state.setattr("private_include_names", scope.private)?;
    state.setattr(
        "startup_imports",
        pyo3::types::PyFrozenSet::new(state.py(), scope.imports)?,
    )?;
    state.setattr("aliases", scope.aliases)?;
    state.setattr("literal_handles", scope.literal)?;
    state.setattr("unit_handles", scope.derived)?;
    state.setattr("reset_members", scope.reset)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(script_scope, module)?)?;
    Ok(())
}
