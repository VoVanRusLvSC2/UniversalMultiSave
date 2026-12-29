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

#[pyfunction(signature=(engine,settings,files,paths,root=None))]
fn cache_fingerprint(
    py: Python<'_>,
    engine: &[u8],
    settings: &[u8],
    files: Vec<(String, String)>,
    paths: Vec<PathBuf>,
    root: Option<PathBuf>,
) -> PyResult<String> {
    py.allow_threads(|| {
        let mut rules = cache::rule_paths(root.as_deref(), paths)?;
        cache::fingerprint(engine, settings, &files, &mut rules)
    })
    .map_err(Into::into)
}

#[pyfunction]
fn project_fingerprint(
    py: Python<'_>,
    engine: &[u8],
    settings: &[u8],
    files: Vec<(String, String)>,
    root: PathBuf,
    dependencies: Vec<PathBuf>,
) -> Option<String> {
    py.allow_threads(|| {
        let mut rules = cache::project_rules(&root, &dependencies).ok()?;
        cache::fingerprint(engine, settings, &files, &mut rules).ok()
    })
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(project_fingerprint, module)?)?;
    module.add_function(wrap_pyfunction!(cache_read, module)?)?;
    module.add_function(wrap_pyfunction!(cache_write, module)?)?;
    module.add_function(wrap_pyfunction!(cache_fingerprint, module)?)?;
    Ok(())
}
