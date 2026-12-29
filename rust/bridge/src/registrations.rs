use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::frames::{
    dynamic,
    gui::Edit,
    registrations::{self, Names},
};

#[pyclass(frozen)]
struct DynamicObserver(dynamic::Observer);

#[pymethods]
impl DynamicObserver {
    #[new]
    fn new(unstable: Names, shadowed: Names) -> Self {
        Self(dynamic::Observer { unstable, shadowed })
    }
    #[staticmethod]
    fn scope(code: &str) -> PyResult<usize> {
        dynamic::scope(code).map_err(PyValueError::new_err)
    }
    fn rewrite(
        &self,
        code: &str,
        sites: Vec<dynamic::Site>,
        local: Names,
    ) -> PyResult<(String, Vec<usize>)> {
        self.0
            .rewrite(code, sites, local)
            .map_err(PyValueError::new_err)
    }
    #[staticmethod]
    fn install(code: &str) -> PyResult<(String, String)> {
        dynamic::install(code).map_err(PyValueError::new_err)
    }
}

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
    fn single_registration(&self, handle: &str, callback: &str) -> bool {
        self.0.single_registration(handle, callback)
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
    module.add_class::<DynamicObserver>()?;
    module.add_function(wrap_pyfunction!(callback_declarations, module)?)?;
    module.add_function(wrap_pyfunction!(callback_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(callback_invokes, module)?)?;
    module.add_function(wrap_pyfunction!(callback_patch, module)?)?;
    Ok(())
}
