//! Native continuation storage. Only the final emission rows and the
//! evidence used by other compiler passes leave this module.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ums_galaxy::{
    frames::{
        continuation::{emit::Handoffs, Program, Row},
        handoff::{
            stage::{self, Case, Plans},
            Inputs, Pending, Scope,
        },
        resume::Profiles,
    },
    liveness::{locals::Pair, Live},
};

#[pyclass(frozen)]
struct PendingScope(Scope);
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

#[pyclass]
pub struct WaitTree(pub Program, pub Pending);
#[pymethods]
impl WaitTree {
    #[getter]
    fn rows(&self) -> Vec<Row> {
        self.0.rows.clone()
    }
    #[getter]
    fn movies(&self) -> Vec<(usize, String)> {
        self.0.movies.clone()
    }
    #[getter]
    fn profiles(&self) -> Profiles {
        self.1.profiles.clone()
    }
    #[getter]
    fn profile_label(&self) -> Option<String> {
        self.1.label.clone()
    }
    #[getter]
    fn targets(&self) -> Vec<(usize, (String, bool))> {
        self.1.targets.clone()
    }
    #[getter]
    fn operands(&self) -> Live {
        self.1
            .items
            .iter()
            .map(|(pc, row)| (*pc, row.2.clone()))
            .collect()
    }
    fn handoffs(&self, staged: bool) -> Handoffs {
        self.1
            .items
            .iter()
            .map(|(pc, row)| (*pc, (row.0, (!staged).then(|| row.1.clone()))))
            .collect()
    }
    fn pending(
        &mut self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        scope: &PendingScope,
        code: &str,
        context: Pair,
        scalars: Vec<Pair>,
    ) -> PyResult<()> {
        let (decl, name) = context;
        let input = Inputs {
            scope: &scope.0,
            declarations: &decl,
            scalars: &scalars,
        };
        self.1 = ast.with(py, |a| a.pending(&mut self.0, code, &name, input))?;
        Ok(())
    }
    fn staged(
        &self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        slots: HashMap<String, String>,
        body: &str,
    ) -> PyResult<Vec<Case>> {
        ast.with(py, |a| a.staged(&self.1, &slots, body))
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
