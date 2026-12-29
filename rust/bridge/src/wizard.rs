use pyo3::prelude::*;
use std::path::PathBuf;
use ums_map::wizard;

#[pyclass(frozen, module = "_ums_native")]
#[derive(Default)]
struct WizardJob(wizard::Job);
#[pymethods]
impl WizardJob {
    #[new]
    fn new() -> Self {
        Self::default()
    }
    fn cancel(&self) -> bool {
        self.0.cancel()
    }
    fn progress(&self, stage: &str) -> PyResult<()> {
        Ok(self.0.progress(stage)?)
    }
    #[getter]
    fn cancelled(&self) -> bool {
        self.0.cancelled()
    }
    #[getter]
    fn publishing(&self) -> bool {
        self.0.publishing()
    }
}
#[pyclass(module = "_ums_native")]
struct RecentProjects(wizard::Recent);
#[pymethods]
impl RecentProjects {
    #[new]
    fn new(storage: PathBuf) -> Self {
        Self(wizard::Recent::open(&storage))
    }
    fn items(&self) -> Vec<String> {
        self.0.items().to_vec()
    }
    #[pyo3(signature=(source=None))]
    fn update(&mut self, source: Option<String>) {
        // History is optional on read-only profiles.
        let _ = self.0.update(source);
    }
}
#[pyfunction]
fn wizard_slots(input: &str) -> PyResult<Option<Vec<i32>>> {
    Ok(wizard::slots(input)?)
}
#[pyfunction]
fn wizard_selection(path: PathBuf) -> PathBuf {
    wizard::selection(&path)
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<WizardJob>()?;
    module.add_class::<RecentProjects>()?;
    module.add_function(wrap_pyfunction!(wizard_slots, module)?)?;
    module.add_function(wrap_pyfunction!(wizard_selection, module)?)?;
    Ok(())
}
