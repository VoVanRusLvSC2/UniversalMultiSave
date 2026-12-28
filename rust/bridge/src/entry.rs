use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashSet;
use ums_galaxy::frames::entry::{self, Prologue};
type Capture = (String, Vec<(String, String, String)>);

#[pyclass(frozen)]
pub(crate) struct EventCatalog(pub(crate) entry::Catalog);
#[pymethods]
impl EventCatalog {
    #[new]
    fn new(raw: &str) -> PyResult<Self> {
        entry::Catalog::from_json(raw)
            .map(Self)
            .map_err(PyValueError::new_err)
    }
    #[pyo3(signature=(actions,direct_timer=false))]
    fn capture(&self, actions: &str, direct_timer: bool) -> PyResult<Capture> {
        self.0
            .capture(actions, direct_timer)
            .map_err(PyValueError::new_err)
    }
}
#[pyfunction]
fn is_player_response(var: &str) -> bool {
    entry::player_response(var)
}
#[pyfunction]
fn entry_init(
    owner: u32,
    actions: &str,
    json: &str,
    timers: HashSet<String>,
    regions: HashSet<String>,
) -> PyResult<String> {
    entry::initialize(owner, actions, json, &timers, &regions).map_err(PyValueError::new_err)
}
#[pyfunction]
fn entry_bridge(worker: &str, owner: u32) -> PyResult<(String, String)> {
    entry::bridge(worker, owner).map_err(PyValueError::new_err)
}
#[pyfunction]
fn entry_flags(kind: &str, arguments: &str) -> PyResult<(String, String)> {
    entry::flags(kind, arguments).map_err(PyValueError::new_err)
}
#[pyfunction]
fn entry_guard(raw: &str, check: String, run: String) -> PyResult<(String, Prologue)> {
    entry::guard(raw, check, run).map_err(PyValueError::new_err)
}
#[pyfunction]
fn dispatch_entry(worker: &str, owner: u32, parts: Prologue) -> PyResult<String> {
    entry::dispatch(worker, owner, parts).map_err(PyValueError::new_err)
}

#[pyfunction]
fn lower_timer_waits(body: &str, source: &str) -> PyResult<(String, usize)> {
    ums_galaxy::frames::timers::lower(body, source).map_err(PyValueError::new_err)
}
use ums_galaxy::frames::residual::{self, Finding, Site};
#[pyfunction]
fn residual_waits(
    functions: Vec<String>,
    sites: Vec<Site>,
    references: HashSet<String>,
    incomplete: bool,
    patches: Vec<(usize, usize)>,
    converted: HashSet<String>,
) -> PyResult<Vec<Finding>> {
    residual::residual(
        &functions, &sites, references, incomplete, &patches, &converted,
    )
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn timer_context(
    actions: &str,
    widths: std::collections::HashMap<String, usize>,
) -> PyResult<(String, Vec<String>)> {
    ums_galaxy::frames::timers::context(actions, &widths).map_err(PyValueError::new_err)
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<EventCatalog>()?;
    module.add_function(wrap_pyfunction!(residual_waits, module)?)?;
    module.add_function(wrap_pyfunction!(timer_context, module)?)?;
    module.add_function(wrap_pyfunction!(lower_timer_waits, module)?)?;
    module.add_function(wrap_pyfunction!(is_player_response, module)?)?;
    module.add_function(wrap_pyfunction!(entry_init, module)?)?;
    module.add_function(wrap_pyfunction!(entry_bridge, module)?)?;
    module.add_function(wrap_pyfunction!(entry_flags, module)?)?;
    module.add_function(wrap_pyfunction!(entry_guard, module)?)?;
    module.add_function(wrap_pyfunction!(dispatch_entry, module)?)?;
    Ok(())
}
