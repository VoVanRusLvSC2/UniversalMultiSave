//! Match the GUI lifetime inventory with the original Recovery tree.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::inventory::retention::{self, Counts, Target};

type Expected = (usize, usize, usize);
type Checks = Vec<(&'static str, Expected)>;
type Projection = (Vec<(usize, String)>, String, Vec<String>, Checks);

#[pyfunction]
fn retention_plan(py: Python<'_>, xml: &str, source: &str) -> PyResult<Projection> {
    let plan = py
        .allow_threads(|| ums_map::retention::plan(xml, source))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let checks = plan
        .checks
        .into_iter()
        .map(|(target, counts)| (target.name(), (counts.kept, counts.local, counts.scenes)))
        .collect();
    Ok((plan.changes, plan.append, plan.libraries, checks))
}

#[pyfunction]
fn retain_handles(
    py: Python<'_>,
    source: &str,
    kind: &str,
    expected: Expected,
    libraries: Vec<String>,
    tree: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let target = match kind {
        "Dialog" => Target::Dialog,
        "DialogControl" => Target::Control,
        _ => return Err(PyValueError::new_err("Unknown retained UI type")),
    };
    let errors = tree.get_item("errors")?;
    if errors.is_truthy()? {
        let error = errors.get_item(0)?.str()?;
        return Err(PyValueError::new_err(format!(
            "Cannot verify retained {kind} lifetime: {error}"
        )));
    }
    let mut defs = Vec::new();
    for row in tree.get_item("functions")?.try_iter()? {
        let row = row?;
        defs.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
        ));
    }
    let mut calls = Vec::new();
    for row in tree.get_item("calls")?.try_iter()? {
        let row = row?;
        let name = row.get_item(3)?.extract::<String>()?;
        if name == target.native() || name == "CutsceneGetTriggerControl" {
            calls.push((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                name,
                row.get_item(4)?.extract()?,
            ));
        }
    }
    let (kept, local, scenes) = expected;
    py.allow_threads(|| {
        retention::guard(
            source,
            target,
            Counts {
                kept,
                local,
                scenes,
            },
            &libraries,
            &defs,
            &calls,
        )
    })
    .map_err(PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(retention_plan, module)?)?;
    module.add_function(wrap_pyfunction!(retain_handles, module)?)?;
    Ok(())
}
