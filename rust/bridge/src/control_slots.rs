//! Adapt Recovery's cached source projections without serializing whole ASTs.

use pyo3::prelude::*;
use ums_galaxy::frames::control_slots::Registry;

#[pyclass(frozen)]
pub(crate) struct FrameControls(pub(crate) Registry);

#[pymethods]
impl FrameControls {
    #[staticmethod]
    fn collect(
        py: Python<'_>,
        sources: Vec<String>,
        tree: &crate::queries::analysis::RecoveryAnalysis,
    ) -> PyResult<Self> {
        tree.with(py, |a| a.frame_controls(&sources)).map(Self)
    }

    #[getter]
    fn controls(&self) -> Vec<String> {
        self.0.controls().cloned().collect()
    }
}
