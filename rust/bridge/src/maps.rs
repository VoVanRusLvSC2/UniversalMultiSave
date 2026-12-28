//! Filesystem work runs outside the host interpreter lock.
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use std::io;
use std::path::PathBuf;
use ums_map::components::{self, Comparison, Index};
use ums_map::{pack, publish, recovery};

fn error(e: io::Error) -> PyErr {
    match e.kind() {
        io::ErrorKind::InvalidData => PyValueError::new_err(e.to_string()),
        io::ErrorKind::Other => PyRuntimeError::new_err(e.to_string()),
        _ => e.into(),
    }
}

#[pyfunction]
fn digest(py: Python<'_>, path: PathBuf) -> PyResult<String> {
    py.allow_threads(|| components::digest(&path))
        .map_err(error)
}

#[pyfunction]
fn component_key(name: &str) -> PyResult<String> {
    components::key(name).map_err(error)
}

#[pyfunction]
fn component_index(py: Python<'_>, folder: PathBuf) -> PyResult<Index> {
    py.allow_threads(|| components::index(&folder))
        .map_err(error)
}

#[pyfunction]
fn component_hashes(py: Python<'_>, first: Index, second: Index) -> PyResult<Vec<Comparison>> {
    py.allow_threads(|| components::compare(&first, &second))
        .map_err(error)
}

#[pyfunction]
fn write_undo(py: Python<'_>, clean: PathBuf, game: PathBuf, destination: PathBuf) -> PyResult<()> {
    py.allow_threads(|| recovery::write(&clean, &game, &destination))
        .map_err(error)
}

#[pyfunction]
fn restore_components(py: Python<'_>, folder: PathBuf, backup: PathBuf) -> PyResult<()> {
    py.allow_threads(|| recovery::restore(&folder, &backup))
        .map_err(error)
}

#[pyfunction]
fn store_file(py: Python<'_>, source: PathBuf, destination: PathBuf) -> PyResult<()> {
    py.allow_threads(|| publish::store(&source, &destination))
        .map_err(error)
}

#[pyfunction]
fn publish_map(
    py: Python<'_>,
    game: PathBuf,
    target: PathBuf,
    backup: PathBuf,
    report: PathBuf,
    storage: PathBuf,
) -> PyResult<PathBuf> {
    py.allow_threads(|| publish::publish(&game, &target, &backup, &report, &storage))
        .map_err(error)
}

#[pyclass(frozen)]
struct PackedTree {
    files: Index,
    #[pyo3(get)]
    path: PathBuf,
}

#[pymethods]
impl PackedTree {
    fn verify(&self, py: Python<'_>, directory: PathBuf) -> PyResult<()> {
        py.allow_threads(|| pack::verify(&self.files, &directory))
            .map_err(error)
    }
}

#[pyfunction]
fn pack_components(
    py: Python<'_>,
    root: PathBuf,
    work: PathBuf,
    adapter: PathBuf,
    required: Vec<String>,
) -> PyResult<PackedTree> {
    let (path, files) = py
        .allow_threads(|| pack::pack(&root, &work, &adapter, &required))
        .map_err(error)?;
    Ok(PackedTree { files, path })
}

#[pyfunction]
fn local_sources(py: Python<'_>, root: PathBuf) -> PyResult<ums_map::sources::LocalSources> {
    py.allow_threads(|| ums_map::sources::local(&root))
        .map_err(error)
}

#[pyfunction]
fn game_revision(py: Python<'_>, root: PathBuf) -> PyResult<String> {
    py.allow_threads(|| ums_map::sources::revision(&root))
        .map_err(error)
}

#[pyfunction]
fn default_id(stem: &str) -> String {
    ums_map::sources::default_id(stem)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(default_id, module)?)?;
    module.add_function(wrap_pyfunction!(game_revision, module)?)?;
    module.add_function(wrap_pyfunction!(local_sources, module)?)?;
    module.add_function(wrap_pyfunction!(digest, module)?)?;
    module.add_function(wrap_pyfunction!(component_key, module)?)?;
    module.add_function(wrap_pyfunction!(component_index, module)?)?;
    module.add_function(wrap_pyfunction!(component_hashes, module)?)?;
    module.add_function(wrap_pyfunction!(write_undo, module)?)?;
    module.add_function(wrap_pyfunction!(restore_components, module)?)?;
    module.add_function(wrap_pyfunction!(store_file, module)?)?;
    module.add_function(wrap_pyfunction!(publish_map, module)?)?;
    module.add_function(wrap_pyfunction!(pack_components, module)?)?;
    Ok(())
}
