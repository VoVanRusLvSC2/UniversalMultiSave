//! Control publication indices returned to the staged Python frontend.
//! Neither Python nor the cache needs a copy of the complete syntax tree.
use super::live_owners::{names, triples};
use super::subscriptions::rows;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyString};
use std::collections::HashSet;
use ums_galaxy::transfer::{
    registry::cursor::{self, Candidate, External, Flow, Types, Workers},
    Names,
};

fn candidate(row: &Bound<'_, PyAny>, symbols: &Bound<'_, PyAny>) -> PyResult<Candidate> {
    Ok(Candidate {
        site: row.get_item(0)?.extract()?,
        kind: row.get_item(1)?.extract()?,
        symbols: names(symbols)?,
    })
}
fn flow_rows(input: &Bound<'_, PyAny>) -> PyResult<Vec<Candidate>> {
    input
        .try_iter()?
        .map(|pair| {
            let pair = pair?;
            candidate(&pair.get_item(0)?, &pair.get_item(1)?)
        })
        .collect()
}
fn indices(seq: &Bound<'_, PyAny>) -> PyResult<Vec<usize>> {
    seq.try_iter()?
        .map(|value| value?.get_item(0)?.extract())
        .collect()
}

fn scope<'a>(external: &'a Bound<'_, PyAny>) -> PyResult<External<'a>> {
    if external.is_instance_of::<PyString>() {
        Ok(External::Source(external.extract()?))
    } else {
        Ok(External::Symbols(names(external)?))
    }
}

#[pyfunction]
fn cursor_claims(
    facts: &Bound<'_, PyAny>,
    external: &Bound<'_, PyAny>,
    guarded: &Bound<'_, PyAny>,
) -> PyResult<(Vec<usize>, Names)> {
    let mut required = HashSet::new();
    for row in rows(facts, "cursorRequirements")?.try_iter()? {
        let row = row?;
        if row.get_item(1)?.is_truthy()? {
            required.insert(row.get_item(0)?.extract()?);
        }
    }
    let flow = Flow {
        sites: triples(&rows(facts, "widgetOwners")?)?,
        pending: flow_rows(&rows(facts, "flowControls")?)?,
        known: indices(&rows(facts, "rawControls")?)?,
        origins: indices(&rows(facts, "cursorCandidates")?)?
            .into_iter()
            .collect(),
        required,
        guarded: names(guarded)?,
    };
    flow.classify(&scope(external)?)
        .map_err(PyValueError::new_err)
}

type Imports = (Types, Vec<(String, usize)>);
#[pyfunction]
fn registered_imports(facts: &Bound<'_, PyAny>, outside: &Bound<'_, PyAny>) -> PyResult<Imports> {
    let sites = triples(&rows(facts, "widgetOwners")?)?;
    let lists = rows(facts, "registeredLists")?
        .try_iter()?
        .map(|row| {
            let row = row?;
            candidate(&row, &row.get_item(2)?)
        })
        .collect::<PyResult<Vec<_>>>()?;
    let dispatch = flow_rows(&rows(facts, "dispatchControls")?)?;
    let imports = cursor::registered(&sites, &lists, &dispatch, &scope(outside)?)
        .map_err(PyValueError::new_err)?;
    Ok((imports.types, imports.lists))
}

#[pyfunction]
fn worker_imports(facts: &Bound<'_, PyAny>) -> PyResult<(Vec<usize>, Types)> {
    let records = rows(facts, "workerEffects")?
        .try_iter()?
        .map(|row| {
            let row = row?;
            Ok((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?))
        })
        .collect::<PyResult<_>>()?;
    let workers = Workers {
        borrowed: names(&rows(facts, "borrowedOnly")?)?,
        invalid: names(&rows(facts, "invalidWrites")?)?,
        destroyed: names(&rows(facts, "destroyed")?)?,
        records,
    };
    Ok(workers.select(&triples(&rows(facts, "widgetOwners")?)?))
}
#[pyfunction]
fn list_prefixes(
    facts: &Bound<'_, PyAny>,
    fields: &Bound<'_, PyAny>,
    external: &Bound<'_, PyAny>,
) -> PyResult<std::collections::HashMap<String, Vec<String>>> {
    let mut lists = vec![];
    for item in rows(facts, "registeredLists")?.try_iter()? {
        let r = item?;
        lists.push(cursor::Prefix {
            source: candidate(&r, &r.get_item(2)?)?,
            labels: r.get_item(3)?.extract()?,
            selected: r.get_item(4)?.extract()?,
            offset: if r.len()? > 5 {
                r.get_item(5)?.extract()?
            } else {
                0
            },
        });
    }
    if lists.is_empty() {
        return Ok(Default::default());
    }
    let owners = triples(&rows(facts, "widgetOwners")?)?;
    let registrations = rows(facts, "registrations")?
        .try_iter()?
        .map(|r| r?.get_item(0)?.extract())
        .collect::<PyResult<_>>()?;
    cursor::prefixes(
        &owners,
        registrations,
        &names(fields)?,
        lists,
        &scope(external)?,
    )
    .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(list_prefixes, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_claims, module)?)?;
    module.add_function(wrap_pyfunction!(registered_imports, module)?)?;
    module.add_function(wrap_pyfunction!(worker_imports, module)?)?;
    Ok(())
}
