//! Match the GUI lifetime inventory with the original Recovery tree.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::inventory::retention::{Counts, Target};

type Expected = (usize, usize, usize);
type Projection = (Vec<(usize, String)>, String, String);

#[pyfunction]
fn retention_plan(
    py: Python<'_>,
    xml: &str,
    source: &str,
    ast: &RecoveryAnalysis,
) -> PyResult<Projection> {
    ast.with(py, |analysis| {
        let (plan, code) = ums_map::retention::paired(analysis, xml, source)?;
        Ok((plan.changes, plan.append, code))
    })
}

#[pyfunction]
fn retain_handles(
    py: Python<'_>,
    source: &str,
    kind: &str,
    expected: Expected,
    libraries: Vec<String>,
    ast: &RecoveryAnalysis,
) -> PyResult<String> {
    let target = match kind {
        "Dialog" => Target::Dialog,
        "DialogControl" => Target::Control,
        _ => return Err(PyValueError::new_err("Unknown retained UI type")),
    };
    let (kept, local, scenes) = expected;
    ast.with(py, |analysis| {
        analysis.guard_lifetimes(
            source,
            &[(
                target,
                Counts {
                    kept,
                    local,
                    scenes,
                },
            )],
            &libraries,
        )
    })
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(retention_plan, module)?)?;
    module.add_function(wrap_pyfunction!(retain_handles, module)?)?;
    Ok(())
}
