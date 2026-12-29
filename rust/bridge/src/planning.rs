//! Native worker storage stages. The host supplies Recovery projections for
//! syntax that depends on the surrounding map, never the order of bank cells.
use super::{models::ModelPlan, queries::analysis::RecoveryAnalysis};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::frames::resume::{DialogGroup, Image};
use ums_galaxy::{
    frames::{
        allocation::{self, Active, Counts, Lines},
        control_slots::{self, Cell, Explicit, Steps},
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
    Option<DialogGroup>,
    Option<Image>,
);
#[pyfunction]
fn worker_prepare(
    py: Python<'_>,
    pre: &str,
    initial: String,
    actions: &str,
    visual: &ModelPlan,
    source: &str,
    input: &Bound<'_, PyDict>,
) -> PyResult<Prepared> {
    let ast: PyRef<'_, RecoveryAnalysis> = row!(input, "analysis");
    let count: usize = row!(input, "count");
    let group = if count == 3 {
        ast.with(py, |a| a.dialog_group(pre, actions))?
    } else {
        None
    };
    let (binding, group) = match group {
        Some(g) => (
            Some((g.owner, g.inputs, g.replay.3.clone())),
            Some(g.replay),
        ),
        None => (None, None),
    };
    let captures = Captures {
        series: row!(input, "series"),
        rectangles: row!(input, "rectangles"),
        actor_locals: row!(input, "actor_locals"),
        actor_cells: row!(input, "actor_cells"),
        motion: row!(input, "motion"),
        group: binding,
        sound_flags: row!(input, "sound_flags"),
        parked: row!(input, "parked"),
    };
    let handles = Handles {
        timers: row!(input, "timers"),
        sounds: row!(input, "sounds"),
        borrowed: row!(input, "borrowed"),
        ..Default::default()
    };
    let (mut s, initial) = py
        .allow_threads(|| captures.prepare(pre, initial, actions, &visual.0, handles))
        .map_err(PyValueError::new_err)?;
    let image = ast.with(py, |a| {
        a.floating_image(&s.declarations.join("\n"), actions, source)
    })?;
    let (binding, image) = match image {
        Some(i) => (Some((i.replay.1.clone(), i.inputs)), Some(i.replay)),
        None => (None, None),
    };
    let entry = Entry {
        image: binding,
        timer: row!(input, "timer"),
        events: row!(input, "events"),
        skip: row!(input, "skip"),
    };
    let used = entry.bind(actions, &mut s).map_err(PyValueError::new_err)?;
    Ok((
        s.declarations,
        s.variables,
        s.resets,
        s.scalars,
        s.audiences,
        initial,
        group,
        if used { image } else { None },
    ))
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

type Placed = (Vec<Pair>, Counts, Active, Live, Vec<Cell>, Steps, Explicit);
#[pyfunction]
fn worker_slots(
    py: Python<'_>,
    actions: &str,
    data: Vec<Pair>,
    input: &Bound<'_, PyDict>,
) -> PyResult<Placed> {
    let controls = row!(input, "controls");
    let handles = crate::control_slots::classify(input, actions, &data, &controls)?;
    let bank: Lines = row!(input, "bank");
    let owner: u32 = row!(input, "owner");
    let bind: bool = row!(input, "bind");
    let mut slots = Slots {
        data,
        geometry: row!(input, "geometry"),
        controls,
        handles: handles.keys().cloned().collect(),
        lines: row!(input, "lines"),
        count: row!(input, "count"),
        required: row!(input, "required"),
        models: row!(input, "models"),
        borrowed: row!(input, "borrowed"),
    };
    let (mut plan, mut live) = py
        .allow_threads(|| slots.assign(actions))
        .map_err(PyValueError::new_err)?;
    if !live.is_empty() {
        let aliases = allocation::aliases(actions, &plan.fields);
        if !aliases.is_empty() {
            let ast: PyRef<'_, RecoveryAnalysis> = row!(input, "analysis");
            let split = ast.with(py, |a| a.unit_cells(actions, &aliases))?;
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
    control_slots::park(&mut plan, &slots, actions, &bank);
    let explicit = if bind {
        control_slots::explicit(owner, &plan.fields, &slots.controls)
            .map_err(PyValueError::new_err)?
    } else {
        vec![]
    };
    let cells: Vec<_> = plan
        .fields
        .iter()
        .filter_map(|(var, cell)| Some((var.clone(), cell.clone(), handles.get(var)?.clone())))
        .collect();
    let steps = control_slots::steps(&cells, &plan.active, slots.count);
    Ok((
        plan.fields,
        plan.counts,
        plan.active,
        live,
        cells,
        steps,
        explicit,
    ))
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
    module.add_function(wrap_pyfunction!(worker_reads, module)?)?;
    module.add_class::<crate::control_slots::FrameControls>()?;
    module.add_function(wrap_pyfunction!(worker_slots, module)?)?;
    Ok(())
}
