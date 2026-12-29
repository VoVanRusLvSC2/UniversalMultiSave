//! The host supplies map-wide facts and receives the completed worker plus
//! binding evidence. The instruction graph and bank layout stay in Rust.
use super::{
    control_slots::FrameControls, effects::Effects, entry::EventCatalog,
    queries::analysis::RecoveryAnalysis,
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::transfer::Names;
use ums_galaxy::{
    frames::{
        allocation::Counts,
        control_slots::{Cell, Explicit, Steps},
        handoff::stage::Case,
    },
    liveness::locals::Pair,
};
use ums_recovery::analysis::compile::{Features, Frame, ScreenEdit, ScreenPlan, Source};

#[pyclass(frozen, module = "_ums_native")]
struct FrameSource(Source);
#[pymethods]
impl FrameSource {
    #[new]
    fn new(code: String) -> Self {
        Self(Source::new(code))
    }

    fn screen_button(
        &self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        actions: &str,
        publish: bool,
    ) -> PyResult<ScreenEdit> {
        ast.with(py, |a| a.screen_button(actions, &self.0, publish))
    }

    fn parked_parent(
        &self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        actions: &str,
        owner: u32,
    ) -> PyResult<Pair> {
        ast.with(py, |a| a.parked_parent(actions, &self.0.code, owner))
    }
    fn wait_overlay(
        &self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        actions: &str,
        decl: &str,
        owner: u32,
        initial: &str,
    ) -> PyResult<(String, String, Option<String>)> {
        ast.with(py, |a| {
            a.wait_overlay(actions, decl, owner, &self.0.code, initial)
        })
    }
}
#[pyfunction]
fn delayed_marker(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    actions: &str,
    markers: Names,
    timed: Names,
) -> PyResult<(String, bool)> {
    ast.with(py, |a| a.delayed_marker(actions, &markers, &timed))
}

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
    Option<ScreenPlan>,
    Option<String>,
);
#[pyfunction]
fn compile_frame(
    ast: &RecoveryAnalysis,
    engine: &Effects,
    events: &EventCatalog,
    name: &str,
    source: &FrameSource,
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
    let registry: Option<PyRef<'_, FrameControls>> = field!("registry");
    let frame = Frame {
        owner: field!("owner"),
        name,
        source: &source.0,
        body,
        effects: &engine.0,
        catalog: &events.0,
        registry: registry.as_ref().map(|s| &s.0),
        readers: field!("readers"),
        shapes: field!("shapes"),
        controls: field!("controls"),
        bind: field!("bind"),
        staging: field!("staging"),
        film: field!("film"),
        timed: field!("timed"),
    };
    let features = Features {
        markers: field!("markers"),
        timed: field!("timed_markers"),
        screen_plans: field!("screens"),
        overlays: field!("overlays"),
    };
    let compiled = ast.with(args.py(), move |a| a.invocation(frame, features))?;
    let out = compiled.worker;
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
        compiled.screen,
        compiled.overlay,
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
    module.add_class::<FrameSource>()?;
    module.add_function(wrap_pyfunction!(delayed_marker, module)?)?;
    module.add_class::<crate::control_slots::FrameControls>()?;
    module.add_function(wrap_pyfunction!(borrowed_actors, module)?)?;
    Ok(())
}
