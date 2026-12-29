//! Project host inputs into owned compiler data before releasing the GIL.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use ums_galaxy::{
    frames::{self, cursor, Bindings, Input},
    schema::Worker,
};

use crate::queries::analysis::RecoveryAnalysis;
use ums_galaxy::frames::visual::hooks::{self, Hooks};

#[pyfunction]
fn independent_screen(includes: &str, actions: &str) -> bool {
    frames::publish::independent_screen(includes, actions)
}

#[pyfunction]
fn frame_ui(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    workers: Vec<(u32, String)>,
    overlays: Vec<(u32, String)>,
    screens: std::collections::HashMap<u32, frames::publish::Screen>,
) -> PyResult<ums_recovery::analysis::PublishedUi> {
    ast.with(py, move |a| a.frame_ui(workers, overlays, screens))
}

#[pyfunction]
fn fixed_sequence_key(key: &str) -> bool {
    hooks::fixed_key(key)
}
#[pyfunction]
fn frame_fades(workers: Vec<(u32, String)>, io: &str) -> PyResult<String> {
    let mut plan = Hooks::default();
    for (owner, body) in workers {
        plan.add(owner, &body, &[], &[])
            .map_err(PyValueError::new_err)?;
    }
    plan.stage(io).map_err(PyValueError::new_err)
}
#[pyfunction]
#[pyo3(signature=(ast, workers, io))]
fn frame_vacancy(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    workers: Vec<(u32, String)>,
    io: Option<&str>,
) -> PyResult<(String, String)> {
    let plan = ast.with(py, |a| {
        a.projection(workers.iter().map(|(i, s)| (*i, s.as_str())))
    })?;
    if let Some(io) = io {
        return Ok((plan.bind(io).map_err(PyValueError::new_err)?, String::new()));
    }
    Ok(plan.vacancy())
}

type WindowProjection = (
    Vec<(u32, String)>,
    frames::Windows,
    Vec<(u32, String)>,
    Vec<String>,
);
#[pyfunction]
fn frame_windows(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    mut workers: Vec<Worker>,
    recreate: bool,
) -> PyResult<WindowProjection> {
    let windows = ast.with(py, |a| a.windows(&mut workers, recreate))?;
    let bodies = workers
        .into_iter()
        .map(|(owner, _, script, ..)| (owner, script))
        .collect();
    Ok((bodies, windows.bindings, windows.factories, windows.notes))
}

#[pyfunction]
fn frame_runtime(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    workers: Vec<Worker>,
    fields: &Bound<'_, pyo3::types::PyDict>,
) -> PyResult<(String, Vec<String>, Vec<String>)> {
    macro_rules! item {
        ($name:literal) => {
            fields
                .get_item($name)?
                .ok_or_else(|| PyValueError::new_err(concat!("Missing frame property ", $name)))?
                .extract()?
        };
    }
    let input = Input {
        workers,
        bindings: Bindings {
            windows: Default::default(),
            factories: Default::default(),
            controls: item!("controls"),
        },
        window_factories: Default::default(),
        io: Default::default(),
        safety: Default::default(),
        install: item!("install"),
        refresh: item!("refresh"),
        skipped: item!("skipped"),
        unsafe_handles: item!("unsafe_handles"),
        observed: item!("observed"),
        independent: item!("independent"),
        doodads: item!("doodads"),
        regions: item!("regions"),
        doodad_module: item!("doodad_module"),
        parents: Default::default(),
        staging: Default::default(),
        stage_checks: Default::default(),
        scroll: item!("scroll"),
        screen: item!("screen"),
        overlay: Default::default(),
        overlay_slots: item!("overlay_slots"),
    };
    let plans = item!("staging");
    let overlays = item!("overlays");
    ast.with(py, move |a| a.runtime(input, plans, overlays))
}

#[pyfunction]
fn frame_scroll(runtime: &str, report: &str, review: &str) -> PyResult<String> {
    frames::scroll(runtime, report, review).map_err(PyValueError::new_err)
}

#[pyfunction]
fn frame_any(terms: Vec<String>) -> String {
    frames::any_of(terms)
}

#[pyfunction]
fn pin_bounds(actions: &str, body: &str, bounds: cursor::Bounds) -> PyResult<cursor::Pinned> {
    cursor::pin(actions, body, bounds).map_err(PyValueError::new_err)
}
#[pyfunction]
fn loop_end(previous: &str, nested: bool) -> PyResult<&str> {
    if !nested {
        if let Some(value) = cursor::loop_end(previous) {
            return Ok(value);
        }
    }
    Err(PyValueError::new_err(
        "unresolved or nested integer loop across suspension",
    ))
}

use ums_galaxy::statements::{self, Row};

#[pyfunction]
fn statement_tree(py: Python<'_>, source: &str) -> PyResult<Vec<Row>> {
    py.allow_threads(|| statements::parse(source))
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn canonical_statements(py: Python<'_>, rows: Vec<Row>) -> PyResult<Vec<String>> {
    py.allow_threads(|| statements::canonical(&rows))
        .map_err(PyValueError::new_err)
}

use ums_galaxy::liveness;

#[pyfunction]
fn live_after_wait(py: Python<'_>, source: &str) -> PyResult<liveness::Live> {
    py.allow_threads(|| liveness::after_wait(source))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn empty_handle(py: Python<'_>, source: &str, name: &str, kind: &str) -> PyResult<Option<String>> {
    py.allow_threads(|| liveness::empty_handle(source, name, kind))
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn rebind_panels(
    py: Python<'_>,
    source: &str,
    locals: Vec<frames::panels::Local>,
) -> PyResult<String> {
    py.allow_threads(|| frames::panels::rebind(source, &locals))
        .map_err(PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(independent_screen, module)?)?;
    module.add_function(wrap_pyfunction!(frame_ui, module)?)?;
    module.add_function(wrap_pyfunction!(fixed_sequence_key, module)?)?;
    module.add_function(wrap_pyfunction!(frame_windows, module)?)?;
    module.add_function(wrap_pyfunction!(frame_fades, module)?)?;
    module.add_function(wrap_pyfunction!(frame_vacancy, module)?)?;
    module.add_function(wrap_pyfunction!(rebind_panels, module)?)?;
    module.add_function(wrap_pyfunction!(live_after_wait, module)?)?;
    module.add_function(wrap_pyfunction!(empty_handle, module)?)?;
    module.add_function(wrap_pyfunction!(statement_tree, module)?)?;
    module.add_function(wrap_pyfunction!(canonical_statements, module)?)?;
    module.add("FRAME_CAPACITY", frames::CAPACITY)?;
    module.add("FRAME_OWNERS", frames::MAX_OWNERS)?;
    module.add("SCROLL_CHECKS", frames::SCROLL_CHECKS)?;
    module.add_function(wrap_pyfunction!(frame_runtime, module)?)?;
    module.add_function(wrap_pyfunction!(frame_scroll, module)?)?;
    module.add_function(wrap_pyfunction!(frame_any, module)?)?;
    module.add_function(wrap_pyfunction!(pin_bounds, module)?)?;
    module.add_function(wrap_pyfunction!(loop_end, module)?)?;
    Ok(())
}
