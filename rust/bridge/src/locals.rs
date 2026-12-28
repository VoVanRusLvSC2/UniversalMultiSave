//! Temporary projections of native worker storage into the legacy emitter.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashSet;
use ums_galaxy::{
    frames::allocation::{self, Active, Counts, Lines},
    liveness::{
        locals::{self, Handles, Pair},
        Live,
    },
};

#[pyfunction]
fn array_indices(shape: &str) -> PyResult<Vec<String>> {
    locals::indices(shape).map_err(PyValueError::new_err)
}

type LocalRows = (Vec<String>, Vec<Pair>, Vec<String>, Vec<Pair>, Vec<String>);
type Names = HashSet<String>;

#[pyfunction]
fn wait_locals(
    py: Python<'_>,
    pre: &str,
    actions: &str,
    reset: bool,
    handles: (Names, Names, Names, Names),
) -> PyResult<LocalRows> {
    let (models, timers, sounds, borrowed) = handles;
    let input = Handles {
        models,
        timers,
        sounds,
        borrowed,
        reset,
    };
    let plan = py
        .allow_threads(|| locals::plan(pre, actions, &input))
        .map_err(PyValueError::new_err)?;
    Ok((
        plan.declarations,
        plan.variables,
        plan.resets,
        plan.scalars,
        plan.audiences,
    ))
}

#[pyfunction]
fn shared_slots(
    py: Python<'_>,
    fields: Vec<Pair>,
    counts: Counts,
    actions: &str,
    lines: Lines,
    count: usize,
    required: Live,
) -> Option<(Vec<Pair>, Counts, Active)> {
    py.allow_threads(|| allocation::share(&fields, &counts, actions, &lines, count, &required))
        .map(|a| (a.fields, a.counts, a.active))
}
#[pyfunction]
fn cell_aliases(source: &str, fields: Vec<Pair>) -> Vec<Pair> {
    allocation::aliases(source, &fields)
}
#[pyfunction]
fn refine_cells(
    py: Python<'_>,
    analysis: &str,
    roots: Vec<String>,
    cells: Vec<Pair>,
    lines: Lines,
    mut live: Live,
    required: Live,
) -> Live {
    py.allow_threads(|| allocation::refine(analysis, &roots, &cells, &lines, &mut live, &required));
    live
}
use ums_galaxy::frames::{
    bind,
    continuation::emit::Worker,
    resume::{self, Input, Replay},
};
#[pyfunction]
fn worker_layout(
    actions: &str,
    data: Vec<Pair>,
    geometry: std::collections::HashMap<String, String>,
    controls: Names,
    handles: Names,
) -> PyResult<(Vec<Pair>, Counts)> {
    bind::layout(actions, data, &geometry, &controls, &handles).map_err(PyValueError::new_err)
}

#[pyfunction]
fn worker_code(py: Python<'_>, fields: &Bound<'_, pyo3::types::PyDict>) -> PyResult<String> {
    macro_rules! field {
        ($name:literal) => {
            fields
                .get_item($name)?
                .ok_or_else(|| PyValueError::new_err(concat!("Missing worker property ", $name)))?
                .extract()?
        };
    }
    let input = Input {
        worker: Worker {
            owner: field!("owner"),
            trigger: field!("trigger"),
            fields: field!("fields"),
            active: field!("active"),
            live: field!("live"),
            handoffs: field!("handoffs"),
            claims: field!("claims"),
        },
        replay: Replay {
            parent: field!("parent"),
            screen: field!("screen"),
            marker: field!("marker"),
            profile: field!("profile"),
            skip: field!("skip"),
            flags: field!("flags"),
            reset: field!("reset"),
            group: field!("group"),
            actors: field!("actors"),
            models: field!("models"),
            motion: field!("motion"),
            panel: field!("panel"),
            image: field!("image"),
        },
        rows: field!("rows"),
        counts: field!("counts"),
        movies: field!("movies"),
        profiles: field!("profiles"),
        declarations: field!("declarations"),
        initial: field!("initial"),
        events: field!("events"),
        actions: field!("actions"),
        bookmark: field!("bookmark"),
    };
    py.allow_threads(|| resume::compile(input))
        .map_err(PyValueError::new_err)
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("MAX_WORKER_BYTES", resume::MAX_WORKER_BYTES)?;
    module.add_function(wrap_pyfunction!(worker_layout, module)?)?;
    module.add_function(wrap_pyfunction!(worker_code, module)?)?;
    module.add_function(wrap_pyfunction!(array_indices, module)?)?;
    module.add_function(wrap_pyfunction!(wait_locals, module)?)?;
    module.add_function(wrap_pyfunction!(shared_slots, module)?)?;
    module.add_function(wrap_pyfunction!(cell_aliases, module)?)?;
    module.add_function(wrap_pyfunction!(refine_cells, module)?)?;
    Ok(())
}
