//! Project the editor and Recovery data for installed dependency libraries.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::types::{PyDict, PyTuple};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::path::PathBuf;
use ums_map::library::{
    self,
    widgets::{self, ByName, Names, Origin, Retirement},
};
use ums_map::library::{provider::Provider, reader::Reader};
use ums_recovery::analysis::imports::Targets;

#[pyfunction]
fn library_paths(info: &str, roots: Vec<PathBuf>) -> PyResult<Vec<PathBuf>> {
    Ok(library::dependencies(info, &roots)?)
}
#[pyfunction]
fn library_component(
    py: Python<'_>,
    root: PathBuf,
    name: &str,
    adapter: PathBuf,
) -> PyResult<String> {
    Ok(py.allow_threads(|| Reader { adapter: &adapter }.member(&root, name))?)
}
#[pyfunction]
fn library_types(
    py: Python<'_>,
    root: PathBuf,
    library: &str,
    adapter: PathBuf,
) -> PyResult<(library::Types, library::Records)> {
    Ok(py.allow_threads(|| Reader { adapter: &adapter }.types(&root, library))?)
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

macro_rules! field {
    ($facts:ident, $name:ident) => {
        $facts
            .get_item(stringify!($name))?
            .ok_or_else(|| {
                PyValueError::new_err(concat!("Missing library evidence ", stringify!($name)))
            })?
            .extract()?
    };
}
use ums_map::library::lower;
type Lowered = (
    Vec<lower::Caller>,
    Vec<ums_map::gui::receipts::Row>,
    Vec<(String, u32)>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
);
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn lower_libraries(
    tree: &RecoveryAnalysis,
    ast: &RecoveryAnalysis,
    effects: &crate::effects::Effects,
    events: &crate::entry::EventCatalog,
    source: &crate::planning::FrameSource,
    code: &str,
    workers: Vec<lower::Caller>,
    first: u32,
    plans: lower::Candidates,
    timed: ums_galaxy::frames::models::Timed,
    py: Python<'_>,
) -> PyResult<Lowered> {
    let proof = tree.with(py, |a| lower::Plan::discover(a, code, &workers, &plans))?;
    let compiler = lower::Compiler {
        source: &source.0,
        effects: &effects.0,
        events: &events.0,
        timed,
    };
    let out = ast.with(py, move |a| {
        compiler.lower(a, &workers, first, plans, proof)
    })?;
    Ok((
        out.edits,
        out.workers,
        out.owners,
        out.declarations,
        out.install,
        out.callbacks,
        out.notes,
    ))
}
#[pyfunction]
fn library_dispatch(
    source: &str,
    rows: Vec<loops::Call>,
    handle: &str,
) -> PyResult<Vec<loops::Dispatch>> {
    loops::dispatch(source, &rows, handle).map_err(PyValueError::new_err)
}
#[pyfunction]
fn library_candidates(
    library: &str,
    source: &str,
    facts: &Bound<'_, pyo3::types::PyDict>,
) -> PyResult<(loops::Sites, loops::Clocks)> {
    let input = loops::Evidence {
        callbacks: field!(facts, callbacks),
        creation: field!(facts, creation),
        functions: field!(facts, functions),
        effects: field!(facts, effects),
        local: field!(facts, local),
        natives: field!(facts, natives),
        calls: field!(facts, calls),
        callers: field!(facts, callers),
    };
    loops::candidates(library, source, input).map_err(PyValueError::new_err)
}
#[pyfunction]
fn library_bindings(
    readers: loops::Clocks,
    observed: loops::Observed,
) -> std::collections::BTreeMap<String, Vec<String>> {
    loops::bindings(readers, observed)
}

fn export_targets(py: Python<'_>, targets: Targets) -> PyResult<Bound<'_, PyDict>> {
    let result = PyDict::new(py);
    for (name, ids) in targets.areas {
        result.set_item(name, PyTuple::new(py, ids)?)?;
    }
    for (name, ids) in targets.triggers {
        result.set_item(name, PyTuple::new(py, ids)?)?;
    }
    Ok(result)
}

#[pyfunction]
fn library_references<'py>(
    py: Python<'py>,
    ast: &RecoveryAnalysis,
    code: &str,
    names: ByName,
    folder: PathBuf,
) -> PyResult<Bound<'py, PyDict>> {
    let targets = ast.with(py, |a| {
        a.reference_targets(code, &names, &ums_map::anchors::placed_regions(&folder).ids)
    })?;
    export_targets(py, targets)
}

#[pyfunction]
fn library_plan<'py>(
    py: Python<'py>,
    ast: &RecoveryAnalysis,
    folder: PathBuf,
    sources: [Bound<'py, pyo3::types::PyString>; 3],
    features: (bool, bool, bool, bool),
    facts: &Bound<'py, pyo3::types::PyDict>,
) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    let input = Evidence {
        library: field!(facts, library),
        provider: field!(facts, provider),
        rows: field!(facts, rows),
        names: field!(facts, names),
        known: field!(facts, known),
        types: field!(facts, types),
        members: field!(facts, members),
        declarations: field!(facts, declarations),
        records: field!(facts, records),
        durable: field!(facts, durable),
        retired: field!(facts, retired),
        hooks: field!(facts, hooks),
        blocked_records: field!(facts, blocked_records),
        profiles: field!(facts, profiles),
        project: field!(facts, project),
        header_lines: field!(facts, header_lines),
        clock_sites: field!(facts, clock_sites),
        ..Default::default()
    };
    let [script, body, code] = sources;
    let (references, vision, private, timed) = features;
    let provider = Provider {
        folder: &folder,
        script: script.to_str()?,
        body: body.to_str()?,
        code: code.to_str()?,
        references,
        vision,
        private,
        timed,
    };
    let resolved = ast.with(py, move |a| provider.resolve(a, input))?;
    let plan = resolved.plan;
    let result = PyDict::new(py);
    result.set_item("targets", export_targets(py, resolved.targets)?)?;
    result.set_item("regions", resolved.regions)?;
    result.set_item("helpers", resolved.helpers)?;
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
use ums_map::library::{closure, layout, loops};
#[pyfunction]
fn external_layouts(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    adapter: PathBuf,
    roots: Vec<PathBuf>,
    hooks: layout::Hooks,
    code: String,
    providers: layout::Sources,
) -> PyResult<layout::Verified> {
    ast.with(py, move |a| {
        layout::external(
            a,
            &Reader { adapter: &adapter },
            &roots,
            hooks,
            code,
            providers,
        )
    })
}
#[pyfunction]
fn library_layouts(hooks: layout::Hooks, sources: Vec<layout::Source>) -> PyResult<layout::Routes> {
    Ok(layout::routes(hooks, &sources)?)
}
#[pyfunction]
fn library_scripts(
    py: Python<'_>,
    code: &str,
    roots: Vec<PathBuf>,
    mods: Vec<PathBuf>,
    adapter: PathBuf,
) -> PyResult<Vec<closure::Script>> {
    py.allow_threads(|| Reader { adapter: &adapter }.scripts(code, &roots, &mods))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn library_passive(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    sources: Vec<String>,
    candidates: layout::Candidates,
) -> PyResult<std::collections::BTreeMap<String, (String, String)>> {
    ast.with(py, move |a| a.isolated_layouts(&sources, candidates))
}
use ums_map::library::bindings;
type Registry = (Vec<bindings::Handler>, ByName, ByName, Vec<String>);
#[pyfunction]
fn library_registry(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &crate::effects::Effects,
    files: Vec<closure::Script>,
    code: &str,
    callbacks: ByName,
    options: (bindings::Aliases, bool, bool),
) -> PyResult<Registry> {
    let (aliases, modes, waits) = options;
    let request = bindings::Request {
        callbacks,
        aliases,
        modes,
        waits,
    };
    let plan = ast.with(py, move |a| {
        bindings::resolve(a, &effects.0, &files, code, request)
    })?;
    Ok((plan.handlers, plan.modes, plan.risks, plan.reports))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(lower_libraries, module)?)?;
    module.add_function(wrap_pyfunction!(library_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(library_candidates, module)?)?;
    module.add_function(wrap_pyfunction!(library_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(library_plan, module)?)?;
    module.add_function(wrap_pyfunction!(library_references, module)?)?;

    module.add_function(wrap_pyfunction!(library_values, module)?)?;
    module.add_function(wrap_pyfunction!(library_mixed, module)?)?;
    module.add_function(wrap_pyfunction!(library_scripts, module)?)?;
    module.add_function(wrap_pyfunction!(library_registry, module)?)?;
    module.add_function(wrap_pyfunction!(library_passive, module)?)?;
    module.add_function(wrap_pyfunction!(library_layouts, module)?)?;
    module.add_function(wrap_pyfunction!(external_layouts, module)?)?;
    module.add_function(wrap_pyfunction!(library_paths, module)?)?;
    module.add_function(wrap_pyfunction!(library_component, module)?)?;
    module.add_function(wrap_pyfunction!(library_types, module)?)?;
    module.add_function(wrap_pyfunction!(library_widgets, module)?)?;
    module.add_function(wrap_pyfunction!(library_retirements, module)?)?;
    Ok(())
}
