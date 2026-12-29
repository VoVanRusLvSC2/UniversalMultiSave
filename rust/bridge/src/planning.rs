//! The host supplies map-wide facts and receives the completed worker plus
//! binding evidence. The instruction graph and bank layout stay in Rust.
use super::{
    control_slots::FrameControls, effects::Effects, entry::EventCatalog, handoff::PendingScope,
    queries::analysis::RecoveryAnalysis,
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::{
    frames::{
        allocation::Counts,
        control_slots::{Cell, Explicit, Steps},
        handoff::stage::Case,
    },
    liveness::locals::Pair,
};
use ums_recovery::analysis::compile::{Body as Lowered, Frame};

type Finished = (
    String,
    usize,
    Counts,
    Vec<Pair>,
    Vec<(usize, (String, bool))>,
    Option<String>,
    Vec<Case>,
    Explicit,
    Vec<Cell>,
    Steps,
);
#[pyfunction]
fn compile_frame(
    ast: &RecoveryAnalysis,
    engine: &Effects,
    events: &EventCatalog,
    name: &str,
    code: &str,
    body: &str,
    args: &Bound<'_, PyDict>,
) -> PyResult<Finished> {
    macro_rules! field {
        ($name:literal) => {
            args.get_item($name)?
                .ok_or_else(|| PyValueError::new_err(concat!("Missing worker input ", $name)))?
                .extract()?
        };
    }
    let scope: Option<PyRef<'_, PendingScope>> = field!("scope");
    let registry: Option<PyRef<'_, FrameControls>> = field!("registry");
    let frame = Frame {
        owner: field!("owner"),
        name,
        code,
        body,
        effects: &engine.0,
        catalog: &events.0,
        scope: scope.as_ref().map(|s| &s.0),
        registry: registry.as_ref().map(|s| &s.0),
        readers: field!("readers"),
        shapes: field!("shapes"),
        controls: field!("controls"),
        bind: field!("bind"),
        staging: field!("staging"),
        film: field!("film"),
        marker: field!("marker"),
        screen: field!("screen"),
        series: field!("series"),
        parent: field!("parent"),
        timed: field!("timed"),
    };
    let lowered = Lowered {
        declarations: field!("declarations"),
        initial: field!("initial"),
        actions: field!("actions"),
        inline: field!("inline"),
        parked: field!("parked"),
        direct_timer: field!("direct_timer"),
        timer_init: field!("timer_init"),
    };
    let out = ast.with(args.py(), move |a| a.compile_frame(frame, lowered))?;
    Ok((
        out.script,
        out.count,
        out.sizes,
        out.fields,
        out.targets,
        out.profile,
        out.cases,
        out.explicit,
        out.inferred,
        out.steps,
    ))
}

#[pyfunction]
fn pin_unit(
    ast: &RecoveryAnalysis,
    py: Python<'_>,
    actions: &str,
    declarations: &str,
    code: &str,
    shadow: std::collections::HashSet<String>,
) -> PyResult<Pair> {
    ast.with(py, |a| a.frame_unit(actions, declarations, code, &shadow))
}

type Borrowed = (String, Vec<Pair>, Vec<String>, Vec<Pair>, Vec<String>);
#[pyfunction]
fn borrowed_actors(
    ast: &RecoveryAnalysis,
    py: Python<'_>,
    actions: &str,
    declarations: &str,
) -> PyResult<Borrowed> {
    let out = ast.with(py, |a| a.frame_actors(actions, declarations))?;
    Ok((
        out.source,
        out.origins,
        out.declarations,
        out.cells,
        out.replay,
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
    module.add_function(wrap_pyfunction!(compile_frame, module)?)?;
    module.add_function(wrap_pyfunction!(pin_unit, module)?)?;
    module.add_class::<crate::control_slots::FrameControls>()?;
    module.add_function(wrap_pyfunction!(borrowed_actors, module)?)?;
    Ok(())
}
