//! Host boundary for Galaxy specialization and synthetic entry plans.
use crate::entry::EventCatalog;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::inline::{self, expressions, Helpers, Names, Sites};
use ums_galaxy::{effects::Summary, frames::recursive};

#[pyfunction]
fn action_locals(source: &str) -> PyResult<(Vec<String>, String)> {
    inline::locals::hoist(source).map_err(PyValueError::new_err)
}

#[pyfunction]
fn first_result(
    line: &str,
    kinds: HashMap<String, String>,
    temp: &str,
    indices: Names,
) -> PyResult<Option<expressions::Split>> {
    expressions::first(line, |name| kinds.get(name).cloned(), temp, &indices)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn flatten_calls(body: &str, helpers: Helpers) -> PyResult<(String, Sites)> {
    inline::expand(body, &helpers, |_, _, _, _| Ok(None)).map_err(PyValueError::new_err)
}

#[pyfunction]
fn helper_effects(graph: Vec<Summary>) -> (Names, Names, Names) {
    recursive::dependencies(graph)
}

#[pyclass(frozen)]
pub(crate) struct HelperIndex(pub(crate) recursive::HelpersIndex);

#[pymethods]
impl HelperIndex {
    #[new]
    fn new(ordinary: Helpers, context: Names, player: Helpers) -> Self {
        Self(recursive::HelpersIndex::new(ordinary, context, player))
    }
    fn plan(
        &self,
        body: &str,
        floor: u32,
        ids: recursive::Owners,
        partition: bool,
        events: &EventCatalog,
    ) -> PyResult<recursive::Plan> {
        self.0
            .plan(body, floor, ids, partition, &events.0)
            .map_err(PyValueError::new_err)
    }
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<HelperIndex>()?;
    module.add_function(wrap_pyfunction!(helper_effects, module)?)?;
    module.add("MAX_EXPANDED_BYTES", inline::LIMIT)?;
    module.add_function(wrap_pyfunction!(action_locals, module)?)?;
    module.add_function(wrap_pyfunction!(first_result, module)?)?;
    module.add_function(wrap_pyfunction!(flatten_calls, module)?)?;
    Ok(())
}
