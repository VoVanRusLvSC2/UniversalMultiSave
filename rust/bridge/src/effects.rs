//! Translate Recovery tuples at the boundary. Source slicing stays with the host.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use ums_galaxy::effects::{self, Declaration, OwnedCall, Range, Site, Summary};

use crate::{handoff::WaitTree, queries::analysis::RecoveryAnalysis};
use ums_galaxy::frames::{
    accounting::{self, Inventory, Worker},
    allocation::Lines,
    continuation,
    recursive::inventory,
};
type Lowered = (Vec<String>, String, Vec<(String, String)>, bool);
type Input = (Vec<Declaration>, Vec<OwnedCall>);
type Output = (
    String,
    String,
    Range,
    Range,
    usize,
    usize,
    Vec<Site>,
    Vec<Site>,
);

#[pyclass(frozen)]
pub struct Effects(effects::Effects);

#[pymethods]
impl Effects {
    #[new]
    fn new(waits: Vec<String>) -> Self {
        Self(effects::Effects::new(waits))
    }

    fn helper_graph(
        &self,
        ast: &RecoveryAnalysis,
        map: (String, Option<Input>),
        includes: (String, Option<Input>),
        dimensions: &Bound<'_, PyAny>,
        libraries: Vec<inventory::Named>,
        dependencies: &Bound<'_, PyAny>,
    ) -> PyResult<crate::inline::HelperIndex> {
        let py = dependencies.py();
        let candidates = py
            .allow_threads(|| {
                inventory::Candidates::collect(&self.0, (&map.0, map.1), (&includes.0, includes.1))
            })
            .map_err(PyValueError::new_err)?;
        let globals = if candidates.needs_dimensions() {
            dimensions.call0()?.extract()?
        } else {
            Default::default()
        };
        let graph = py
            .allow_threads(|| candidates.resolve(&globals, libraries))
            .map_err(PyValueError::new_err)?;
        let mut definitions = crate::transfer::readers::definitions_from(dependencies)?;
        definitions.extend(graph.readers);
        let readers = ast.with(py, move |a| a.map_readers(definitions))?;
        Ok(crate::inline::HelperIndex(
            graph.index,
            graph.ordered,
            graph.blocked,
            readers,
        ))
    }
    fn handlers(
        &self,
        source: &str,
        names: Vec<String>,
        identifiers: std::collections::HashSet<String>,
        helpers: &crate::inline::HelperIndex,
    ) -> PyResult<ums_galaxy::frames::handlers::Inventory> {
        ums_galaxy::frames::handlers::handlers(&self.0, source, &names, identifiers, &helpers.0)
            .map_err(PyValueError::new_err)
    }
    fn lower_worker(
        &self,
        py: Python<'_>,
        ast: &RecoveryAnalysis,
        actions: &str,
        body: &str,
        film: bool,
    ) -> PyResult<Lowered> {
        let out = ast.with(py, |a| a.lower_worker(&self.0, actions, body, film))?;
        Ok((out.inline, out.actions, out.parked, out.direct_timer))
    }
    fn validate_suspensions(&self, actions: &str, film: bool) -> PyResult<()> {
        ums_galaxy::frames::barriers::validate(&self.0, actions, film)
            .map_err(PyValueError::new_err)
    }
    fn verify_suspensions(&self, actions: &str, sites: usize) -> PyResult<()> {
        ums_galaxy::frames::barriers::verify(&self.0, actions, sites).map_err(PyValueError::new_err)
    }
    fn wait_inventory(&self, source: &str, film: bool) -> PyResult<(usize, usize, usize)> {
        let v = accounting::inventory(&self.0, source, film).map_err(PyValueError::new_err)?;
        Ok((v.waits, v.films, v.barriers))
    }
    #[staticmethod]
    fn bookmark_count(code: &str, handle: &str) -> PyResult<usize> {
        accounting::bookmarks(code, handle).map_err(PyValueError::new_err)
    }
    #[staticmethod]
    fn worker_notes(
        code: &str,
        worker: &str,
        name: &str,
        counts: (usize, usize, usize),
        details: (usize, usize, usize, usize, bool),
    ) -> PyResult<(Vec<String>, Vec<String>)> {
        let (waits, films, barriers) = counts;
        let (owner, sites, actors, converted, inlined) = details;
        let input = Worker {
            name,
            owner,
            sites,
            actors,
            converted,
            inlined,
        };
        let audit = accounting::audit(
            code,
            worker,
            input,
            Inventory {
                waits,
                films,
                barriers,
            },
        )
        .map_err(PyValueError::new_err)?;
        Ok((audit.before_calls, audit.after_calls))
    }
    #[staticmethod]
    fn verify_parking(py: Python<'_>, source: &str) -> PyResult<usize> {
        py.allow_threads(|| ums_galaxy::frames::parking::verify(source))
            .map_err(PyValueError::new_err)
    }
    fn entry_only_timer(&self, source: &str) -> PyResult<bool> {
        ums_galaxy::frames::entry::direct_timer(source, &self.0).map_err(PyValueError::new_err)
    }
    fn wait_tree(
        &self,
        py: Python<'_>,
        source: &str,
        ast: &RecoveryAnalysis,
    ) -> PyResult<(WaitTree, usize, Lines, Lines)> {
        let banks = ast.with(py, |a| a.bank_barriers(source))?;
        let mut p = py
            .allow_threads(|| continuation::lower(source, &banks, &self.0))
            .map_err(PyValueError::new_err)?;
        let sites = p
            .rows
            .iter()
            .filter(|(_, tag, args)| {
                !args.is_empty() && matches!(tag.as_str(), "barrier" | "join" | "dialogue")
            })
            .count();
        self.verify_suspensions(source, sites)?;
        let n = p.count;
        let sleeps = std::mem::take(&mut p.sleeps);
        let banks = std::mem::take(&mut p.banks);
        Ok((WaitTree(p, Default::default()), n, sleeps, banks))
    }

    fn player_loops(
        &self,
        py: Python<'_>,
        actions: &str,
        source: &str,
    ) -> PyResult<(String, Vec<String>)> {
        py.allow_threads(|| ums_galaxy::frames::players::lower(&self.0, actions, source))
            .map_err(PyValueError::new_err)
    }

    fn wait_calls(&self, source: &str) -> PyResult<Vec<Site>> {
        self.0.wait_calls(source).map_err(PyValueError::new_err)
    }

    #[pyo3(signature=(source, recovery=None))]
    fn functions(&self, source: &str, recovery: Option<Input>) -> PyResult<Vec<Output>> {
        let results = self
            .0
            .functions(source, recovery)
            .map_err(PyValueError::new_err)?;
        Ok(results
            .into_iter()
            .map(|f| {
                (
                    f.name,
                    f.kind,
                    f.arguments,
                    f.body,
                    f.line,
                    f.start,
                    f.calls,
                    f.waits,
                )
            })
            .collect())
    }
}

#[pyfunction]
pub fn suspending(definitions: Vec<Summary>) -> std::collections::HashSet<String> {
    effects::suspending(&definitions)
}

use ums_galaxy::triggers::Registration;

#[pyfunction]
#[pyo3(signature=(source, suspenders, recovery=None))]
pub fn custom_entries(
    source: &str,
    suspenders: std::collections::HashSet<String>,
    recovery: Option<Vec<Registration>>,
) -> PyResult<Vec<Registration>> {
    ums_galaxy::triggers::entries(source, &suspenders, recovery).map_err(PyValueError::new_err)
}
