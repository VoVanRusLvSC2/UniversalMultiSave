use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{registry::packed, staged, Names, Routes};

#[pyfunction]
fn verify_staged_children(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    built: packed::staged::Parents,
) -> PyResult<()> {
    py.allow_threads(|| {
        let refs: Vec<_> = words.iter().map(String::as_str).collect();
        packed::staged::verify(&refs, &rows, &built)
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn staged_routes(
    facts: Vec<staged::Candidate>,
    edges: Vec<staged::Edge>,
    parents: Routes,
    triggers: Routes,
    occupied: Names,
) -> Vec<staged::Selected> {
    staged::select(facts, edges, &parents, &triggers, occupied)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify_staged_children, module)?)?;
    module.add_function(wrap_pyfunction!(staged_routes, module)?)?;
    Ok(())
}
