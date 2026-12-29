use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::collections::HashSet;
use ums_map::gui;

#[pyfunction]
fn placed_groups(
    nodes: Vec<gui::placed::Node>,
    roots: Vec<Vec<gui::Item>>,
    wrappers: HashSet<String>,
) -> PyResult<Vec<Vec<gui::placed::Change>>> {
    gui::placed::groups(&nodes, roots, wrappers).map_err(PyValueError::new_err)
}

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

#[pyfunction]
fn gui_binding_slot(
    items: Vec<gui::Item>,
    definitions: Vec<gui::Definition>,
    required: HashSet<String>,
    scripts: Vec<gui::Item>,
    watcher: &str,
) -> PyResult<usize> {
    gui::binding::position(&items, &definitions, required, scripts, watcher)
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
struct GuiCalls(gui::guards::Guards);

#[pymethods]
impl GuiCalls {
    #[new]
    fn new(rows: Vec<Call>, uses: Vec<String>) -> Self {
        Self(gui::guards::Guards::new(rows, uses))
    }
    fn guarded(&self, roots: Vec<String>, body: &str) -> PyResult<gui::guards::Edits> {
        self.0.apply(&roots, body).map_err(PyValueError::new_err)
    }
}

#[pyfunction]
fn verify_editor_dispatch(py: Python<'_>, source: &str, xml: &str) -> PyResult<(usize, usize)> {
    py.allow_threads(|| gui::readback::verify(source, xml))
        .map_err(PyValueError::new_err)
}

use gui::workers::{Action, Binding, Editor, Inputs, Library, Trigger, Worker};
use pyo3::types::PyDict;

type ExtraPlan = (String, Vec<(usize, usize)>, Vec<Binding>, Vec<Worker>);
type LibraryRow = (String, Vec<Trigger>, Vec<Call>);

#[pyfunction]
fn compile_extras(
    ast: &crate::queries::analysis::RecoveryAnalysis,
    engine: &crate::effects::Effects,
    catalog: &crate::entry::EventCatalog,
    helpers: &HelperIndex,
    code: String,
    owner: u32,
    args: &Bound<'_, PyDict>,
) -> PyResult<ExtraPlan> {
    macro_rules! field {
        ($name:literal) => {
            args.get_item($name)?
                .ok_or_else(|| PyValueError::new_err(concat!("Missing editor input ", $name)))?
                .extract()?
        };
    }
    let libs: Vec<LibraryRow> = field!("libraries");
    let actions: Vec<Action> = field!("actions");
    let editor = Editor {
        libraries: libs
            .into_iter()
            .map(|(id, triggers, calls)| Library {
                id,
                triggers,
                calls: Calls::new(calls),
            })
            .collect(),
        actions,
        calls: Calls::new(field!("calls")),
        ids: field!("ids"),
    };
    let input = Inputs {
        effects: &engine.0,
        catalog: &catalog.0,
        helpers: &helpers.0,
        readers: &helpers.3,
        shapes: field!("shapes"),
        timed: field!("timed"),
    };
    let plan = ast.with(args.py(), move |a| editor.plan(a, input, code, owner))?;
    Ok((plan.source, plan.detached, plan.bindings, plan.workers))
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
    module.add_function(wrap_pyfunction!(verify_editor_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(detached_actions, module)?)?;
    module.add_function(wrap_pyfunction!(compile_extras, module)?)?;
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
    module.add_function(wrap_pyfunction!(placed_groups, module)?)?;
    module.add_function(wrap_pyfunction!(placed_parameters, module)?)?;
    module.add_function(wrap_pyfunction!(placed_conditions, module)?)?;
    module.add_function(wrap_pyfunction!(gui_binding_slot, module)?)?;
    module.add_function(wrap_pyfunction!(gui_tree, module)?)?;
    module.add_function(wrap_pyfunction!(campaign_includes, module)?)?;
    Ok(())
}
