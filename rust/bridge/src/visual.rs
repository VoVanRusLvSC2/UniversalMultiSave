use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::frames::visual;
#[pyfunction]
fn sound_waits(actions: &str) -> PyResult<String> {
    ums_galaxy::frames::audio::waits(actions).map_err(PyValueError::new_err)
}
#[pyfunction]
fn lower_blocking_fades(actions: &str) -> PyResult<String> {
    visual::lower_fades(actions).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(sound_waits, module)?)?;
    module.add_function(wrap_pyfunction!(lower_blocking_fades, module)?)?;
    Ok(())
}
