//! Host boundary for Galaxy specialization and synthetic entry plans.
use crate::entry::EventCatalog;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::frames::recursive;
use ums_galaxy::inline::{self, expressions, Helpers, Names, Sites};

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
fn flatten_calls(body: &str, helpers: &Bound<'_, PyAny>) -> PyResult<(String, Sites)> {
    let expand = |map: &Helpers| {
        inline::expand(body, map, |_, _, _, _| Ok(None)).map_err(PyValueError::new_err)
    };
    if let Ok(index) = helpers.extract::<PyRef<'_, HelperIndex>>() {
        return expand(index.0.definitions(false));
    }
    expand(&helpers.extract()?)
}

// The host only needs the keys for callback selection. Keep the actual helper
// bodies in the native index until explicitly requested by a diagnostic.
#[pyclass(frozen)]
pub(crate) struct HelperIndex(
    pub(crate) recursive::HelpersIndex,
    pub(crate) Vec<String>,
    #[pyo3(get, name = "blocked")] pub(crate) Names,
    #[pyo3(get, name = "region_readers")] pub(crate) Names,
);

#[pymethods]
impl HelperIndex {
    fn keys(&self) -> Vec<String> {
        self.1.clone()
    }

    fn items(&self) -> Vec<recursive::inventory::Named> {
        let map = self.0.definitions(false);
        self.1.iter().map(|k| (k.clone(), map[k].clone())).collect()
    }
    fn __len__(&self) -> usize {
        self.1.len()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pyo3::types::PyList::new(py, &self.1)?.call_method0("__iter__")
    }
    fn __contains__(&self, key: &str) -> bool {
        self.0.definitions(false).contains_key(key)
    }
    fn __getitem__(&self, key: &str) -> PyResult<inline::Definition> {
        self.0
            .definitions(false)
            .get(key)
            .cloned()
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(key.to_string()))
    }

    #[getter]
    fn contextual(&self) -> Names {
        self.0.contextual().clone()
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
    module.add("MAX_EXPANDED_BYTES", inline::LIMIT)?;
    module.add_function(wrap_pyfunction!(action_locals, module)?)?;
    module.add_function(wrap_pyfunction!(first_result, module)?)?;
    module.add_function(wrap_pyfunction!(flatten_calls, module)?)?;
    Ok(())
}
