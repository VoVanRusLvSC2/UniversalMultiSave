//! Read only the AST projections required for placed and constructed regions.
//! Keep temporary AST dictionaries out of the long-lived plan.
use pyo3::{prelude::*, types::PyTuple};
use std::collections::HashSet;
use ums_galaxy::inventory::origins::{self, Project, Proof, Unit};

fn load_unit(source: &str, index: &Bound<'_, PyAny>, placed: bool, mixed: bool) -> PyResult<Unit> {
    let mut unit = Unit::default();
    if !origins::relevant(source, placed, mixed) {
        return Ok(unit);
    }
    let tree = index.call1((source,))?;
    let tree = tree.downcast::<pyo3::types::PyDict>()?;
    unit.errors = tree
        .get_item("errors")?
        .map(|v| v.is_truthy())
        .transpose()?
        .unwrap_or(true);
    if let Some(functions) = tree.get_item("functions")? {
        for f in functions.try_iter()? {
            unit.functions.insert(f?.get_item(2)?.extract()?);
        }
    }
    if unit.errors {
        return Ok(unit);
    }
    if placed && (source.contains("RegionFromId") || source.contains("RegionFromName")) {
        if let Some(rows) = tree.get_item("placedOrigins")? {
            for row in rows.try_iter()? {
                let row = row?;
                if !(6..=7).contains(&row.len()?) {
                    continue;
                }
                let Ok(ids) = row.get_item(1)?.extract::<Vec<i64>>() else {
                    continue;
                };
                let policy = if row.len()? == 7 {
                    vec![row.get_item(6)?.extract()?]
                } else {
                    vec![]
                };
                unit.origins.push((
                    row.get_item(0)?.extract()?,
                    ids,
                    row.get_item(2)?.extract()?,
                    row.get_item(3)?.extract()?,
                    row.get_item(4)?.extract()?,
                    row.get_item(5)?.extract()?,
                    policy,
                ));
            }
        }
    }
    if source.contains("RegionRect") || source.contains("RegionCircle") {
        if let Some(rows) = tree.get_item("privateShapes")? {
            for row in rows.try_iter()? {
                let row = row?;
                unit.shapes.push((
                    row.get_item(0)?.extract()?,
                    row.get_item(1)?.extract()?,
                    row.get_item(2)?.extract()?,
                ));
            }
        }
    }
    Ok(unit)
}

#[pyfunction]
fn region_origins(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    paths: &Bound<'_, PyAny>,
    index: &Bound<'_, PyAny>,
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
    let mixed = !ids.is_empty() && sources.iter().any(|s| s.contains("RegionRect"));
    let units = sources
        .iter()
        .map(|s| load_unit(s, index, !ids.is_empty(), mixed))
        .collect::<PyResult<Vec<_>>>()?;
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
