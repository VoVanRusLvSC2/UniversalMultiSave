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
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(art_history, module)?)?;
    module.add_function(wrap_pyfunction!(art_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(family_journal, module)?)?;
    module.add_function(wrap_pyfunction!(art_certify, module)?)?;
    module.add_function(wrap_pyfunction!(art_fingerprint, module)?)?;
    module.add_function(wrap_pyfunction!(verify_private_windows, module)?)?;
    Ok(())
}
