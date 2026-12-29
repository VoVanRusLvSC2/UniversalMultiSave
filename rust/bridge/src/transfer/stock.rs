use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{registry::packed::stock, Names, Routes};

#[pyfunction]
fn verify_stock(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    raw: stock::Raw,
    split: Routes,
    forms_only: bool,
) -> PyResult<()> {
    py.allow_threads(|| {
        let refs: Vec<_> = words.iter().map(String::as_str).collect();
        stock::verify(&refs, &rows, &raw, &split, forms_only)
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn bind_decorations(
    facts: Vec<stock::Decoration>,
    rows: Vec<String>,
    raw: Routes,
    links: Routes,
    displaced: Names,
    includes: Names,
) -> PyResult<(Routes, Vec<String>)> {
    stock::bind(facts, &rows, &raw, &links, &displaced, &includes).map_err(PyValueError::new_err)
}
#[pyfunction]
fn describe_decorations(rows: Vec<String>, profiles: Routes) -> Vec<(usize, String)> {
    stock::describe(&rows, &profiles)
}

use ums_galaxy::transfer::{clicks, registry::packed};
#[pyfunction]
fn collect_clicks(
    facts: Vec<clicks::Evidence>,
    listeners: Vec<String>,
    triggers: Routes,
    controls: clicks::Controls,
    includes: Names,
    records: Names,
) -> (clicks::Clicks, Vec<String>) {
    clicks::collect(facts, &listeners, &triggers, &controls, &includes, &records)
}
#[pyfunction]
fn emit_clicks(routes: clicks::Clicks) -> PyResult<clicks::Generated> {
    clicks::emit(routes).map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_delayed_clicks(py: Python<'_>, words: Vec<String>, rows: Vec<String>) -> PyResult<()> {
    py.allow_threads(|| {
        let refs: Vec<_> = words.iter().map(String::as_str).collect();
        packed::clicks::check(&refs, &rows)
    })
    .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify_stock, module)?)?;
    module.add_function(wrap_pyfunction!(bind_decorations, module)?)?;
    module.add_function(wrap_pyfunction!(describe_decorations, module)?)?;
    module.add_function(wrap_pyfunction!(collect_clicks, module)?)?;
    module.add_function(wrap_pyfunction!(emit_clicks, module)?)?;
    module.add_function(wrap_pyfunction!(verify_delayed_clicks, module)?)?;
    Ok(())
}
