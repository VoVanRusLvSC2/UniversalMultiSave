//! Keep Python's immutable plan representation for UMS12 schema hashing.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::transfer::selections::proof;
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
fn plans(input: &Bound<'_, PyDict>) -> PyResult<proof::Plans> {
    input
        .iter()
        .map(|(key, value)| Ok((key.extract()?, plan(&value)?)))
        .collect()
}

fn fields(input: &Bound<'_, PyAny>) -> PyResult<proof::Fields> {
    input
        .try_iter()?
        .map(|item| {
            let row = item?;
            Ok((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                axes(&row.get_item(2)?)?,
            ))
        })
        .collect()
}

#[pyfunction]
fn selected_pages(
    ast: &RecoveryAnalysis,
    source: String,
    rows: &Bound<'_, PyAny>,
    filters: (Names, Vec<String>, Names),
    report: Vec<String>,
) -> PyResult<Vec<proof::PageEdit>> {
    let (windows, excluded, reserved) = filters;
    let input = fields(rows)?;
    ast.with(rows.py(), move |a| {
        a.selected_pages(source, &input, &windows, excluded, &reserved, &report)
    })
}

#[pyfunction]
fn emit_selections(input: &Bound<'_, PyDict>) -> PyResult<(Vec<String>, Vec<String>)> {
    proof::emit(&plans(input)?).map_err(PyValueError::new_err)
}

type Certification = (Vec<(usize, String)>, Vec<String>, Vec<String>, Vec<String>);
#[pyfunction]
fn certify_selections(
    input: &Bound<'_, PyDict>,
    rows: &Bound<'_, PyAny>,
    report: Vec<String>,
) -> PyResult<Certification> {
    let out =
        proof::certify(&plans(input)?, &fields(rows)?, &report).map_err(PyValueError::new_err)?;
    Ok((out.edits, out.notes, out.helpers, out.checks))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(selection_transfer, module)?)?;
    module.add_function(wrap_pyfunction!(selected_pages, module)?)?;
    module.add_function(wrap_pyfunction!(emit_selections, module)?)?;
    module.add_function(wrap_pyfunction!(certify_selections, module)?)?;
    Ok(())
}
