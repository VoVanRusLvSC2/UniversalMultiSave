//! Borrow immutable lexer tokens while Rust verifies the packed UI.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::registry::packed::workers;

#[pyfunction]
fn verify_selections(
    py: Python<'_>,
    stream: Vec<Py<crate::Token>>,
    rows: Vec<String>,
) -> PyResult<usize> {
    py.allow_threads(|| {
        let words: Vec<_> = stream.iter().map(|t| t.get().text.as_str()).collect();
        ums_galaxy::transfer::registry::packed::selections::verify(&words, &rows)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_image_cells(
    py: Python<'_>,
    stream: Vec<Py<crate::Token>>,
    rows: Vec<String>,
    packed: bool,
) -> PyResult<()> {
    py.allow_threads(|| {
        let words: Vec<_> = stream.iter().map(|t| t.get().text.as_str()).collect();
        ums_galaxy::transfer::registry::packed::images::verify(&words, &rows, packed)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_wait_ui(
    py: Python<'_>,
    stream: &Bound<'_, PyAny>,
    rows: Vec<String>,
    mode: &str,
) -> PyResult<workers::Totals> {
    let tokens: Vec<Py<crate::Token>> = stream.extract()?;
    py.allow_threads(|| {
        let words: Vec<_> = tokens.iter().map(|t| t.get().text.as_str()).collect();
        workers::verify(&words, &rows, mode)
    })
    .map_err(PyValueError::new_err)
}
use std::collections::HashSet;
use ums_galaxy::transfer::registry::packed::claims;

#[pyfunction]
fn verify_observed_claims(
    py: Python<'_>,
    sources: Vec<String>,
    rows: Vec<String>,
) -> PyResult<usize> {
    py.allow_threads(|| claims::observed(&sources, &rows))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_factory_claims(
    py: Python<'_>,
    sources: Vec<String>,
    factories: claims::Factories,
    rows: Vec<String>,
) -> PyResult<()> {
    py.allow_threads(|| claims::factories(&sources, &factories, &rows))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_guarded_transfers(
    py: Python<'_>,
    stream: Vec<Py<crate::Token>>,
    rows: Vec<String>,
) -> PyResult<usize> {
    py.allow_threads(|| {
        let words: Vec<_> = stream.iter().map(|t| t.get().text.as_str()).collect();
        claims::guarded(&words, &rows)
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn separate_window_claims(
    py: Python<'_>,
    stream: Vec<Py<crate::Token>>,
    sites: HashSet<String>,
) -> PyResult<Vec<String>> {
    py.allow_threads(|| {
        let mut words: Vec<_> = stream.iter().map(|t| t.get().text.as_str()).collect();
        claims::separate(&mut words, &sites)?;
        Ok::<_, String>(words.into_iter().map(str::to_owned).collect())
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_shared_windows(
    py: Python<'_>,
    stream: Vec<Py<crate::Token>>,
    rows: Vec<String>,
    factories: ums_galaxy::transfer::registry::packed::shared::Factories,
) -> PyResult<()> {
    py.allow_threads(|| {
        let words: Vec<_> = stream.iter().map(|t| t.get().text.as_str()).collect();
        ums_galaxy::transfer::registry::packed::shared::verify(&words, &rows, &factories)
    })
    .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify_shared_windows, module)?)?;
    module.add_function(wrap_pyfunction!(verify_selections, module)?)?;
    module.add_function(wrap_pyfunction!(verify_image_cells, module)?)?;
    module.add_function(wrap_pyfunction!(verify_wait_ui, module)?)?;
    module.add_function(wrap_pyfunction!(verify_observed_claims, module)?)?;
    module.add_function(wrap_pyfunction!(verify_factory_claims, module)?)?;
    module.add_function(wrap_pyfunction!(verify_guarded_transfers, module)?)?;
    module.add_function(wrap_pyfunction!(separate_window_claims, module)?)?;
    Ok(())
}
