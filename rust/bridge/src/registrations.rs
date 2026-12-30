use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::frames::{
    gui::Edit,
    registrations::{self, Names},
};

use ums_map::gui::{
    document::scripts::{Scripts, TextEdit, WATCH_ID},
    transaction::Patch,
};
type Dynamic = (
    String,
    bool,
    Vec<(usize, String)>,
    Vec<TextEdit>,
    Vec<Patch>,
    Vec<String>,
);

#[pyfunction]
fn dynamic_plan(
    py: Python<'_>,
    tree: &RecoveryAnalysis,
    code: String,
    files: Vec<(String, String)>,
    xml: &str,
    unstable: Names,
) -> PyResult<Dynamic> {
    let changes = tree.with(py, move |a| {
        Scripts::read(xml, files)
            .map_err(ums_recovery::Failure::InvalidPlan)?
            .finish(a, code, vec![], vec![], unstable)
    })?;
    Ok((
        changes.code,
        changes.observed,
        changes.files,
        changes.text,
        changes.edits.patches(),
        changes.notes,
    ))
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
#[pyfunction]
fn private_callbacks(
    py: Python<'_>,
    tree: &crate::queries::analysis::RecoveryAnalysis,
    source: &str,
    exported: Names,
) -> PyResult<std::collections::HashMap<String, String>> {
    tree.with(py, move |a| {
        Ok(a.lazy_routes(source, &exported, false)?.private)
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(private_callbacks, module)?)?;
    module.add_function(wrap_pyfunction!(select_mirrors, module)?)?;
    module.add_function(wrap_pyfunction!(sync_mirrors, module)?)?;
    module.add_function(wrap_pyfunction!(mirror_guards, module)?)?;
    module.add_function(wrap_pyfunction!(install_lazy, module)?)?;
    module.add_class::<CallbackIndex>()?;
    module.add("WATCH_ID", WATCH_ID)?;
    module.add_function(wrap_pyfunction!(dynamic_plan, module)?)?;
    module.add_function(wrap_pyfunction!(callback_patch, module)?)?;
    Ok(())
}
