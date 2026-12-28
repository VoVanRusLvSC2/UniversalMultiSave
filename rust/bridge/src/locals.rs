//! Temporary projections of native worker storage into the legacy emitter.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashSet;
use ums_galaxy::{
    frames::allocation::{self, Active, Counts, Lines, Stores},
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
use ums_galaxy::frames::continuation::{
    emit::{self, Handoffs, Worker},
    Row,
};
type Controls = (Handoffs, Vec<(usize, String)>);
type Storage = (Vec<Pair>, Active, Live);
#[pyclass]
struct FrameStores(Stores);

#[pymethods]
impl FrameStores {
    #[new]
    fn new(owner: u32, counts: Counts, steps: usize) -> Self {
        Self(Stores::new(owner, &counts, steps))
    }
    #[getter]
    fn helpers(&self) -> Vec<String> {
        self.0.helpers.clone()
    }
    fn render(
        &self,
        py: Python<'_>,
        rows: Vec<Row>,
        entry: (u32, String, String, bool),
        storage: Storage,
        controls: Controls,
    ) -> PyResult<Vec<String>> {
        let (owner, trigger, indent, in_loop) = entry;
        let (fields, active, live) = storage;
        let (handoffs, claims) = controls;
        let worker = Worker {
            owner,
            trigger,
            fields,
            active,
            live,
            handoffs,
            claims,
        };
        py.allow_threads(|| emit::render(&rows, &worker, &self.0, indent, in_loop))
            .map_err(PyValueError::new_err)
    }
    fn writes(&self, values: Vec<Pair>) -> PyResult<Vec<String>> {
        self.0.writes(values).map_err(PyValueError::new_err)
    }
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<FrameStores>()?;
    module.add_function(wrap_pyfunction!(array_indices, module)?)?;
    module.add_function(wrap_pyfunction!(wait_locals, module)?)?;
    module.add_function(wrap_pyfunction!(shared_slots, module)?)?;
    module.add_function(wrap_pyfunction!(cell_aliases, module)?)?;
    module.add_function(wrap_pyfunction!(refine_cells, module)?)?;
    Ok(())
}
