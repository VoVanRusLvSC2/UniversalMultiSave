//! Keep per-project source and suspension scope explicit at the host boundary.
use crate::effects::Effects;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::path::PathBuf;
use ums_galaxy::{
    effects::{
        dependencies::{self, Body, File, Helpers},
        Recovery,
    },
    inline::Names,
};
use ums_map::dependencies::{load, Sources};

#[pyfunction]
#[pyo3(signature=(base,env,explicit))]
fn dependency_sources(
    py: Python<'_>,
    base: PathBuf,
    env: Option<String>,
    explicit: Vec<PathBuf>,
) -> PyResult<Sources> {
    py.allow_threads(|| load(&base, env.as_deref().map(std::ffi::OsStr::new), explicit))
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

type Index = (Vec<Body>, Names, Helpers, Names);

#[pyfunction]
fn library_index(py: Python<'_>, engine: &Effects, files: Vec<File>) -> PyResult<Index> {
    let index = py
        .allow_threads(|| dependencies::Library::collect(&engine.0, files))
        .map_err(PyValueError::new_err)?;
    Ok((index.definitions, index.waits, index.helpers, index.cinema))
}
#[pyfunction]
#[pyo3(signature=(engine,source,syntax,cinema))]
fn library_cinema(
    py: Python<'_>,
    engine: &Effects,
    source: &str,
    syntax: Option<Recovery>,
    cinema: Names,
) -> PyResult<bool> {
    py.allow_threads(|| dependencies::reachable(&engine.0, source, syntax, &cinema))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
#[pyo3(signature=(engine,source,syntax,external))]
fn library_report(
    py: Python<'_>,
    engine: &Effects,
    source: &str,
    syntax: Option<Recovery>,
    external: Names,
) -> PyResult<String> {
    py.allow_threads(|| dependencies::report(&engine.0, source, syntax, &external))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn function_report(py: Python<'_>, engine: &Effects, files: Vec<File>) -> PyResult<String> {
    py.allow_threads(|| dependencies::describe(&engine.0, files).map(|v| v.to_string()))
        .map_err(PyValueError::new_err)
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(dependency_sources, module)?)?;
    module.add_function(wrap_pyfunction!(library_index, module)?)?;
    module.add_function(wrap_pyfunction!(library_cinema, module)?)?;
    module.add_function(wrap_pyfunction!(library_report, module)?)?;
    module.add_function(wrap_pyfunction!(function_report, module)?)?;
    Ok(())
}
