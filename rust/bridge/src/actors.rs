//! Only marshal include order and host storage rows here. All ownership,
//! invalidation and placement checks belong to the native analysis.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;
use ums_galaxy::{presentation::actors::Names, storage::Field};
type Included = (usize, String, String, Names, Names);
type Script = (String, String, Names, Names);
type Batch = (usize, String, String, String, String);

#[pyfunction]
fn include_actors(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    files: Vec<String>,
    runtime: String,
    fields: Vec<String>,
) -> PyResult<Option<Included>> {
    ast.with(py, move |ctx| ctx.include_actors(files, runtime, fields))
        .map(|out| out.map(|(i, a)| (i, a.source, a.runtime, a.proven, a.conditional)))
}
#[pyfunction]
fn map_actors(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    files: Vec<String>,
    code: String,
    runtime: String,
    original: &str,
    sizes: Vec<(String, i32)>,
) -> PyResult<Option<Script>> {
    ast.with(py, move |ctx| {
        ctx.map_actors(&files, code, runtime, original, sizes)
    })
    .map(|out| out.map(|a| (a.source, a.runtime, a.proven, a.conditional)))
}
#[pyfunction]
fn actor_batches(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    files: Vec<String>,
    runtime: &str,
    code: &str,
    rows: Vec<Field>,
) -> PyResult<Vec<Batch>> {
    ast.with(py, move |ctx| {
        ctx.actor_batches(files, runtime, code, &rows)
    })
    .map(|items| {
        items
            .into_iter()
            .map(|(i, a)| (i, a.source, a.module, a.prefix, a.field))
            .collect()
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(include_actors, module)?)?;
    module.add_function(wrap_pyfunction!(map_actors, module)?)?;
    module.add_function(wrap_pyfunction!(actor_batches, module)?)
}
