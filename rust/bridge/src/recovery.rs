use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use ums_galaxy::recovery::{self, BindingOrder, Error};

fn exception(error: Error<PyErr>) -> PyErr {
    match error {
        Error::Host(error) => error,
        Error::Invalid(message) => PyValueError::new_err(message),
    }
}

#[pyfunction]
fn binding_order(files: &Bound<'_, PyDict>, query: &Bound<'_, PyAny>) -> PyResult<String> {
    let mut order = BindingOrder::default();
    let mut report = String::new();
    for (path, source) in files.iter() {
        let path = path.str()?;
        report.push_str(
            &order
                .check(path.to_str()?, source.extract()?, |part| {
                    query.call1((part,))?.extract()
                })
                .map_err(exception)?,
        );
    }
    Ok(report)
}

#[pyfunction]
fn recovery_calls<'py>(
    py: Python<'py>,
    text: &str,
    names: Vec<String>,
    exclude_local: bool,
    query: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyList>>> {
    let result = recovery::calls(text, names.into_iter().collect(), exclude_local, |part| {
        query.call1((part,))?.extract()
    })
    .map_err(exception)?;
    let Some(sites) = result else { return Ok(None) };
    let rows = PyList::empty(py);
    for (start, end, name) in sites {
        let row = PyList::empty(py);
        row.append(start)?;
        row.append(end)?;
        row.append(name)?;
        rows.append(row)?;
    }
    Ok(Some(rows))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(binding_order, module)?)?;
    module.add_function(wrap_pyfunction!(recovery_calls, module)?)?;
    Ok(())
}
