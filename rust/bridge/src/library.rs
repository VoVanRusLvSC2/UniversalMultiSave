//! Project the editor and Recovery data for installed dependency libraries.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::types::{PyDict, PyList, PyTuple};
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
    plans: std::collections::BTreeMap<String, lower::Candidate>,
    timed: ums_galaxy::frames::models::Timed,
    py: Python<'_>,
) -> PyResult<Lowered> {
    let plans = plans
        .into_iter()
        .map(|(h, c)| (h, lower::Target::Dispatch(c)))
        .collect();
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
#[allow(clippy::too_many_arguments)]
fn library_candidates(
    py: Python<'_>,
    tree: &RecoveryAnalysis,
    ast: &RecoveryAnalysis,
    engine: &crate::effects::Effects,
    library: String,
    source: &str,
    handlers: Vec<bindings::Handler>,
    callbacks: ByName,
    risks: ByName,
) -> PyResult<loops::Eligible> {
    let selected = loops::select(&handlers, &callbacks, &risks);
    if selected.is_empty() {
        return Ok(Default::default());
    }
    let pending = tree.with(py, |a| {
        loops::Pending::discover(a, &engine.0, &library, source, selected)
    })?;
    ast.with(py, move |a| pending.resolve(a, library, source))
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
    let mut input = Evidence {
        library: field!(facts, library),
        provider: field!(facts, provider),
        rows: field!(facts, rows),
        names: field!(facts, names),
        known: field!(facts, known),
        types: field!(facts, types),
        members: field!(facts, members),
        profiles: field!(facts, profiles),
        project: field!(facts, project),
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
    let widgets: bool = field!(facts, widgets);
    let layouts: bool = field!(facts, layouts);
    let header = provider
        .script
        .strip_suffix(provider.body)
        .and_then(|s| s.strip_suffix('\n'))
        .ok_or_else(|| PyValueError::new_err("Library body does not match the assembled source"))?;
    let (resolved, recipes, clocks) = ast.with(py, move |a| {
        let recipes =
            library::projection::project(a, &provider, header, &mut input, widgets, layouts)?;
        let clocks = input.clock_sites.clone();
        Ok((provider.resolve(a, input)?, recipes, clocks))
    })?;
    let plan = resolved.plan;
    let result = PyDict::new(py);
    // UMS12 fingerprints the original Recovery arrays as lists. PyO3's
    // automatic tuple conversion would invalidate compatible checkpoints.
    let layouts = PyDict::new(py);
    for (field, rows) in recipes {
        let routes = PyList::empty(py);
        for (indices, kind, layout) in rows {
            let route = PyList::empty(py);
            route.append(indices)?;
            route.append(kind)?;
            route.append(layout)?;
            routes.append(route)?;
        }
        layouts.set_item(field, routes)?;
    }
    result.set_item("recipes", layouts)?;
    result.set_item("clock_sites", clocks)?;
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
use ums_map::library::{layout, loops};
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
fn library_passive(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    sources: Vec<String>,
    candidates: layout::Candidates,
) -> PyResult<std::collections::BTreeMap<String, (String, String)>> {
    ast.with(py, move |a| a.isolated_layouts(&sources, candidates))
}
use ums_map::library::bindings;
type Registry = (
    Vec<bindings::Handler>,
    ByName,
    ByName,
    Vec<String>,
    loops::Eligible,
);
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn library_registry(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &crate::effects::Effects,
    locations: (Vec<PathBuf>, Vec<PathBuf>, PathBuf),
    code: &str,
    callbacks: ByName,
    options: (bindings::Aliases, bool, bool, bool),
) -> PyResult<Registry> {
    let (aliases, modes, waits, include_loops) = options;
    let request = bindings::Request {
        callbacks,
        aliases,
        modes,
        waits,
    };
    let (roots, mods, adapter) = locations;
    let (plan, loops) = ast.with(py, move |a| {
        let dependencies = bindings::Dependencies {
            adapter: &adapter,
            roots: &roots,
            mods: &mods,
        };
        bindings::registry(a, &effects.0, code, dependencies, request, include_loops)
    })?;
    Ok((plan.handlers, plan.modes, plan.risks, plan.reports, loops))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(lower_libraries, module)?)?;
    module.add_function(wrap_pyfunction!(library_candidates, module)?)?;
    module.add_function(wrap_pyfunction!(library_plan, module)?)?;
    module.add_function(wrap_pyfunction!(library_references, module)?)?;

    module.add_function(wrap_pyfunction!(library_values, module)?)?;
    module.add_function(wrap_pyfunction!(library_mixed, module)?)?;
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
