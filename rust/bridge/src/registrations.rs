use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::frames::{
    gui::Edit,
    registrations::{self, Names},
};

#[pyclass(frozen)]
struct CallbackIndex(registrations::Index);

#[pymethods]
impl CallbackIndex {
    #[new]
    fn new(py: Python<'_>, source: &str) -> PyResult<Self> {
        py.allow_threads(|| registrations::Index::scan(source))
            .map(Self)
            .map_err(PyValueError::new_err)
    }
    fn candidates(&self, handles: Names) -> Vec<(String, String, usize)> {
        self.0.candidates(&handles)
    }
    fn verify(
        &self,
        name: &str,
        handles: Vec<String>,
        registration: (usize, bool, bool),
        declared: HashMap<String, usize>,
        start: usize,
    ) -> PyResult<()> {
        self.0
            .verify(name, &handles, registration, &declared, start)
            .map_err(PyValueError::new_err)
    }
    fn guard(&self, name: &str, args: &str, body: &str) -> PyResult<Option<String>> {
        self.0
            .guard(name, args, body)
            .map_err(PyValueError::new_err)
    }
}

#[pyfunction]
fn callback_declarations(source: &str) -> PyResult<HashMap<String, usize>> {
    registrations::declarations(source).map_err(PyValueError::new_err)
}
#[pyfunction]
fn callback_dispatch(
    bindings: Vec<(u32, String)>,
    run: &str,
    checks: &str,
    flags: Option<(String, String)>,
) -> (String, String) {
    registrations::dispatch(&bindings, flags, run, checks)
}
#[pyfunction]
fn callback_invokes(body: &str, helpers: Names) -> PyResult<bool> {
    registrations::invokes(body, &helpers).map_err(PyValueError::new_err)
}
#[pyfunction]
fn callback_patch(source: &str, edits: Vec<Edit>) -> PyResult<String> {
    registrations::patch(source, edits).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<CallbackIndex>()?;
    module.add_function(wrap_pyfunction!(callback_declarations, module)?)?;
    module.add_function(wrap_pyfunction!(callback_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(callback_invokes, module)?)?;
    module.add_function(wrap_pyfunction!(callback_patch, module)?)?;
    Ok(())
}
