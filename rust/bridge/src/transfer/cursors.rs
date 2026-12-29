//! Adapt the Recovery session and widget rows. Keep cursor proof decisions in Rust.
use super::live_owners::triples;
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;
use std::collections::BTreeSet;
use ums_galaxy::transfer::{ascii_json, Names};
use ums_recovery::analysis::cursors::{self, Contracts, Graph, Resolved, Sources};

#[pyfunction]
fn startup_roots(
    py: Python<'_>,
    analysis: &RecoveryAnalysis,
    source: String,
    providers: Sources,
    required: BTreeSet<String>,
) -> PyResult<Option<String>> {
    analysis
        .with(py, move |ctx| {
            ctx.dialog_roots(source, providers, required, false)
        })
        .map(|opt| opt.map(|v| ascii_json(&v)))
}

#[pyclass(frozen, module = "_ums_native")]
struct CursorLinks(Resolved);

#[pymethods]
impl CursorLinks {
    fn report(&self, used: Names) -> Option<String> {
        self.0.report(&used)
    }
}

#[pyfunction]
fn cursor_relink(
    py: Python<'_>,
    analysis: &RecoveryAnalysis,
    source: String,
    lazy: &Bound<'_, PyAny>,
    contracts: &Bound<'_, PyAny>,
) -> PyResult<Option<String>> {
    let pairs = lazy
        .try_iter()?
        .map(|row| {
            let r = row?;
            Ok((r.get_item(0)?.extract()?, r.get_item(1)?.extract()?))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let specs: Contracts = if let Ok(linked) = contracts.extract::<PyRef<'_, CursorLinks>>() {
        linked.0.contracts.clone()
    } else {
        contracts
            .try_iter()?
            .map(|entry| {
                let r = entry?;
                let spec = r.get_item(1)?;
                Ok((
                    r.get_item(0)?.extract()?,
                    (spec.get_item(0)?.extract()?, spec.get_item(1)?.extract()?),
                ))
            })
            .collect::<PyResult<Vec<_>>>()?
    };
    analysis.with(py, move |ctx| ctx.relink_widgets(source, pairs, specs))
}

#[pyfunction]
fn cursor_links(
    py: Python<'_>,
    analysis: &RecoveryAnalysis,
    source: String,
    providers: Sources,
    graph: Graph,
    external: Names,
    unresolved: Names,
) -> PyResult<Option<CursorLinks>> {
    analysis
        .with(py, move |ctx| {
            ctx.cursor_contracts(source, providers, &graph, &external, &unresolved)
        })
        .map(|opt| opt.map(CursorLinks))
}

#[pyfunction]
fn cursor_evidence(
    facts: &Bound<'_, PyAny>,
    graph: Graph,
    rows: Vec<String>,
) -> PyResult<(Vec<String>, BTreeSet<String>, Vec<String>)> {
    let sites = triples(&facts.get_item("widgetOwners")?)?;
    let mut reqs = vec![];
    for row in facts.get_item("cursorRequirements")?.try_iter()? {
        let r = row?;
        reqs.push((r.get_item(0)?.extract()?, r.get_item(1)?.extract()?));
    }
    let out = cursors::dependencies(sites, reqs, &rows, &graph);
    Ok((out.notes, out.required, out.candidates))
}

#[pyfunction]
fn cursor_library(library: &str, existing: Names, tree: &Bound<'_, PyAny>) -> PyResult<Graph> {
    let mut functions = vec![];
    let mut calls = vec![];
    for row in tree.get_item("functions")?.try_iter()? {
        functions.push(row?.get_item(2)?.extract()?);
    }
    for row in tree.get_item("calls")?.try_iter()? {
        let r = row?;
        calls.push((r.get_item(2)?.extract()?, r.get_item(3)?.extract()?));
    }
    Ok(cursors::library(library, &existing, functions, calls))
}

#[pyfunction]
fn cursor_witness(graph: Graph, name: &str) -> String {
    cursors::witness(&graph, name)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(startup_roots, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_relink, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_links, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_evidence, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_library, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_witness, module)?)
}
