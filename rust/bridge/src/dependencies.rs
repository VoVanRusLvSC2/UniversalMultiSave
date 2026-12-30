//! Keep per-project source and suspension scope explicit at the host boundary.
use crate::{effects::Effects, queries::analysis::RecoveryAnalysis};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::path::PathBuf;
use ums_galaxy::{
    effects::dependencies::{self, Body, Helpers},
    inline::Names,
};
use ums_map::dependencies::{load, Sources};
use ums_recovery::Failure;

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

type SourcesByName = Vec<(String, String)>;

#[pyfunction]
fn library_index(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    engine: &Effects,
    files: SourcesByName,
) -> PyResult<Index> {
    ast.with(py, move |a| {
        let files = a.worker.dependency_files(a.cache, a.policy, files)?;
        let index =
            dependencies::Library::collect(&engine.0, files).map_err(Failure::InvalidPlan)?;
        Ok((index.definitions, index.waits, index.helpers, index.cinema))
    })
}

#[pyfunction]
fn library_cinema(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    engine: &Effects,
    source: &str,
    cinema: Names,
) -> PyResult<bool> {
    ast.with(py, move |a| {
        let syntax = a.worker.syntax(a.cache, a.policy, source)?;
        dependencies::reachable(&engine.0, source, syntax, &cinema).map_err(Failure::InvalidPlan)
    })
}

#[pyfunction]
fn library_report(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    engine: &Effects,
    source: &str,
    external: Names,
) -> PyResult<String> {
    ast.with(py, move |a| {
        let syntax = a.worker.syntax(a.cache, a.policy, source)?;
        dependencies::report(&engine.0, source, syntax, &external).map_err(Failure::InvalidPlan)
    })
}

#[pyfunction]
fn function_report(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    engine: &Effects,
    files: SourcesByName,
) -> PyResult<String> {
    ast.with(py, move |a| {
        let files = a.worker.dependency_files(a.cache, a.policy, files)?;
        dependencies::describe(&engine.0, files)
            .map(|v| v.to_string())
            .map_err(Failure::InvalidPlan)
    })
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(dependency_sources, module)?)?;
    module.add_function(wrap_pyfunction!(library_index, module)?)?;
    module.add_function(wrap_pyfunction!(library_cinema, module)?)?;
    module.add_function(wrap_pyfunction!(library_report, module)?)?;
    module.add_function(wrap_pyfunction!(function_report, module)?)?;
    Ok(())
}
