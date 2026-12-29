//! Native continuation storage. Only the final emission rows and the
//! evidence used by other compiler passes leave this module.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::frames::handoff::{
    stage::{self, Plans},
    Scope,
};

#[pyclass(frozen)]
pub(crate) struct PendingScope(pub(crate) Scope);
#[pymethods]
impl PendingScope {
    #[new]
    fn new(index: &Bound<'_, PyAny>, catalog: &str) -> PyResult<Self> {
        let mut scope = Scope::default();
        if index.get_item("errors")?.is_truthy()? {
            scope.invalid = true;
            return Ok(Self(scope));
        }
        for item in index.get_item("functions")?.try_iter()? {
            scope.functions.insert(item?.get_item(2)?.extract()?);
        }
        for item in index.get_item("calls")?.try_iter()? {
            scope.calls.insert(item?.get_item(3)?.extract()?);
        }
        for item in index.get_item("state")?.get_item("globals")?.try_iter()? {
            let row = item?;
            let name: String = row.get_item(0)?.extract()?;
            let ty: String = row.get_item(1)?.extract()?;
            let dimensions = if ty == "int" {
                Some(row.get_item(2)?.extract()?)
            } else {
                None
            };
            if scope.globals.insert(name, dimensions).is_some() {
                scope.invalid = true
            }
        }
        let values: serde_json::Value =
            serde_json::from_str(catalog).map_err(|e| PyValueError::new_err(e.to_string()))?;
        for (name, ty) in values["constants"]
            .as_object()
            .ok_or_else(|| PyValueError::new_err("Missing event constants"))?
        {
            if ty == "int" {
                scope.constants.insert(name.to_string());
            }
        }
        Ok(Self(scope))
    }
}

#[pyfunction]
fn index_checks(plans: Plans, owners: BTreeSet<usize>) -> PyResult<Vec<String>> {
    stage::checks(&plans, &owners).map_err(PyValueError::new_err)
}
#[pyfunction]
fn emit_staging(plans: Plans, workers: BTreeMap<usize, String>) -> PyResult<String> {
    stage::emit(&plans, &workers).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PendingScope>()?;
    module.add_function(wrap_pyfunction!(index_checks, module)?)?;
    module.add_function(wrap_pyfunction!(emit_staging, module)?)?;
    Ok(())
}
