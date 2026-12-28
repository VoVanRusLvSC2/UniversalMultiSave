//! Project storage declarations into the existing compiler's row protocol.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use ums_galaxy::declarations::{self, Detail};

type Row = (
    String,
    String,
    Option<(usize, usize)>,
    Vec<Vec<String>>,
    Option<Vec<String>>,
);

#[pyfunction]
fn global_declarations(py: Python<'_>, source: &str) -> PyResult<Vec<Row>> {
    py.allow_threads(|| {
        let nodes = declarations::declarations(source).map_err(PyValueError::new_err)?;
        Ok(nodes
            .into_iter()
            .map(|d| {
                let name = d.name.to_owned();
                match d.detail {
                    Detail::Record { start, end } => {
                        ("struct".to_owned(), name, Some((start, end)), vec![], None)
                    }
                    Detail::Constant(value) => (
                        "const".to_owned(),
                        name,
                        None,
                        vec![],
                        Some(value.into_iter().map(String::from).collect()),
                    ),
                    Detail::Variable { kind, dimensions } => (
                        kind.to_owned(),
                        name,
                        None,
                        dimensions
                            .into_iter()
                            .map(|d| d.into_iter().map(String::from).collect())
                            .collect(),
                        None,
                    ),
                }
            })
            .collect())
    })
}

#[pyfunction]
fn array_extent(expr: Vec<String>, constants: &Bound<'_, PyDict>) -> Option<i32> {
    declarations::extent(&expr, |name| constants.get_item(name).ok()??.extract().ok())
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(global_declarations, module)?)?;
    module.add_function(wrap_pyfunction!(array_extent, module)?)?;
    Ok(())
}
