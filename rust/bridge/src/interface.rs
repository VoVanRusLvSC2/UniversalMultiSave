//! Thin adapter for the map-level interface coverage report.
use pyo3::prelude::*;
use std::path::PathBuf;
use ums_map::layout_report::{Function, Report};

#[pyclass]
struct InterfaceReport(Report);

#[pymethods]
impl InterfaceReport {
    #[new]
    fn new(py: Python<'_>, root: PathBuf) -> PyResult<Self> {
        Ok(Self(py.allow_threads(|| Report::read(&root))?))
    }

    fn dependency(&mut self, py: Python<'_>, path: String, source: &str) {
        py.allow_threads(|| self.0.dependency(path, source));
    }

    fn script(
        &mut self,
        py: Python<'_>,
        path: String,
        source: &str,
        functions: Vec<Function>,
        observers: Vec<String>,
    ) {
        py.allow_threads(|| self.0.script(path, source, functions, observers));
    }

    fn json(&self, py: Python<'_>) -> String {
        py.allow_threads(|| self.0.as_json().to_string())
    }
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<InterfaceReport>()
}
