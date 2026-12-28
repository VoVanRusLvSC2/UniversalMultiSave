use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::collections::{BTreeMap, HashSet};
use ums_map::gui;

type GuiProjection = (Vec<usize>, usize, Vec<(String, usize)>);

#[pyfunction]
fn gui_tree(
    items: Vec<gui::Item>,
    enabled: bool,
    definitions: Vec<gui::Definition>,
    scripts: HashSet<String>,
    names: Vec<String>,
    prefix: &str,
) -> PyResult<GuiProjection> {
    let order =
        gui::walk(&items, enabled, &definitions, &scripts).map_err(PyValueError::new_err)?;
    let bindings = if names.is_empty() {
        vec![]
    } else {
        gui::bindings(&order.triggers, &definitions, &names, prefix)
    };
    Ok((order.triggers, order.after_scripts, bindings))
}

#[pyfunction]
fn campaign_includes(
    code: &str,
    local: HashSet<String>,
    used: HashSet<String>,
) -> PyResult<BTreeMap<String, String>> {
    ums_galaxy::libraries::campaign(code, &local, &used).map_err(PyValueError::new_err)
}

use ums_galaxy::{codecs, widgets};

type CreationSites = (usize, Vec<widgets::Factory>, Vec<String>, Vec<usize>);
#[pyfunction]
fn widget_bindings(sites: Vec<CreationSites>) -> (widgets::Bindings, widgets::Guards) {
    let mut proof = widgets::Lifetimes::default();
    for (file, made, unsafe_paths, late) in sites {
        proof.add(file, made, unsafe_paths, late);
    }
    proof.resolve()
}

#[pyfunction]
fn guard_dialogs(source: &str, offsets: Vec<usize>, marker: &str) -> PyResult<String> {
    widgets::guard(source, offsets, marker).map_err(PyValueError::new_err)
}

use std::path::PathBuf;
use ums_map::references;

#[pyfunction]
fn project_references(
    py: Python<'_>,
    literals: Vec<references::Literal>,
    folder: Option<PathBuf>,
) -> (Vec<String>, Vec<i32>) {
    py.allow_threads(|| references::resolve(folder.as_deref(), literals))
}

#[pyfunction]
fn reference_definition(template: &str, kind: &str, keys: Vec<String>) -> PyResult<String> {
    references::definition(template, kind, &keys).map_err(PyValueError::new_err)
}

#[pyfunction]
fn external_libraries(py: Python<'_>, code: &str) -> PyResult<(Vec<String>, HashSet<String>)> {
    py.allow_threads(|| ums_galaxy::libraries::external(code))
        .map_err(PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(project_references, module)?)?;
    module.add_function(wrap_pyfunction!(reference_definition, module)?)?;
    module.add_function(wrap_pyfunction!(external_libraries, module)?)?;
    module.add("FIELD_TYPES", codecs::TYPES.to_vec())?;
    module.add("FIELD_LIVE", codecs::LIVE.to_vec())?;
    module.add("FIELD_LIMITS", codecs::PARTIAL.to_vec())?;
    module.add("FIELD_UI", codecs::UI.to_vec())?;
    module.add_function(wrap_pyfunction!(widget_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(guard_dialogs, module)?)?;
    module.add_function(wrap_pyfunction!(gui_tree, module)?)?;
    module.add_function(wrap_pyfunction!(campaign_includes, module)?)?;
    Ok(())
}
