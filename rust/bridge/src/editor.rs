//! Bridge the remaining recursive worker emitter. Never hold the Recovery
//! session lock while invoking a worker, which can run its own AST queries.
use crate::{effects::Effects, inline::HelperIndex, queries::analysis::RecoveryAnalysis};
use pyo3::{
    exceptions::{PyRecursionError, PyValueError},
    prelude::*,
    types::PyDict,
};
use ums_galaxy::{
    frames::{
        allocation::Counts,
        editor::{Candidates, Job},
        registrations::Names,
    },
    inline::Sites,
};
use ums_map::gui::{
    dispatch::{Batch, Worker},
    transaction::Patch,
};

type Staged = (String, usize, Counts, Sites, Vec<String>);
type ResultSet = (
    String,
    Vec<Patch>,
    Vec<Worker>,
    Vec<String>,
    usize,
    usize,
    Vec<String>,
);

struct Host<'a, 'py> {
    effects: &'a Effects,
    helpers: &'a Bound<'py, HelperIndex>,
    recursion: &'a Bound<'py, PyAny>,
    compile: &'a Bound<'py, PyAny>,
}

impl Host<'_, '_> {
    fn build(&self, job: &mut Job, code: &str) -> PyResult<Staged> {
        let effects = &self.effects.0;
        job.check(effects, &self.helpers.get().0)
            .map_err(PyValueError::new_err)?;
        let (expanded, chain): (String, Sites) = if job.nested {
            self.recursion
                .call_method1("expand", (&job.body, self.helpers))?
                .extract()?
        } else {
            (job.body.clone(), vec![])
        };
        let plan = job
            .prepare(effects, code, &expanded)
            .map_err(PyValueError::new_err)?;
        let (worker, num, fields): (String, usize, Bound<'_, PyDict>) = self
            .compile
            .call1((&job.name, &plan.actions, job.owner))?
            .extract()?;
        // Keep the declaration order used by the frame schema and Galaxy emitter.
        let fields = fields
            .iter()
            .map(|(key, value)| Ok((key.extract()?, value.extract()?)))
            .collect::<PyResult<Counts>>()?;
        let actors = fields
            .iter()
            .find(|(key, _)| key == "actor")
            .map_or(0, |(_, n)| *n);
        let notes = job
            .audit(code, plan, &worker, num, actors, &chain)
            .map_err(PyValueError::new_err)?;
        Ok((worker, num, fields, chain, notes))
    }

    fn emit(&self, mut job: Job, code: &str, batch: &mut Batch) -> PyResult<()> {
        let py = self.compile.py();
        // Expansion alone allocates recursive owners. Restore their original
        // order on failure before assigning the next handler's children.
        let prior = if job.nested {
            Some(
                self.recursion
                    .getattr("entries")?
                    .downcast_into::<PyDict>()?
                    .copy()?,
            )
        } else {
            None
        };
        match self.build(&mut job, code) {
            Ok((worker, count, widths, chain, notes)) => {
                batch.accept(job, &worker, count, widths, chain, notes)
            }
            Err(err)
                if err.is_instance_of::<PyValueError>(py)
                    || err.is_instance_of::<PyRecursionError>(py) =>
            {
                if let Some(previous) = prior {
                    self.recursion.setattr("entries", previous)?;
                }
                let reason = err.value(py).str()?.to_string();
                batch.reject(job, &reason)
            }
            Err(err) => return Err(err),
        }
        .map_err(PyValueError::new_err)
    }
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
pub fn compile_editor<'py>(
    tree: &RecoveryAnalysis,
    effects: &Effects,
    helpers: &Bound<'py, HelperIndex>,
    code: &str,
    names: Vec<String>,
    identifiers: Names,
    film: bool,
    includes: Vec<String>,
    document: &Bound<'py, PyAny>,
    recursion: &Bound<'py, PyAny>,
    compile: &Bound<'py, PyAny>,
) -> PyResult<ResultSet> {
    let py = compile.py();
    let index = &helpers.get().0;
    let candidates = py
        .allow_threads(|| Candidates::scan(&effects.0, code, &names, identifiers, index))
        .map_err(PyValueError::new_err)?;
    let spans = if candidates.needs_tree() {
        tree.with(py, |a| a.editor_preambles(code))?
    } else {
        vec![]
    };
    let (jobs, libraries) = py
        .allow_threads(|| candidates.jobs(film, spans))
        .map_err(PyValueError::new_err)?;
    let xml: Option<String> = if jobs.is_empty() {
        None
    } else {
        Some(document.call0()?.extract()?)
    };
    let mut batch = py
        .allow_threads(|| Batch::new(xml.as_deref(), &names))
        .map_err(PyValueError::new_err)?;
    drop(xml);
    let host = Host {
        effects,
        helpers,
        recursion,
        compile,
    };
    for job in jobs {
        host.emit(job, code, &mut batch)?;
    }
    let entries = recursion.getattr("entries")?.downcast_into::<PyDict>()?;
    let recursive = entries
        .iter()
        .map(|(key, value)| Ok((key.extract()?, value.get_item(0)?.extract()?)))
        .collect::<PyResult<Vec<_>>>()?;
    let (source, edits, out) = tree.with(py, move |a| {
        batch.finish(a, code, &includes, recursive, libraries)
    })?;
    Ok((
        source,
        edits.patches(),
        out.workers,
        out.blocked,
        out.guarded,
        out.skipped,
        out.notes,
    ))
}
