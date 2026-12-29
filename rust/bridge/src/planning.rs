//! Native worker storage stages. The host supplies Recovery projections for
//! syntax that depends on the surrounding map, never the order of bank cells.
use super::models::ModelPlan;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::{
    frames::{
        allocation::{self, Active, Counts},
        planning::{Captures, Entry, Reads, Slots},
    },
    liveness::{
        locals::{Handles, Pair, Storage},
        Live,
    },
};
macro_rules! row {
    ($obj:expr, $name:literal) => {
        $obj.get_item($name)?
            .ok_or_else(|| PyValueError::new_err(concat!("Missing worker input ", $name)))?
            .extract()?
    };
}
type Prepared = (
    Vec<String>,
    Vec<Pair>,
    Vec<String>,
    Vec<Pair>,
    Vec<String>,
    String,
);
#[pyfunction]
fn worker_prepare(
    py: Python<'_>,
    pre: &str,
    initial: String,
    actions: &str,
    visual: &ModelPlan,
    input: &Bound<'_, PyDict>,
) -> PyResult<Prepared> {
    let captures = Captures {
        series: row!(input, "series"),
        rectangles: row!(input, "rectangles"),
        actor_locals: row!(input, "actor_locals"),
        actor_cells: row!(input, "actor_cells"),
        motion: row!(input, "motion"),
        group: row!(input, "group"),
        sound_flags: row!(input, "sound_flags"),
        parked: row!(input, "parked"),
    };
    let handles = Handles {
        timers: row!(input, "timers"),
        sounds: row!(input, "sounds"),
        borrowed: row!(input, "borrowed"),
        ..Default::default()
    };
    let (s, initial) = py
        .allow_threads(|| captures.prepare(pre, initial, actions, &visual.0, handles))
        .map_err(PyValueError::new_err)?;
    Ok((
        s.declarations,
        s.variables,
        s.resets,
        s.scalars,
        s.audiences,
        initial,
    ))
}

#[pyfunction]
fn worker_context(
    actions: &str,
    data: Vec<Pair>,
    input: &Bound<'_, PyDict>,
) -> PyResult<(Vec<String>, Vec<Pair>, bool)> {
    let mut s = Storage {
        variables: data,
        ..Default::default()
    };
    let entry = Entry {
        image: row!(input, "image"),
        timer: row!(input, "timer"),
        events: row!(input, "events"),
        skip: row!(input, "skip"),
    };
    let used = entry.bind(actions, &mut s).map_err(PyValueError::new_err)?;
    Ok((s.declarations, s.variables, used))
}

#[pyfunction]
fn worker_reads(
    data: Vec<Pair>,
    scalars: Vec<Pair>,
    input: &Bound<'_, PyDict>,
) -> PyResult<(Vec<String>, Vec<Pair>, Live)> {
    let mut s = Storage {
        variables: data,
        scalars,
        ..Default::default()
    };
    let reads = Reads {
        steps: row!(input, "steps"),
        handoffs: row!(input, "handoffs"),
        profiles: row!(input, "profiles"),
        skips: row!(input, "skips"),
        audiences: row!(input, "audiences"),
        samples: row!(input, "samples"),
    };
    let live = reads.finish(&mut s);
    Ok((s.declarations, s.variables, live))
}

type Placed = (Vec<Pair>, Counts, Active, Live);
#[pyfunction]
fn worker_slots(
    py: Python<'_>,
    actions: &str,
    data: Vec<Pair>,
    input: &Bound<'_, PyDict>,
    project: &Bound<'_, PyAny>,
) -> PyResult<Placed> {
    let mut slots = Slots {
        data,
        geometry: row!(input, "geometry"),
        controls: row!(input, "controls"),
        handles: row!(input, "handles"),
        lines: row!(input, "lines"),
        count: row!(input, "count"),
        required: row!(input, "required"),
        models: row!(input, "models"),
        borrowed: row!(input, "borrowed"),
    };
    let (plan, mut live) = py
        .allow_threads(|| slots.assign(actions))
        .map_err(PyValueError::new_err)?;
    if !live.is_empty() {
        let aliases = allocation::aliases(actions, &plan.fields);
        if !aliases.is_empty() {
            let split: Option<(String, Vec<String>)> =
                project.call1((actions, &aliases))?.extract()?;
            if let Some((source, roots)) = split {
                allocation::refine(
                    &source,
                    &roots,
                    &aliases,
                    &slots.lines,
                    &mut live,
                    &slots.required,
                );
            }
        }
        slots.owners(&mut live);
    }
    Ok((plan.fields, plan.counts, plan.active, live))
}
use ums_galaxy::frames::{
    barriers::{self, Constants},
    callback::{self, Body},
};

#[pyfunction]
fn callback_actions(
    kind: &str,
    args: &str,
    body: &str,
    private: bool,
    constants: Constants,
    preamble: Option<Body>,
) -> PyResult<Body> {
    callback::lower(kind, args, body, private, preamble, &constants).map_err(PyValueError::new_err)
}
#[pyfunction]
fn callback_prototypes(owners: Vec<u32>, dispatch: &str) -> String {
    callback::prototypes(&owners, dispatch)
}
#[pyfunction]
fn idle_statements(actions: &str, body: &str, raw: &str) -> PyResult<(String, Vec<Pair>)> {
    let calls = serde_json::from_str(raw).map_err(|e| PyValueError::new_err(e.to_string()))?;
    barriers::pin(actions, body, calls).map_err(PyValueError::new_err)
}
#[pyfunction]
fn worker_extents(declarations: &str, constants: Constants) -> String {
    barriers::extents(declarations, constants)
}
#[pyfunction]
fn bank_locals(declarations: &str) -> PyResult<Vec<String>> {
    barriers::bank_locals(declarations).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(callback_actions, module)?)?;
    module.add_function(wrap_pyfunction!(callback_prototypes, module)?)?;
    module.add_function(wrap_pyfunction!(idle_statements, module)?)?;
    module.add_function(wrap_pyfunction!(worker_extents, module)?)?;
    module.add_function(wrap_pyfunction!(bank_locals, module)?)?;
    module.add_function(wrap_pyfunction!(worker_prepare, module)?)?;
    module.add_function(wrap_pyfunction!(worker_context, module)?)?;
    module.add_function(wrap_pyfunction!(worker_reads, module)?)?;
    module.add_function(wrap_pyfunction!(worker_slots, module)?)?;
    Ok(())
}
