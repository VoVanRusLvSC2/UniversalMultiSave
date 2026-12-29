//! XML mutation stays with the host. Source positions, handler gates and
//! wait inventory are all resolved by the native editor pass.
use crate::{effects::Effects, inline::HelperIndex};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::{
    frames::{
        editor::{Accepted, Job},
        gui::Edit,
    },
    inline::Sites,
};

#[pyclass]
pub(crate) struct EditorJob(pub Job);

type Compiled = (String, usize, Py<PyAny>);
type Staged = (Compiled, Vec<String>, Vec<String>);

#[pymethods]
impl EditorJob {
    #[getter]
    fn name(&self) -> &str {
        &self.0.name
    }
    #[getter]
    fn owner(&self) -> usize {
        self.0.owner
    }

    fn build(
        &mut self,
        code: &str,
        effects: &Effects,
        helpers: &HelperIndex,
        expand: &Bound<'_, PyAny>,
        compile: &Bound<'_, PyAny>,
    ) -> PyResult<Staged> {
        let job = &mut self.0;
        job.check(&effects.0, &helpers.0)
            .map_err(PyValueError::new_err)?;
        let (expanded, chain): (String, Sites) = if job.nested {
            expand.call1((&job.body,))?.extract()?
        } else {
            (job.body.clone(), vec![])
        };
        let plan = job
            .prepare(&effects.0, code, &expanded)
            .map_err(PyValueError::new_err)?;
        let compiled: Compiled = compile
            .call1((&job.name, &plan.actions, job.owner))?
            .extract()?;
        let (worker, num, fields) = &compiled;
        let actors = fields
            .bind(compile.py())
            .call_method1("get", ("actor", 0))?
            .extract()?;
        let notes = job
            .audit(code, plan, worker, *num, actors, &chain)
            .map_err(PyValueError::new_err)?;
        Ok((compiled, chain.into_iter().map(|p| p.0).collect(), notes))
    }

    fn publish(&self, worker: &str) -> PyResult<(String, String, String, Edit)> {
        let Accepted {
            uid,
            worker,
            invoke,
            edit,
        } = self.0.accept(worker).map_err(PyValueError::new_err)?;
        Ok((uid, worker, invoke, edit))
    }

    fn fallback(
        &self,
        reason: &str,
        guard: &Bound<'_, PyAny>,
    ) -> PyResult<(usize, usize, Option<Edit>, Vec<String>)> {
        let (body, n) = if self.0.body.contains("LoadUMS(") {
            (String::new(), 0usize)
        } else {
            guard.call1((&self.0.body,))?.extract()?
        };
        let (count, edit, notes) = self.0.reject(reason, body, n);
        Ok((count, n, edit, notes))
    }
}
