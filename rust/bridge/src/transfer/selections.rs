//! Keep Python's immutable plan representation for UMS12 schema hashing.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{selections::Selection, Axes, Names, Phase};

pub(super) fn axes(input: &Bound<'_, PyAny>) -> PyResult<Axes> {
    input
        .try_iter()?
        .map(|item| {
            let item = item?;
            Ok((
                item.get_item(0)?.extract()?,
                item.get_item(1)?.str()?.extract()?,
            ))
        })
        .collect()
}
pub(super) fn plan(input: &Bound<'_, PyAny>) -> PyResult<Selection> {
    Ok(Selection {
        target: input.getattr("target")?.extract()?,
        axes: axes(&input.getattr("dimensions")?)?,
        parent: input.getattr("parent")?.extract()?,
        native: input.getattr("native")?.extract()?,
        dialog: input.getattr("dialog")?.extract()?,
    })
}
#[pyfunction]
fn selection_target(input: &Bound<'_, PyAny>) -> PyResult<String> {
    plan(input)?.target_check().map_err(PyValueError::new_err)
}
#[pyfunction]
fn selection_readback(
    input: &Bound<'_, PyAny>,
    field: &str,
    loops: &Bound<'_, PyAny>,
) -> PyResult<Option<String>> {
    Ok(plan(input)?.readback(field, &axes(loops)?))
}
#[pyfunction]
fn selection_transfer(
    input: &Bound<'_, PyAny>,
    action: &str,
    field: &str,
    loops: &Bound<'_, PyAny>,
    key_line: &str,
    conflicts: Names,
) -> PyResult<(String, Vec<String>)> {
    let phase = Phase::parse(action).map_err(PyValueError::new_err)?;
    plan(input)?
        .transfer(phase, field, &axes(loops)?, key_line, &conflicts)
        .map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(selection_target, module)?)?;
    module.add_function(wrap_pyfunction!(selection_readback, module)?)?;
    module.add_function(wrap_pyfunction!(selection_transfer, module)?)?;
    Ok(())
}
