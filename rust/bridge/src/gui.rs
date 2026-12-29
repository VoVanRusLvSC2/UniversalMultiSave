use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::collections::HashSet;
use ums_map::gui;

#[pyfunction]
fn placed_parameters(
    nodes: Vec<gui::placed::Node>,
    pending: Vec<gui::Item>,
) -> PyResult<Vec<gui::placed::Change>> {
    gui::placed::plan(&nodes, pending).map_err(PyValueError::new_err)
}

#[pyfunction]
fn placed_conditions(py: Python<'_>, source: &str) -> PyResult<String> {
    py.allow_threads(|| ums_galaxy::events::conditions::rewrite(source))
        .map_err(PyValueError::new_err)
}

type GuiProjection = (Vec<usize>, usize, Vec<(String, usize)>, Vec<usize>);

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
    Ok((order.triggers, order.after_scripts, bindings, order.actions))
}

#[pyfunction]
fn campaign_includes(
    code: &str,
    local: HashSet<String>,
    used: HashSet<String>,
) -> PyResult<Vec<(String, String)>> {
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

use crate::inline::HelperIndex;
use ums_galaxy::frames::gui as workers;

#[pyfunction]
fn trigger_names(code: &str) -> PyResult<Vec<String>> {
    ums_galaxy::frames::handlers::names(code).map_err(PyValueError::new_err)
}
use gui::actions::{Call, Calls, Definition, Edge};

#[pyfunction]
fn detached_actions(
    py: Python<'_>,
    library: &str,
    roots: Vec<Edge>,
    definitions: Vec<Definition>,
) -> Vec<usize> {
    py.allow_threads(|| gui::actions::detached(library, &roots, &definitions))
}

#[pyclass(frozen)]
struct GuiCalls(Calls);

#[pymethods]
impl GuiCalls {
    #[new]
    fn new(rows: Vec<Call>) -> Self {
        Self(Calls::new(rows))
    }
    fn delayed(&self, events: Vec<String>, actions: Vec<String>) -> bool {
        self.0.delayed(&events, &actions)
    }
    fn direct(&self, ids: Vec<String>) -> usize {
        self.0.direct(&ids)
    }
    fn guarded(
        &self,
        roots: Vec<String>,
        shared: HashSet<String>,
        body: &str,
    ) -> PyResult<Vec<(usize, workers::Edit)>> {
        let indices = self
            .0
            .waits(&roots, &shared)
            .map_err(PyValueError::new_err)?;
        if indices.is_empty() {
            return Ok(vec![]);
        }
        let edits = workers::guarded(body, indices.len()).map_err(PyValueError::new_err)?;
        if indices.len() != edits.len() {
            return Ok(vec![]);
        }
        Ok(indices.into_iter().zip(edits).collect())
    }
}
#[pyfunction]
fn library_delays(source: &str, prefixes: Vec<String>) -> PyResult<Vec<workers::Library>> {
    workers::libraries(source, &prefixes).map_err(PyValueError::new_err)
}
#[pyfunction]
fn standalone_actions(
    source: &str,
    nodes: Vec<(usize, usize)>,
    helpers: &HelperIndex,
) -> PyResult<Vec<workers::Action>> {
    workers::actions(source, &nodes, &helpers.0).map_err(PyValueError::new_err)
}
#[pyfunction]
fn bind_action(owner: u32, worker: &str, signature: &str, args: &str) -> (String, String, String) {
    workers::bind_action(owner, worker, signature, args)
}
#[pyfunction]
#[pyo3(signature=(owner,name,args,sites,worker))]
fn extra_entry(
    owner: u32,
    name: &str,
    args: Option<&str>,
    sites: usize,
    worker: &str,
) -> (Vec<String>, String, Vec<String>) {
    workers::extra(owner, name, args, sites, worker)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(trigger_names, module)?)?;
    module.add_class::<GuiCalls>()?;
    module.add_function(wrap_pyfunction!(detached_actions, module)?)?;
    module.add_function(wrap_pyfunction!(library_delays, module)?)?;
    module.add_function(wrap_pyfunction!(standalone_actions, module)?)?;
    module.add_function(wrap_pyfunction!(bind_action, module)?)?;
    module.add_function(wrap_pyfunction!(extra_entry, module)?)?;
    module.add_function(wrap_pyfunction!(project_references, module)?)?;
    module.add_function(wrap_pyfunction!(reference_definition, module)?)?;
    module.add_function(wrap_pyfunction!(external_libraries, module)?)?;
    module.add("FIELD_TYPES", codecs::TYPES.to_vec())?;
    module.add("FIELD_LIVE", codecs::LIVE.to_vec())?;
    module.add("FIELD_LIMITS", codecs::PARTIAL.to_vec())?;
    module.add("FIELD_UI", codecs::UI.to_vec())?;
    module.add_function(wrap_pyfunction!(widget_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(guard_dialogs, module)?)?;
    module.add_function(wrap_pyfunction!(placed_parameters, module)?)?;
    module.add_function(wrap_pyfunction!(placed_conditions, module)?)?;
    module.add_function(wrap_pyfunction!(gui_tree, module)?)?;
    module.add_function(wrap_pyfunction!(campaign_includes, module)?)?;
    Ok(())
}
