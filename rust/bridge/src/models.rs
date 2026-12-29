use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::{
    frames::models::{self, Plan, Timed},
    liveness::locals::Pair,
};

#[pyclass(frozen)]
pub(super) struct ModelPlan(pub(super) Plan);
#[pymethods]
impl ModelPlan {
    fn names(&self) -> Vec<String> {
        self.0.names()
    }
    fn storage(&self, fields: Vec<Pair>) -> PyResult<(Vec<String>, Vec<Pair>)> {
        self.0.storage(&fields).map_err(PyValueError::new_err)
    }
    fn replay(&self, fields: Vec<Pair>) -> PyResult<Vec<String>> {
        self.0.replay(&fields).map_err(PyValueError::new_err)
    }
}

#[pyfunction]
fn worker_models(
    py: Python<'_>,
    actions: &str,
    declarations: &str,
    candidates: &str,
    offsets: &str,
    timed: Timed,
) -> PyResult<(String, ModelPlan)> {
    py.allow_threads(|| models::lower(actions, declarations, candidates, offsets, &timed))
        .map(|(src, plan)| (src, ModelPlan(plan)))
        .map_err(PyValueError::new_err)
}
type Borrowed = (String, Vec<Pair>, Vec<String>, Vec<Pair>, Vec<String>);
#[pyfunction]
fn borrowed_actors(
    actions: &str,
    declarations: &str,
    raw: &str,
    offset: usize,
) -> PyResult<Borrowed> {
    let p = models::borrowed::lower(actions, declarations, raw, offset)
        .map_err(PyValueError::new_err)?;
    Ok((p.source, p.origins, p.declarations, p.cells, p.replay))
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<ModelPlan>()?;
    module.add_function(wrap_pyfunction!(borrowed_actors, module)?)?;
    module.add_function(wrap_pyfunction!(worker_models, module)?)?;
    Ok(())
}
