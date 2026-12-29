//! The host supplies Recovery identities, while Rust owns the emitted
//! journal and the independent verification of the packed implementation.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::transfer::{
    art_order::{self, Children, Member},
    registry::packed,
    Names,
};

#[pyfunction]
fn art_history(count: usize, families: bool) -> String {
    art_order::history(count, families)
}
#[pyfunction]
fn art_dispatch(members: Vec<Member>, families: bool) -> String {
    art_order::order(&members, families)
}
#[pyfunction]
fn family_journal(members: Vec<Member>, children: Children) -> PyResult<Vec<String>> {
    art_order::family(&members, &children).map_err(PyValueError::new_err)
}
#[pyfunction]
fn art_certify(pending: HashMap<String, usize>, paths: Names) -> Vec<(usize, String)> {
    art_order::certify(pending, paths)
}
#[pyfunction]
fn art_fingerprint(words: Vec<String>) -> String {
    art_order::fingerprint(&words.iter().map(String::as_str).collect::<Vec<_>>())
}
#[pyfunction]
fn verify_private_windows(py: Python<'_>, words: Vec<String>, rows: Vec<String>) -> PyResult<()> {
    py.allow_threads(|| {
        let refs = words.iter().map(String::as_str).collect::<Vec<_>>();
        packed::private::verify(&refs, &rows)
    })
    .map_err(PyValueError::new_err)
}

use std::collections::HashSet;
use ums_galaxy::transfer::{pair_history, Routes};
#[pyfunction]
fn pair_publication(path: &str, axis: &str) -> String {
    pair_history::publication(path, axis)
}
#[pyfunction]
fn pair_journal(plans: pair_history::Plans) -> PyResult<Vec<String>> {
    pair_history::render(plans).map_err(PyValueError::new_err)
}
#[pyfunction]
fn pair_sites(
    py: Python<'_>,
    source: &str,
    pairs: Routes,
    getters: pair_history::Getters,
    calls: HashMap<usize, usize>,
    occupied: HashSet<usize>,
) -> PyResult<pair_history::Sites> {
    py.allow_threads(|| pair_history::sites(source, pairs, getters, calls, occupied))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn recipe_matches(body: Vec<String>, digest: &str, packed: bool) -> bool {
    art_order::matches(
        &body.iter().map(String::as_str).collect::<Vec<_>>(),
        digest,
        packed,
    )
}
#[pyfunction]
fn verify_builders(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    packed_script: bool,
) -> PyResult<()> {
    py.allow_threads(|| {
        let refs = words.iter().map(String::as_str).collect::<Vec<_>>();
        packed::builders::verify(&refs, &rows, packed_script)
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_builder_inputs(words: Vec<String>, rows: Vec<String>) -> PyResult<()> {
    let refs = words.iter().map(String::as_str).collect::<Vec<_>>();
    packed::builders::inputs(&refs, &rows).map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_scroll_windows(
    words: Vec<String>,
    rows: Vec<String>,
    packed_script: bool,
) -> PyResult<()> {
    let refs = words.iter().map(String::as_str).collect::<Vec<_>>();
    packed::builders::scroll(&refs, &rows, packed_script).map_err(PyValueError::new_err)
}
#[pyfunction]
fn parked_workers(
    py: Python<'_>,
    source: &str,
    questions: Vec<packed::parked::Question>,
) -> PyResult<Vec<Option<String>>> {
    py.allow_threads(|| packed::parked::workers(source, questions))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_list_rows(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    fields: Names,
    children: Names,
) -> PyResult<()> {
    py.allow_threads(|| {
        let refs = words.iter().map(String::as_str).collect::<Vec<_>>();
        packed::lists::verify(&refs, &rows, fields, children)
    })
    .map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(art_history, module)?)?;
    module.add_function(wrap_pyfunction!(art_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(family_journal, module)?)?;
    module.add_function(wrap_pyfunction!(art_certify, module)?)?;
    module.add_function(wrap_pyfunction!(art_fingerprint, module)?)?;
    module.add_function(wrap_pyfunction!(verify_private_windows, module)?)?;
    module.add("HISTORY_KINDS", art_order::HISTORY_KINDS.to_vec())?;
    module.add_function(wrap_pyfunction!(pair_publication, module)?)?;
    module.add_function(wrap_pyfunction!(pair_journal, module)?)?;
    module.add_function(wrap_pyfunction!(pair_sites, module)?)?;
    module.add_function(wrap_pyfunction!(recipe_matches, module)?)?;
    module.add_function(wrap_pyfunction!(verify_builders, module)?)?;
    module.add_function(wrap_pyfunction!(verify_builder_inputs, module)?)?;
    module.add_function(wrap_pyfunction!(verify_scroll_windows, module)?)?;
    module.add_function(wrap_pyfunction!(parked_workers, module)?)?;
    module.add_function(wrap_pyfunction!(verify_list_rows, module)?)?;
    Ok(())
}
