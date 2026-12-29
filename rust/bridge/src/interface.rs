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

#[pyfunction]
fn conversion_ledger(py: Python<'_>, text: &str) -> String {
    py.allow_threads(|| ums_map::coverage::conversion::inspect(text).to_string())
}

#[pyfunction]
fn scenario_tree(
    py: Python<'_>,
    root: PathBuf,
    report: PathBuf,
    output: PathBuf,
) -> PyResult<(usize, usize, usize, usize)> {
    py.allow_threads(|| -> std::io::Result<_> {
        let data = std::fs::read(report)?;
        let result: serde_json::Value =
            serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data))?;
        drop(data);
        let counts = ums_map::tree::summary(&result)?;
        ums_map::tree::write(&root, &result, &output)?;
        Ok(counts)
    })
    .map_err(Into::into)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(conversion_ledger, module)?)?;
    module.add_function(wrap_pyfunction!(scenario_tree, module)?)?;
    module.add_function(wrap_pyfunction!(scenario_coverage, module)?)
}
