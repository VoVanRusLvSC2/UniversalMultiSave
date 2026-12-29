//! Bind packed owner verification to immutable token objects from this
//! invocation. No caller-supplied delimiter or body offsets are trusted.
use pyo3::{exceptions::PyValueError, prelude::*, types::PyList};
use std::collections::{HashMap, HashSet};
use ums_galaxy::transfer::registry::packed::owners;
use ums_galaxy::transfer::{registry::packed::owners::Inventory, Names, Routes};

type Verified = (
    usize,
    bool,
    HashMap<String, usize>,
    HashMap<String, (String, String, String)>,
    Routes,
    Routes,
);

#[pyfunction]
fn verify_indexed_families(
    py: Python<'_>,
    stream: &Bound<'_, PyAny>,
    rows: Vec<String>,
) -> PyResult<usize> {
    if !rows
        .iter()
        .any(|r| r.starts_with("IndexedWidget48\t") || r.starts_with("IndexedImageCheck49\t"))
    {
        return Ok(0);
    }
    let tokens: Vec<Py<crate::Token>> = stream.extract()?;
    py.allow_threads(|| {
        let words: Vec<_> = tokens.iter().map(|t| t.get().text.as_str()).collect();
        ums_galaxy::transfer::registry::packed::indexed::verify(&words, &rows)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_owners(
    py: Python<'_>,
    stream: &Bound<'_, PyAny>,
    rows: Vec<String>,
    proven: Names,
    repairs: HashSet<usize>,
) -> PyResult<Verified> {
    let tokens: Vec<Py<crate::Token>> = stream.extract()?;
    let result = py
        .allow_threads(|| {
            let words: Vec<_> = tokens.iter().map(|t| t.get().text.as_str()).collect();
            Inventory::verify(&words, &rows, &proven, &repairs)
        })
        .map_err(PyValueError::new_err)?;
    Ok((
        result.count,
        result.active,
        result.roots,
        result.raw,
        result.split,
        result.guarded,
    ))
}
#[pyfunction]
fn verify_cursor_owner(
    words: &Bound<'_, PyList>,
    rows: Vec<String>,
    guarded: Routes,
) -> PyResult<()> {
    if guarded.is_empty() && !rows.iter().any(|r| r.starts_with("CursorOwner49\t")) {
        return Ok(());
    }
    let objects: Vec<_> = words.iter().collect();
    let text = objects
        .iter()
        .map(|t| t.extract::<&str>())
        .collect::<PyResult<Vec<_>>>()?;
    owners::verify_cursor(&text, &rows, &guarded).map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_branch_order(words: &Bound<'_, PyList>, rows: Vec<String>) -> PyResult<HashSet<usize>> {
    if !rows
        .iter()
        .any(|r| r.starts_with("BranchOwner49\t") || r.starts_with("BranchRun49\t"))
    {
        return Ok(HashSet::new());
    }
    let objects: Vec<_> = words.iter().collect();
    let text = objects
        .iter()
        .map(|t| t.extract::<&str>())
        .collect::<PyResult<Vec<_>>>()?;
    owners::branches::verify(&text, &rows).map_err(PyValueError::new_err)
}
#[pyfunction]
fn normalized_owner(words: Vec<String>) -> String {
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    owners::normalized(&words)
}
#[pyfunction]
fn emit_window_slots(
    rows: &Bound<'_, PyAny>,
    windows: Names,
) -> PyResult<(Vec<String>, Vec<String>)> {
    Ok(ums_galaxy::transfer::window_slots::emit(
        &super::fields(rows)?,
        &windows,
    ))
}
#[pyfunction]
fn verify_window_slots(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    roots: Names,
    paths: Names,
) -> PyResult<()> {
    py.allow_threads(|| {
        let tokens: Vec<_> = words.iter().map(String::as_str).collect();
        owners::slots::verify(&tokens, &rows, &roots, &paths)
    })
    .map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify_cursor_owner, module)?)?;
    module.add_function(wrap_pyfunction!(verify_branch_order, module)?)?;
    module.add_function(wrap_pyfunction!(emit_window_slots, module)?)?;
    module.add_function(wrap_pyfunction!(verify_window_slots, module)?)?;
    module.add_function(wrap_pyfunction!(normalized_owner, module)?)?;
    module.add_function(wrap_pyfunction!(verify_owners, module)?)?;
    module.add_function(wrap_pyfunction!(verify_indexed_families, module)?)?;
    Ok(())
}
