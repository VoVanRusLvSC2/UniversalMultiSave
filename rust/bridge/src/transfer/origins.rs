//! Read only the AST projections required for placed and constructed regions.
//! Keep temporary AST dictionaries out of the long-lived plan.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{prelude::*, types::PyTuple};
use std::collections::HashSet;
use ums_galaxy::inventory::origins::{Project, Proof};

#[pyfunction]
fn region_origins(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    paths: &Bound<'_, PyAny>,
    analysis: &RecoveryAnalysis,
    readers: &Bound<'_, PyAny>,
    whole_map: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = state.py();
    let ids: HashSet<_> = state
        .getattr("region_ids")?
        .extract::<Vec<i64>>()?
        .into_iter()
        .collect();
    let labels = state
        .getattr("region_names")?
        .extract::<Vec<String>>()?
        .into_iter()
        .collect();
    let units = analysis.with(py, |a| a.region_units(&sources, !ids.is_empty()))?;
    let project = Project::new(&sources, &units, ids, labels);
    let mut scope = None;
    for claim in project.claims() {
        if !claim.needs.is_empty() && !readers.call1((claim.needs,))?.is_truthy()? {
            continue;
        }
        let key = claim.path;
        match claim.proof {
            Proof::Placed { computed } => {
                state
                    .getattr("placed_origins")?
                    .call_method1("add", (key,))?;
                if computed {
                    let path = paths.get_item(claim.index)?.str()?;
                    let message=format!("RegionNameComputed\t{path}\t{key}\tComputed name. Snapshot validates the resulting placed ID or null.");
                    state
                        .getattr("warnings")?
                        .call_method1("append", (message,))?;
                }
            }
            Proof::Scope(values) => {
                let allowed = match scope {
                    Some(v) => v,
                    None => *scope.insert(whole_map.call0()?.is_truthy()?),
                };
                if allowed {
                    state
                        .getattr("scope_regions")?
                        .set_item(key, PyTuple::new(py, values)?)?;
                }
            }
            Proof::Private(kind) => state.getattr("private_shapes")?.set_item(key, kind)?,
            Proof::Rectangle {
                known,
                surfaces,
                witnesses,
            } => {
                let known = PyTuple::new(py, known)?;
                let surfaces = PyTuple::new(py, surfaces)?;
                if witnesses.is_empty() {
                    state
                        .getattr("mixed_regions")?
                        .set_item(key, (known, surfaces))?;
                } else {
                    state
                        .getattr("rectangle_candidates")?
                        .set_item(key, (known, surfaces, PyTuple::new(py, witnesses)?))?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(region_origins, module)?)?;
    Ok(())
}
