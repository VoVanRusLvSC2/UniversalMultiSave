use pyo3::{exceptions::PyValueError, prelude::*};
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

#[pyfunction]
fn callback_patch(source: &str, edits: Vec<Edit>) -> PyResult<String> {
    registrations::patch(source, edits).map_err(PyValueError::new_err)
}
use crate::queries::analysis::RecoveryAnalysis;
use ums_galaxy::{frames::publish::Bindings, triggers::Registration};
use ums_recovery::mirrors::{self, Guards, Selection, Source, Targets};
#[pyfunction]
fn select_mirrors(
    py: Python<'_>,
    tree: &RecoveryAnalysis,
    code: &str,
    blocks: Vec<String>,
    entries: Vec<Registration>,
) -> PyResult<Selection> {
    tree.with(py, move |a| a.select_mirrors(code, &blocks, &entries))
}
#[pyfunction]
fn sync_mirrors(
    py: Python<'_>,
    tree: &RecoveryAnalysis,
    code: &str,
    blocks: Vec<(String, Targets)>,
    converted: Bindings,
) -> PyResult<String> {
    tree.with(py, move |a| a.sync_mirrors(code, &blocks, &converted))
}
#[pyfunction]
fn mirror_guards(
    py: Python<'_>,
    tree: &RecoveryAnalysis,
    code: &str,
    blocks: Vec<Source>,
    names: Names,
    index: &CallbackIndex,
) -> PyResult<Guards> {
    tree.with(py, move |a| {
        a.mirror_guards(code, &blocks, &names, &index.0)
    })
}
#[pyfunction]
fn install_lazy(lines: Vec<String>, names: Names, bindings: Bindings) -> Vec<String> {
    mirrors::install(lines, names.into_iter().collect(), &bindings)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(select_mirrors, module)?)?;
    module.add_function(wrap_pyfunction!(sync_mirrors, module)?)?;
    module.add_function(wrap_pyfunction!(mirror_guards, module)?)?;
    module.add_function(wrap_pyfunction!(install_lazy, module)?)?;
    module.add_class::<CallbackIndex>()?;
    module.add_class::<DynamicObserver>()?;
    module.add_function(wrap_pyfunction!(callback_patch, module)?)?;
    Ok(())
}
