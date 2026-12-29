//! Convert committed bindings only. Tentative allocations never grant a
//! callback an execution slot, or a label a replay proof.
use crate::registrations::CallbackIndex;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::frames::{
    control_slots::{Cell, Steps},
    publish::{self, Bindings, Closed, Inputs, Scroll, Sites, Widths},
    registrations::{local::Request, Names},
    scroll::Claims,
};

type Routes = (Closed, Vec<String>, Names, Vec<String>);
#[pyfunction]
#[pyo3(signature=(registry,entries,resolved,private,workers,closed))]
fn frame_routes(
    registry: Option<&CallbackIndex>,
    entries: Vec<Request>,
    resolved: Bindings,
    private: HashMap<String, String>,
    workers: HashMap<u32, String>,
    closed: Vec<(String, String)>,
) -> Routes {
    let result = publish::callbacks(
        registry.map(|r| &r.0),
        &entries,
        &resolved,
        &private,
        &workers,
        closed,
    );
    (
        result.closed,
        result.unsafe_handles,
        result.unstable,
        result.notes,
    )
}

type Evidence = (Vec<Scroll>, Sites, Vec<String>);
#[pyfunction]
fn frame_evidence(
    workers: Vec<(u32, String, Widths)>,
    names: Names,
    slots: HashMap<u32, Vec<Cell>>,
    steps: HashMap<u32, Steps>,
    regions: usize,
    claims: Option<Claims>,
) -> Evidence {
    let result = Inputs {
        names,
        slots,
        steps,
        regions,
        claims,
    }
    .committed(workers);
    (result.checks, result.sites, result.notes)
}

#[pyfunction]
fn independent_clock(code: &str, local: &str) -> PyResult<bool> {
    publish::independent(code, local).map_err(PyValueError::new_err)
}

#[pyfunction]
fn finish_frames(
    py: Python<'_>,
    declarations: Vec<String>,
    runtime: String,
    guard: bool,
    callbacks: Vec<String>,
) -> PyResult<String> {
    py.allow_threads(|| publish::finish(declarations, runtime, guard, callbacks))
        .map_err(PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(frame_routes, module)?)?;
    module.add_function(wrap_pyfunction!(frame_evidence, module)?)?;
    module.add_function(wrap_pyfunction!(independent_clock, module)?)?;
    module.add_function(wrap_pyfunction!(finish_frames, module)?)?;
    Ok(())
}
