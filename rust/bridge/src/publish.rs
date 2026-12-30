//! Convert committed bindings only. Tentative allocations never grant a
//! callback an execution slot, or a label a replay proof.
use crate::registrations::CallbackIndex;
use pyo3::prelude::*;
use std::collections::HashMap;
use ums_galaxy::frames::{
    publish::{self, Bindings, Closed},
    registrations::{local::Request, Names},
};

type Routes = (
    Closed,
    Vec<String>,
    Names,
    Vec<String>,
    HashMap<String, String>,
);
#[pyfunction]
fn private_callbacks(
    py: Python<'_>,
    tree: &crate::queries::analysis::RecoveryAnalysis,
    source: &str,
    exported: Names,
) -> PyResult<HashMap<String, String>> {
    tree.with(py, move |a| {
        Ok(a.lazy_routes(source, &exported, false)?.private)
    })
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature=(tree,source,registry,entries,resolved,workers,closed))]
fn frame_routes(
    py: Python<'_>,
    tree: &crate::queries::analysis::RecoveryAnalysis,
    source: &str,
    registry: Option<&CallbackIndex>,
    entries: Vec<Request>,
    resolved: Bindings,
    workers: HashMap<u32, String>,
    closed: bool,
) -> PyResult<Routes> {
    let exported = resolved.keys().cloned().collect();
    let lazy = tree.with(py, move |a| a.lazy_routes(source, &exported, closed))?;
    let result = publish::callbacks(
        registry.map(|r| &r.0),
        &entries,
        &resolved,
        &lazy.private,
        &workers,
        lazy.closed,
    );
    Ok((
        result.closed,
        result.unsafe_handles,
        result.unstable,
        result.notes,
        lazy.private,
    ))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(private_callbacks, module)?)?;
    module.add_function(wrap_pyfunction!(frame_routes, module)?)?;
    Ok(())
}
