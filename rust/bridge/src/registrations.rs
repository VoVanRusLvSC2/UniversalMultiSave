use crate::{effects::Effects, queries::analysis::RecoveryAnalysis};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::frames::{barriers::Constants, registrations::local};
use ums_galaxy::frames::{
    dynamic,
    gui::Edit,
    registrations::{self, Names},
};
use ums_recovery::analysis::callbacks::Callbacks;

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
pub(crate) struct CallbackIndex(pub(crate) registrations::Index);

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
    fn guard(&self, name: &str, args: &str, body: &str) -> PyResult<Option<String>> {
        self.0
            .guard(name, args, body)
            .map_err(PyValueError::new_err)
    }
}

type Target = (String, Vec<String>, usize, usize, bool);

#[pyclass(frozen)]
struct LocalCallbacks(Callbacks);

#[pymethods]
impl LocalCallbacks {
    #[new]
    fn new(
        py: Python<'_>,
        effects: &Effects,
        files: Vec<local::Source>,
        entries: Vec<local::Request>,
        lazy: HashMap<String, String>,
        constants: Constants,
        helpers: Names,
    ) -> PyResult<Self> {
        let targets = py
            .allow_threads(|| local::collect(&effects.0, files, entries, lazy))
            .map_err(PyValueError::new_err)?;
        Ok(Self(Callbacks {
            targets,
            constants,
            helpers,
        }))
    }

    fn targets(&self) -> Vec<Target> {
        self.0
            .targets
            .iter()
            .map(|f| (f.name.clone(), f.handles.clone(), f.file, f.line, f.private))
            .collect()
    }
    fn prepare(
        &self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        effects: &Effects,
        registry: &CallbackIndex,
        id: usize,
        first: usize,
    ) -> PyResult<local::Edits> {
        ast.with(py, |a| {
            self.0.prepare(a, &effects.0, &registry.0, id, first)
        })
    }
}
#[pyfunction]
fn callback_patch(source: &str, edits: Vec<Edit>) -> PyResult<String> {
    registrations::patch(source, edits).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<CallbackIndex>()?;
    module.add_class::<DynamicObserver>()?;
    module.add_class::<LocalCallbacks>()?;
    module.add_function(wrap_pyfunction!(callback_patch, module)?)?;
    Ok(())
}
