use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::presentation::{rewrite, Pass};

#[pyfunction]
fn placed_actions(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Placed).map_err(PyValueError::new_err)
}
#[pyfunction]
fn unit_animations(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Animation).map_err(PyValueError::new_err)
}
#[pyfunction]
fn index_table_names(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Table).map_err(PyValueError::new_err)
}
#[pyfunction]
fn presentation_actions(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Observed).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(unit_animations, module)?)?;
    module.add_function(wrap_pyfunction!(index_table_names, module)?)?;
    module.add_function(wrap_pyfunction!(placed_actions, module)?)?;
    module.add_function(wrap_pyfunction!(presentation_actions, module)?)?;
    Ok(())
}
