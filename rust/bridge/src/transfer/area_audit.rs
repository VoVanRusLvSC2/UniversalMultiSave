//! The caller already has a cached Recovery tree. Extract only documented
//! lookup and registration rows and keep the original scalar offsets.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::{BTreeSet, HashSet};
use ums_galaxy::transfer::region_arguments;
use ums_recovery::analysis::region_diagnostics as diag;

fn names(tree: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    tree.get_item("functions")?
        .try_iter()?
        .map(|f| f?.get_item(2)?.extract())
        .collect()
}
#[pyfunction]
fn region_diagnostics(
    path: &str,
    tree: &Bound<'_, PyAny>,
    ids: Vec<i64>,
    labels: Vec<String>,
) -> PyResult<String> {
    if ids.is_empty() || tree.get_item("errors")?.is_truthy()? {
        return Ok(String::new());
    }
    let mut lookups = vec![];
    for item in tree
        .call_method1("get", ("regionLookups", Vec::<String>::new()))?
        .try_iter()?
    {
        let row = item?;
        let owner = row.get_item(0)?.extract::<usize>().ok();
        let listener = if row.len()? > 4 {
            Some(row.get_item(4)?.extract()?)
        } else {
            None
        };
        lookups.push((
            owner,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
            row.get_item(3)?.extract()?,
            listener,
        ));
    }
    if lookups.is_empty() {
        return Ok(String::new());
    }
    Ok(diag::lookups(
        path,
        &names(tree)?,
        lookups,
        HashSet::from_iter(ids),
        HashSet::from_iter(labels),
    ))
}

#[pyfunction]
fn startup_event_diagnostics(
    path: &str,
    source: &str,
    tree: &Bound<'_, PyAny>,
    analysis: &RecoveryAnalysis,
) -> PyResult<String> {
    if !source.contains("InitMap") || tree.get_item("errors")?.is_truthy()? {
        return Ok(String::new());
    }
    let functions = names(tree)?;
    let mut calls = vec![];
    for item in tree.get_item("calls")?.try_iter()? {
        let row = item?;
        let name = row.get_item(3)?;
        let text = name.extract::<&str>()?;
        if !text.starts_with("TriggerAddEvent") && !text.starts_with("Event") {
            continue;
        }
        let Ok(owner) = row.get_item(2)?.extract::<usize>() else {
            continue;
        };
        calls.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            owner,
            text.to_owned(),
            row.get_item(4)?.extract()?,
        ));
    }
    analysis.with(tree.py(), move |reader| {
        reader.startup_diagnostics(path, source, &functions, calls)
    })
}

#[pyfunction]
fn region_motion_ids(
    py: Python<'_>,
    sources: Vec<String>,
    ids: Vec<i64>,
    analysis: &RecoveryAnalysis,
) -> PyResult<Vec<i64>> {
    analysis.with(py, move |reader| {
        reader.motion_ids(&sources, BTreeSet::from_iter(ids))
    })
}

#[pyfunction]
fn verify_region_arguments(py: Python<'_>, words: Vec<String>, rows: Vec<String>) -> PyResult<()> {
    py.allow_threads(move || {
        let w = words.iter().map(String::as_str).collect::<Vec<_>>();
        region_arguments::verify(&w, &rows)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn scope_region(path: &str, ids: &str) -> PyResult<String> {
    use ums_galaxy::{keys::binding_key, transfer::region_helpers};
    region_helpers::scope(path, &binding_key(path, "region"), ids).map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_scopes(py: Python<'_>, words: Vec<String>, rows: Vec<String>) -> PyResult<()> {
    py.allow_threads(move || {
        let w = words.iter().map(String::as_str).collect::<Vec<_>>();
        ums_galaxy::transfer::region_helpers::audit::verify_scopes(&w, &rows)
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction(signature=(words,rows,manifest=None))]
fn verify_mixed_regions(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    manifest: Option<Vec<i64>>,
) -> PyResult<()> {
    py.allow_threads(move || {
        let w = words.iter().map(String::as_str).collect::<Vec<_>>();
        let ids = manifest.map(BTreeSet::from_iter);
        ums_galaxy::transfer::region_helpers::audit::verify_mixed(&w, &rows, ids.as_ref())
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction(signature=(words, rows, motion, manifest=None))]
fn verify_region_inventory(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    motion: bool,
    manifest: Option<Vec<i64>>,
) -> PyResult<usize> {
    use ums_galaxy::transfer::region_helpers::identities;
    py.allow_threads(move || {
        let w = words.iter().map(String::as_str).collect::<Vec<_>>();
        let ids = manifest.map(BTreeSet::from_iter);
        let audit = if motion {
            identities::motion
        } else {
            identities::startup
        };
        audit(&w, &rows, ids.as_ref())
    })
    .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(region_diagnostics, module)?)?;
    module.add_function(wrap_pyfunction!(startup_event_diagnostics, module)?)?;
    module.add_function(wrap_pyfunction!(region_motion_ids, module)?)?;
    module.add_function(wrap_pyfunction!(verify_region_arguments, module)?)?;
    module.add_function(wrap_pyfunction!(verify_region_inventory, module)?)?;
    module.add_function(wrap_pyfunction!(verify_scopes, module)?)?;
    module.add_function(wrap_pyfunction!(verify_mixed_regions, module)?)?;
    module.add_function(wrap_pyfunction!(scope_region, module)?)?;
    Ok(())
}
