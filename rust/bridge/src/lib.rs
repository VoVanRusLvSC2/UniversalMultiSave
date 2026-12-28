//! Transitional binding for the Python compiler. The scanner has no Python dependency.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyString;
use ums_galaxy::Cursor;

#[pyclass(module = "_ums_native", frozen, get_all, eq, hash)]
#[derive(PartialEq, Eq, Hash)]
struct Token {
    kind: &'static str,
    text: String,
    start: usize,
    end: usize,
    line: usize,
}

#[pyclass]
struct Scan {
    source: Py<PyString>,
    cursor: Cursor,
}

#[pymethods]
impl Scan {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Token>> {
        let text = self.source.bind(py).to_str()?;
        let token = self
            .cursor
            .next_token(text)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(token.map(|t| Token {
            kind: t.kind.label(),
            text: t.text.to_owned(),
            start: t.start,
            end: t.end,
            line: t.line,
        }))
    }
}

#[pyfunction]
fn scan(source: Py<PyString>) -> Scan {
    Scan {
        source,
        cursor: Cursor::default(),
    }
}

#[pyfunction]
fn pairs<'py>(
    py: Python<'py>,
    items: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    let result = pyo3::types::PyDict::new(py);
    let mut matcher = ums_galaxy::delimiters::Delimiters::default();
    for (i, item) in items.try_iter()?.enumerate() {
        let item = item?;
        let token = item.downcast::<Token>()?.get();
        if let Some(start) = matcher
            .push(&token.text, token.line, i)
            .map_err(|e| PyValueError::new_err(e.to_string()))?
        {
            result.set_item(i, start)?;
            result.set_item(start, i)?;
        }
    }
    matcher
        .finish()
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(result)
}

#[pymodule]
fn _ums_native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Token>()?;
    module.add_function(wrap_pyfunction!(pairs, module)?)?;
    module.add_function(wrap_pyfunction!(scan, module)?)?;
    Ok(())
}
