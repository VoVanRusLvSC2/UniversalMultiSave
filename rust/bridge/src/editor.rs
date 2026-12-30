//! Recovery tree and worker analysis use distinct VM sessions. The editor
//! pass enters each once without calling back into the interpreter per job.
use crate::{
    control_slots::FrameControls,
    effects::Effects,
    entry::EventCatalog,
    inline::HelperIndex,
    planning::{finished, Finished, FrameSource},
    queries::analysis::RecoveryAnalysis,
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::frames::editor::Candidates;
use ums_map::gui::{
    dispatch::{Batch, Environment},
    transaction::Patch,
};
use ums_recovery::analysis::compile::{Features, Frame};

type ResultSet = (
    String,
    Vec<Patch>,
    Vec<(u32, String, Option<String>, Finished)>,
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
    macro_rules! field {
        ($name:literal) => {
            args.get_item($name)?
                .ok_or_else(|| PyValueError::new_err(concat!("Missing editor input ", $name)))?
                .extract()?
        };
    }
    let py = args.py();
    let code = &source.0.code;
    let names: Vec<String> = field!("names");
    let identifiers = field!("identifiers");
    let film = field!("film");
    let candidates = py
        .allow_threads(|| Candidates::scan(&effects.0, code, &names, identifiers, &helpers.0))
        .map_err(PyValueError::new_err)?;
    let spans = if candidates.needs_tree() {
        tree.with(py, |a| a.editor_preambles(code))?
    } else {
        vec![]
    };
    let (jobs, libraries) = py
        .allow_threads(|| candidates.jobs(film, spans))
        .map_err(PyValueError::new_err)?;
    let mut recursive = field!("recursive");
    let includes: Vec<String> = field!("includes");
    let batch = if jobs.is_empty() {
        Batch::new(None, &names).map_err(PyValueError::new_err)?
    } else {
        let xml: String = args
            .get_item("document")?
            .ok_or_else(|| PyValueError::new_err("Missing GUI document"))?
            .call0()?
            .extract()?;
        let mut batch = py
            .allow_threads(|| Batch::new(Some(&xml), &names))
            .map_err(PyValueError::new_err)?;
        drop(xml);
        let registry: Option<PyRef<'_, FrameControls>> = field!("registry");
        let frame = Frame {
            owner: 0,
            name: "",
            body: "",
            source: &source.0,
            effects: &effects.0,
            catalog: &events.0,
            registry: registry.as_ref().map(|s| &s.0),
            readers: Some(helpers.3.clone()),
            shapes: field!("shapes"),
            controls: Default::default(),
            bind: false,
            staging: true,
            film,
            timed: field!("timed"),
        };
        let features = Features {
            markers: field!("markers"),
            timed: field!("timed_markers"),
            screen_plans: field!("screens"),
            overlays: true,
        };
        let local: String = field!("local");
        let env = Environment {
            frame,
            features,
            original: &original.0,
            local: &local,
            helpers: &helpers.0,
            floor: field!("floor"),
            allow_doodads: field!("allow_doodads"),
        };
        ast.with(py, |a| batch.compile(a, env, jobs, &mut recursive))?;
        batch
    };
    let (source, edits, out) = tree.with(py, move |a| {
        batch.finish(a, code, &includes, recursive, libraries)
    })?;
    let workers = out
        .workers
        .into_iter()
        .map(|(slot, name, pre, worker)| (slot, name, pre, finished(worker)))
        .collect();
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
