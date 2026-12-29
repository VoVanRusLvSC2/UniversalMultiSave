//! Project host inputs into owned compiler data before releasing the GIL.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use ums_galaxy::{
    frames::{self, cursor, Bindings, Input},
    schema::Worker,
};

#[pyfunction]
fn frame_runtime(
    py: Python<'_>,
    workers: Vec<Worker>,
    fields: &Bound<'_, pyo3::types::PyDict>,
) -> PyResult<(String, Vec<String>)> {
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
            windows: item!("windows"),
            factories: item!("factories"),
            controls: item!("controls"),
        },
        window_factories: item!("window_factories"),
        io: item!("io"),
        safety: item!("safety"),
        install: item!("install"),
        refresh: item!("refresh"),
        skipped: item!("skipped"),
        unsafe_handles: item!("unsafe_handles"),
        observed: item!("observed"),
        independent: item!("independent"),
        doodads: item!("doodads"),
        regions: item!("regions"),
        doodad_module: item!("doodad_module"),
        parents: item!("parents"),
        staging: item!("staging"),
        stage_checks: item!("stage_checks"),
        scroll: item!("scroll"),
        screen: item!("screen"),
        overlay: item!("overlay"),
        overlay_slots: item!("overlay_slots"),
    };
    py.allow_threads(|| frames::compile(input))
        .map_err(PyValueError::new_err)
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
