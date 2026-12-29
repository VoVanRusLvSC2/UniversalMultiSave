//! Project the editor and Recovery data for installed dependency libraries.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::path::PathBuf;
use ums_map::library::{
    self,
    widgets::{self, ByName, Names, Origin, Retirement},
};

#[pyfunction]
fn library_paths(info: &str, roots: Vec<PathBuf>) -> PyResult<Vec<PathBuf>> {
    Ok(library::dependencies(info, &roots)?)
}
#[pyfunction]
fn library_component(root: PathBuf, name: &str) -> PyResult<String> {
    library::read_component(&root, name).map_err(|e| {
        if e.kind() == std::io::ErrorKind::InvalidData {
            PyValueError::new_err(e.to_string())
        } else {
            e.into()
        }
    })
}
#[pyfunction]
fn library_types(
    triggers: &str,
    strings: &str,
    library: &str,
) -> PyResult<(library::Types, library::Records)> {
    library::metadata(triggers, strings, library).map_err(|e| PyValueError::new_err(e.to_string()))
}
#[pyfunction]
fn library_widgets(
    owners: Vec<Origin>,
    registered: Vec<String>,
    invalid: Names,
    destroyed: Names,
) -> ByName {
    widgets::persistent(owners, registered, invalid, destroyed)
}
#[pyfunction]
fn library_retirements(
    owners: Vec<Origin>,
    drops: Vec<Retirement>,
    header: &str,
    body: &str,
    library: &str,
) -> ByName {
    widgets::reasons(owners, drops, header, body, library)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(library_paths, module)?)?;
    module.add_function(wrap_pyfunction!(library_component, module)?)?;
    module.add_function(wrap_pyfunction!(library_types, module)?)?;
    module.add_function(wrap_pyfunction!(library_widgets, module)?)?;
    module.add_function(wrap_pyfunction!(library_retirements, module)?)?;
    Ok(())
}
