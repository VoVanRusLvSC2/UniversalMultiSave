//! Keep the original tuple/list distinction in the UMS12 schema.
use super::keys;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::transfer::{
    dispatch::{self, Candidate, Table},
    Names,
};

type Selection = (usize, usize, String, Vec<u32>, Vec<String>, String);

#[pyfunction]
fn dispatch_select(
    rows: &Bound<'_, PyAny>,
    slots: HashMap<usize, usize>,
    declarations: HashMap<String, Vec<String>>,
    fixed: &Bound<'_, PyAny>,
) -> PyResult<Vec<Selection>> {
    let mut candidates = vec![];
    let mut owners = Names::new();
    for (i, row) in rows.try_iter()?.enumerate() {
        let row = row?;
        if !row.get_item(1)?.eq("trigger")? {
            continue;
        }
        let path: String = row.get_item(0)?.extract()?;
        let axes = row.get_item(2)?;
        if axes.is_empty()? {
            owners.insert(path.clone());
        }
        let Some(&diagnostic) = slots.get(&i) else {
            continue;
        };
        let mut sizes = vec![];
        for axis in axes.try_iter()? {
            let size = axis?.get_item(1)?.str()?.extract::<String>()?;
            sizes.push(size.parse::<u32>().map_err(|_| {
                PyValueError::new_err(format!("Invalid trigger size {size} for {path}"))
            })?);
        }
        candidates.push(Candidate {
            row: i,
            diagnostic,
            path,
            sizes,
        });
    }
    let fixed = keys(fixed)?.into_iter().collect();
    Ok(dispatch::select(candidates, &declarations, &owners, &fixed)
        .map_err(PyValueError::new_err)?
        .into_iter()
        .map(|(c, t, message)| (c.row, c.diagnostic, t.root, t.sizes, t.targets, message))
        .collect())
}

#[pyfunction]
fn dispatch_emit(table: (String, Vec<u32>, Vec<String>)) -> PyResult<String> {
    let (root, sizes, targets) = table;
    Table {
        root,
        sizes,
        targets,
    }
    .emit()
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn dispatch_call(root: &str, phase: u8) -> String {
    dispatch::call(root, phase)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(dispatch_select, module)?)?;
    module.add_function(wrap_pyfunction!(dispatch_emit, module)?)?;
    module.add_function(wrap_pyfunction!(dispatch_call, module)?)?;
    Ok(())
}
