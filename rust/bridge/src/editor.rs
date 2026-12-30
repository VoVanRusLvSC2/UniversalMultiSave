//! Recovery tree and worker analysis use distinct VM sessions. The editor
//! pass enters each once without calling back into the interpreter per job.
use crate::{
    control_slots::FrameControls,
    effects::Effects,
    entry::EventCatalog,
    inline::HelperIndex,
    planning::FrameSource,
    queries::analysis::RecoveryAnalysis,
    receipts::{compiled, Compiled},
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_map::gui::{
    dispatch::{
        local::{Binding, Project},
        Batch, Environment,
    },
    transaction::Patch,
};
use ums_recovery::analysis::compile::{Features, Frame};

macro_rules! field {
    ($args:ident,$name:literal) => {
        $args
            .get_item($name)?
            .ok_or_else(|| PyValueError::new_err(concat!("Missing editor input ", $name)))?
            .extract()?
    };
}

#[allow(clippy::too_many_arguments)]
fn environment<'a>(
    args: &Bound<'_, PyDict>,
    effects: &'a Effects,
    helpers: &'a HelperIndex,
    events: &'a EventCatalog,
    source: &'a FrameSource,
    original: &'a FrameSource,
    registry: Option<&'a FrameControls>,
    local: &'a str,
    floor: u32,
) -> PyResult<Environment<'a>> {
    let frame = Frame {
        owner: 0,
        name: "",
        body: "",
        source: &source.0,
        effects: &effects.0,
        catalog: &events.0,
        registry: registry.map(|s| &s.0),
        readers: Some(helpers.3.clone()),
        shapes: field!(args, "shapes"),
        controls: Default::default(),
        bind: false,
        staging: true,
        film: field!(args, "film"),
        timed: field!(args, "timed"),
    };
    let features = Features {
        markers: field!(args, "markers"),
        timed: field!(args, "timed_markers"),
        screen_plans: field!(args, "screens"),
        overlays: true,
    };
    let env = Environment {
        frame,
        features,
        original: &original.0,
        local,
        helpers: &helpers.0,
        floor,
        allow_doodads: field!(args, "allow_doodads"),
    };

    Ok(env)
}

type ResultSet = (
    String,
    Vec<Patch>,
    Compiled,
    Vec<String>,
    usize,
    usize,
    Vec<String>,
);

#[pyfunction]
#[allow(clippy::too_many_arguments)]
pub fn compile_editor(
    tree: &RecoveryAnalysis,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    helpers: &HelperIndex,
    events: &EventCatalog,
    source: &FrameSource,
    original: &FrameSource,
    args: &Bound<'_, PyDict>,
) -> PyResult<ResultSet> {
    let py = args.py();
    let code = &source.0.code;
    let startup: PyRef<'_, crate::gui::Startup> = field!(args, "startup");
    let owners = &startup.owners;
    let film = field!(args, "film");
    let links = startup
        .links
        .as_ref()
        .ok_or_else(|| PyValueError::new_err("Local callback plan missing"))?;
    let recursive = links.recursive.clone();
    let batch = tree.with(py, |a| {
        Batch::discover(a, code, owners, &effects.0, &helpers.0, film, recursive)
    })?;
    let includes: Vec<String> = field!(args, "includes");
    let batch = if batch.needs_document() {
        let xml: String = args
            .get_item("document")?
            .ok_or_else(|| PyValueError::new_err("Missing GUI document"))?
            .call0()?
            .extract()?;
        let registry: Option<PyRef<'_, FrameControls>> = field!(args, "registry");
        let local: String = field!(args, "local");
        let env = environment(
            args,
            effects,
            helpers,
            events,
            source,
            original,
            registry.as_deref(),
            &local,
            links.floor,
        )?;
        ast.with(py, |a| batch.compile(a, env, &xml))?
    } else {
        batch
    };
    let (source, edits, out) = tree.with(py, move |a| batch.finish(a, &includes))?;
    let workers = compiled(out.workers, field!(args, "allow_doodads"))?;
    Ok((
        source,
        edits.patches(),
        workers,
        out.blocked,
        out.guarded,
        out.skipped,
        out.notes,
    ))
}

type LocalResult = (Vec<Binding>, Compiled, Vec<(usize, String)>, Vec<String>);

#[pyfunction]
#[allow(clippy::too_many_arguments)]
pub fn compile_local(
    tree: &RecoveryAnalysis,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    helpers: &HelperIndex,
    events: &EventCatalog,
    source: &FrameSource,
    index: &crate::registrations::CallbackIndex,
    args: &Bound<'_, PyDict>,
) -> PyResult<LocalResult> {
    let py = args.py();
    let files: Vec<(String, bool)> = field!(args, "files");
    let paths: Vec<String> = field!(args, "paths");
    let entries = field!(args, "entries");
    let first = field!(args, "first");
    let controls = field!(args, "controls");
    let registry: Option<PyRef<'_, FrameControls>> = field!(args, "registry");
    let env = environment(
        args,
        effects,
        helpers,
        events,
        source,
        source,
        registry.as_deref(),
        "",
        field!(args, "floor"),
    )?;
    let callbacks = tree.with(py, |a| {
        a.local_callbacks(
            &effects.0,
            files.clone(),
            entries,
            &source.0.code,
            helpers.1.iter().cloned().collect(),
        )
    })?;
    let project = Project {
        callbacks: &callbacks,
        index: &index.0,
        paths: &paths,
        files: &files,
        controls: &controls,
    };
    let out = ast.with(py, |a| project.compile(a, env, first))?;
    Ok((
        out.bindings,
        compiled(out.workers, field!(args, "allow_doodads"))?,
        out.updates,
        out.notes,
    ))
}

type Changes = Vec<(usize, String)>;
type LocalDispatch = (
    String,
    Option<Compiled>,
    Changes,
    Vec<ums_map::gui::document::scripts::TextEdit>,
    Vec<Patch>,
    ums_galaxy::frames::publish::Closed,
    Vec<String>,
    bool,
    Vec<String>,
);

#[pyfunction]
#[allow(clippy::too_many_arguments)]
pub fn local_dispatch(
    tree: &RecoveryAnalysis,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    helpers: &HelperIndex,
    events: &EventCatalog,
    source: &FrameSource,
    code: &str,
    args: &Bound<'_, PyDict>,
) -> PyResult<LocalDispatch> {
    let py = args.py();
    let includes = field!(args, "includes");
    let xml: String = field!(args, "xml");
    let scripts = py
        .allow_threads(move || ums_map::gui::document::scripts::Scripts::read(&xml, includes))
        .map_err(PyValueError::new_err)?;
    let mut startup: PyRefMut<'_, crate::gui::Startup> = field!(args, "startup");
    if startup.links.is_some() {
        return Err(PyValueError::new_err("Local callbacks already compiled"));
    }
    let first = startup.first_free()?;
    let waits = field!(args, "waits");
    let controls = field!(args, "controls");
    let closed = field!(args, "closed");
    let registry: Option<PyRef<'_, FrameControls>> = field!(args, "registry");
    let plan = tree.with(py, |a| {
        scripts.sources().discover(
            a,
            &source.0.code,
            code,
            &effects.0,
            helpers.1.iter().cloned().collect(),
            waits,
            first,
        )
    })?;
    let env = environment(
        args,
        effects,
        helpers,
        events,
        source,
        source,
        registry.as_deref(),
        "",
        plan.floor(),
    )?;
    let result = ast.with(py, |a| plan.compile(a, env, &controls))?;
    let out = tree.with(py, |a| result.publish(a, closed))?;
    let workers = if out.workers.is_empty() {
        None
    } else {
        Some(compiled(out.workers, field!(args, "allow_doodads"))?)
    };
    let changes = ast.with(py, |a| {
        scripts.finish(a, out.code, out.includes, out.scripts, out.routes.unstable)
    })?;
    let mut notes = out.routes.notes;
    notes.extend(changes.notes);
    startup.links = Some(out.links);
    Ok((
        changes.code,
        workers,
        changes.files,
        changes.text,
        changes.edits.patches(),
        out.routes.closed,
        out.routes.unsafe_handles,
        changes.observed,
        notes,
    ))
}
