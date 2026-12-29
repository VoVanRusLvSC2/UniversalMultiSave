//! Host entry point for the same read-only report as the standalone CLI.
use crate::{catalog::RecoveryFrontend, effects::Effects};
use pyo3::prelude::*;
use std::path::PathBuf;
use ums_galaxy::inline::Names;
use ums_map::{coverage::Compiler, dependencies::Sources};

#[pyfunction]
#[pyo3(signature=(root, tools, inputs, engine, extra, audit=None))]
fn scenario_coverage(
    py: Python<'_>,
    root: PathBuf,
    tools: &RecoveryFrontend,
    inputs: Sources,
    engine: &Effects,
    extra: Names,
    audit: Option<PathBuf>,
) -> PyResult<String> {
    py.allow_threads(|| {
        let mut compiler = Compiler::new(&tools.0)?.audit_all(audit.as_deref());
        compiler
            .report(&root, &inputs, &engine.0, &extra)
            .map(|data| data.to_string())
    })
    .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(scenario_coverage, module)?)
}
