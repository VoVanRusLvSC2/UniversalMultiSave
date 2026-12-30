//! Recovery tree and worker analysis use distinct VM sessions. The editor
//! pass enters each once without calling back into the interpreter per job.
use crate::{
    control_slots::FrameControls,
    effects::Effects,
    entry::EventCatalog,
    inline::HelperIndex,
    planning::FrameSource,
    queries::analysis::RecoveryAnalysis,
    receipts::{export, Output},
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_map::gui::{
    dispatch::{
        local::{Binding, Project},
        Environment,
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

type LocalResult = (Vec<Binding>, Output, Vec<(usize, String)>, Vec<String>);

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
        export(out.workers, field!(args, "allow_doodads"))?,
        out.updates,
        out.notes,
    ))
}

type ExpandedResult = (
    String,
    String,
    Vec<(Vec<Patch>, Vec<ums_map::gui::document::scripts::TextEdit>)>,
    Vec<(usize, String)>,
    ums_galaxy::frames::publish::Closed,
    Vec<String>,
    Option<String>,
    ums_galaxy::frames::publish::Sites,
    Vec<(String, u32)>,
    crate::receipts::Receipts,
);

#[pyfunction]
pub fn expand_handlers(
    tree: &RecoveryAnalysis,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    events: &EventCatalog,
    args: &Bound<'_, PyDict>,
) -> PyResult<ExpandedResult> {
    use ums_map::gui::expanded::{Compiler, Options, Project};
    let project = Project {
        xml: field!(args, "xml"),
        code: field!(args, "code"),
        files: field!(args, "includes"),
        local: field!(args, "local"),
    };
    let registry: Option<PyRef<'_, FrameControls>> = field!(args, "registry");
    let dependencies = args
        .get_item("dependencies")?
        .ok_or_else(|| PyValueError::new_err("Missing region readers"))?;
    let anchors = args
        .get_item("startup_regions")?
        .ok_or_else(|| PyValueError::new_err("Missing region anchors"))?;
    let legacy: std::collections::BTreeMap<String, ums_map::library::lower::Candidate> =
        field!(args, "libraries");
    let options = Options {
        records_checked: field!(args, "records_checked"),
        helpers: field!(args, "helpers"),
        dependencies: crate::transfer::readers::definitions_from(&dependencies)?,
        registry: registry.as_deref().map(|s| &s.0),
        controls: field!(args, "controls"),
        shapes: field!(args, "shapes"),
        waits: field!(args, "waits"),
        timed: field!(args, "timed"),
        markers: field!(args, "markers"),
        regions: field!(args, "regions"),
        startup_regions: anchors
            .try_iter()?
            .map(|r| {
                let r = r?;
                Ok((r.get_item(0)?.extract()?, r.get_item(1)?.str()?.extract()?))
            })
            .collect::<PyResult<_>>()?,
        doodads: field!(args, "doodads"),
        film: field!(args, "film"),
        screens: field!(args, "screens"),
        closed: field!(args, "closed"),
        claims: field!(args, "claims"),
        libraries: legacy
            .into_iter()
            .map(|(h, c)| (h, ums_map::library::lower::Target::Dispatch(c)))
            .collect(),
        callbacks: field!(args, "callbacks"),
    };
    let compiler = Compiler {
        effects: &effects.0,
        events: &events.0,
        options,
    };
    let mut out = tree.paired(ast, args.py(), move |tree, ast| {
        compiler.compile(tree, ast, project)
    })?;
    let frames = out.runtime.frames;
    out.notes.extend(frames.notes);
    Ok((
        out.code,
        frames.script,
        out.edits,
        out.files,
        out.routes,
        out.notes,
        frames.screen,
        frames.sites,
        out.runtime.owners,
        crate::receipts::Receipts(out.receipts),
    ))
}
