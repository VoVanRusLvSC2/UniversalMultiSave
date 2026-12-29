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
use ums_map::library::fields::{self, Evidence, Hooks, Row};
#[pyfunction]
fn library_values(record: Vec<Row>, gui: library::Members) -> bool {
    fields::values(&record, &gui)
}
#[pyfunction]
fn library_mixed(root: &str, record: Vec<Row>, gui: library::Members, hooks: Hooks) -> Vec<String> {
    fields::mixed(root, &record, &gui, &hooks)
}

#[pyfunction]
fn library_plan<'py>(
    py: Python<'py>,
    facts: &Bound<'py, pyo3::types::PyDict>,
) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    macro_rules! field {
        ($name:ident) => {
            facts
                .get_item(stringify!($name))?
                .ok_or_else(|| {
                    PyValueError::new_err(concat!("Missing library evidence ", stringify!($name)))
                })?
                .extract()?
        };
    }
    let input = Evidence {
        library: field!(library),
        provider: field!(provider),
        rows: field!(rows),
        names: field!(names),
        known: field!(known),
        types: field!(types),
        members: field!(members),
        declarations: field!(declarations),
        records: field!(records),
        handlers: field!(handlers),
        callbacks: field!(callbacks),
        durable: field!(durable),
        retired: field!(retired),
        hooks: field!(hooks),
        targets: field!(targets),
        vision: field!(vision),
        private: field!(private),
        blocked_records: field!(blocked_records),
        profiles: field!(profiles),
        project: field!(project),
        header_lines: field!(header_lines),
        clock_sites: field!(clock_sites),
    };
    let plan = py.allow_threads(|| input.plan());
    let result = pyo3::types::PyDict::new(py);
    result.set_item("declarations", plan.declarations)?;
    result.set_item("known", plan.known)?;
    result.set_item("reports", plan.reports)?;
    result.set_item("callbacks", plan.callbacks)?;
    result.set_item("widgets", plan.widgets)?;
    result.set_item("layouts", plan.layouts)?;
    result.set_item("projected", plan.projected)?;
    result.set_item("references", plan.references)?;
    result.set_item("clocks", plan.clocks)?;
    result.set_item("vision", plan.vision)?;
    result.set_item("private", plan.private)?;
    Ok(result)
}
use ums_map::library::{closure, layout};
#[pyfunction]
fn library_descriptors(index: &str) -> PyResult<Vec<layout::Source>> {
    Ok(layout::members(index)?)
}
#[pyfunction]
fn library_layouts(hooks: layout::Hooks, sources: Vec<layout::Source>) -> PyResult<layout::Routes> {
    Ok(layout::routes(hooks, &sources)?)
}
#[pyfunction]
fn library_scripts(
    code: &str,
    roots: Vec<PathBuf>,
    mods: Vec<PathBuf>,
    read: &Bound<'_, PyAny>,
) -> PyResult<Vec<closure::Script>> {
    closure::sources(code, &roots, &mods, |path, name| {
        if path.is_dir() {
            return library::read_component(path, name).map_err(|e| e.to_string());
        }
        read.call1((path, name))
            .and_then(|v| v.extract())
            .map_err(|e| e.to_string())
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn library_passive(sources: Vec<String>, providers: Names) -> PyResult<bool> {
    closure::passive_imports(&sources, &providers).map_err(PyValueError::new_err)
}
#[pyfunction]
fn library_risks(rows: Vec<closure::Function>, callbacks: ByName) -> PyResult<ByName> {
    closure::paths(rows, callbacks).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(library_plan, module)?)?;
    module.add_function(wrap_pyfunction!(library_values, module)?)?;
    module.add_function(wrap_pyfunction!(library_mixed, module)?)?;
    module.add_function(wrap_pyfunction!(library_scripts, module)?)?;
    module.add_function(wrap_pyfunction!(library_risks, module)?)?;
    module.add_function(wrap_pyfunction!(library_passive, module)?)?;
    module.add_function(wrap_pyfunction!(library_layouts, module)?)?;
    module.add_function(wrap_pyfunction!(library_descriptors, module)?)?;
    module.add_function(wrap_pyfunction!(library_paths, module)?)?;
    module.add_function(wrap_pyfunction!(library_component, module)?)?;
    module.add_function(wrap_pyfunction!(library_types, module)?)?;
    module.add_function(wrap_pyfunction!(library_widgets, module)?)?;
    module.add_function(wrap_pyfunction!(library_retirements, module)?)?;
    Ok(())
}
