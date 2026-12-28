//! Local cache failure must never prevent compiling the source.
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use std::path::PathBuf;
use ums_map::cache;

#[pyfunction]
fn cache_read<'py>(py: Python<'py>, scope: PathBuf, key: &str) -> Option<Bound<'py, PyBytes>> {
    let data = py.allow_threads(|| cache::read(&scope, key)).ok()??;
    Some(PyBytes::new(py, &data))
}

#[pyfunction]
fn cache_write(py: Python<'_>, scope: PathBuf, key: &str, payload: &[u8]) {
    let _ = py.allow_threads(|| cache::write(&scope, key, payload));
}

#[pyfunction]
fn cache_fingerprint(
    py: Python<'_>,
    engine: &[u8],
    settings: &[u8],
    files: Vec<(String, String)>,
    mut rules: Vec<(String, PathBuf)>,
) -> PyResult<String> {
    py.allow_threads(|| cache::fingerprint(engine, settings, &files, &mut rules))
        .map_err(Into::into)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(cache_read, module)?)?;
    module.add_function(wrap_pyfunction!(cache_write, module)?)?;
    module.add_function(wrap_pyfunction!(cache_fingerprint, module)?)?;
    Ok(())
}
