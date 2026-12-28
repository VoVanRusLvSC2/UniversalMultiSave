use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use ums_galaxy::positions::{self, Positions};

#[pyclass(frozen, module = "_ums_native")]
pub struct SourcePositions(Positions);

#[pymethods]
impl SourcePositions {
    #[new]
    fn new(text: &str) -> Self {
        Self(Positions::new(text))
    }

    fn __call__(&self, value: i64) -> i64 {
        usize::try_from(value)
            .map(|pos| self.0.scalar(pos) as i64)
            .unwrap_or(value)
    }

    #[getter]
    fn identity(&self) -> bool {
        self.0.identity()
    }

    fn entry_span(&self, source: &str, offsets: [usize; 3]) -> Option<(usize, usize, usize)> {
        positions::entry_span(source, &self.0, offsets)
    }

    fn convert(&self, json: &str, widgets_only: bool) -> PyResult<String> {
        let mut value =
            serde_json::from_str(json).map_err(|e| PyValueError::new_err(e.to_string()))?;
        if widgets_only {
            self.0.widgets(&mut value)
        } else {
            self.0.tree(&mut value)
        }
        .map_err(PyValueError::new_err)?;
        Ok(value.to_string())
    }
}
