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
use ums_galaxy::frames::{bind, resume};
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

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("MAX_WORKER_BYTES", resume::MAX_WORKER_BYTES)?;
    module.add_function(wrap_pyfunction!(worker_layout, module)?)?;
    module.add_function(wrap_pyfunction!(array_indices, module)?)?;
    module.add_function(wrap_pyfunction!(wait_locals, module)?)?;
    module.add_function(wrap_pyfunction!(shared_slots, module)?)?;
    module.add_function(wrap_pyfunction!(cell_aliases, module)?)?;
    module.add_function(wrap_pyfunction!(refine_cells, module)?)?;
    Ok(())
}
