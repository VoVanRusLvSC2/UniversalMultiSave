use super::{Lines, TransferStep};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::transfer::{art, owners};

#[pyfunction]
fn grid_key(path: &str) -> PyResult<String> {
    owners::grid_key(path).map_err(PyValueError::new_err)
}

#[pyfunction]
fn owner_key(path: &str, axes: Vec<String>) -> String {
    owners::indexed(path, "Dialog", &axes)
}

#[pyfunction]
fn live_control(
    step: &TransferStep,
    stmt: &str,
    key: &str,
    ui: &Bound<'_, PyAny>,
) -> PyResult<(String, Lines)> {
    let row = &step.row;
    let p = &row.path;
    let graph = ui.getattr("graph")?;
    let parent = ui.getattr("live_links")?.get_item(p)?.extract::<String>()?;
    let get = |key: &str| graph.getattr(key)?.call_method1("get", (p,));
    let edge = get("edges")?;
    let panel = get("panel_routes")?;
    let sibling = get("grid_anchors")?.extract::<Option<String>>()?;
    let named = get("named_anchors")?.extract::<Option<(String, usize)>>()?;
    let owner = owners::Owner {
        kind: ui
            .getattr("raw_controls")?
            .call_method1("get", (p,))?
            .extract::<Option<String>>()?
            .filter(|s| !s.is_empty()),
        rebuild: ui.getattr("builders")?.contains(&parent)?,
        displaced: ui.getattr("displaced")?.contains(p)?,
        cursor: graph.getattr("cursor_owners")?.contains(p)?,
        profile: graph.getattr("profiles")?.contains(p)?,
        built: graph.getattr("built")?.contains(p)?,
        edge: if edge.is_none() {
            None
        } else {
            Some(edge.call_method0("bank_key")?.extract()?)
        },
        panel: if panel.is_none() {
            None
        } else {
            Some((
                panel.get_item(0)?.extract()?,
                panel.get_item(1)?.str()?.to_string(),
            ))
        },
        sibling: sibling.as_deref().map(grid_key).transpose()?,
        named: if let Some((path, size)) = named {
            Some((grid_key(&path)?, size))
        } else {
            None
        },
        meter: get("fixed_meters")?.extract()?,
        sample: get("samples")?.extract()?,
        decoration: ui.getattr("decorations")?.contains(p)?,
        parent,
    };
    let checks = if row.save() {
        owner.preflight(row, key).map_err(PyValueError::new_err)?
    } else {
        vec![]
    };
    Ok((owner.guard(row, stmt), checks))
}

#[pyfunction]
fn image_unused(cells: art::Cells, path: &str, value: &str, empty: &str, save: bool) -> String {
    art::idle(&cells, path, value, empty, save)
}
#[pyfunction]
fn image_cells(
    cells: art::Cells,
    path: &str,
    value: &str,
    save: bool,
    stmt: &str,
    defaults: Option<(usize, String)>,
) -> (String, Lines, Lines) {
    art::emit(&cells, path, value, save, stmt, defaults)
}

#[pyfunction]
fn branch_repairs(
    order: Vec<String>,
    graph: &Bound<'_, PyAny>,
) -> PyResult<HashMap<String, Lines>> {
    let mut built = art::Builders::new();
    let mut groups = vec![];
    let table = graph.getattr("built")?;
    for runs in graph
        .getattr("branch_runs")?
        .call_method0("values")?
        .try_iter()?
    {
        let mut group = vec![];
        for item in runs?.try_iter()? {
            let run = item?;
            let members = run.get_item(3)?.extract::<Vec<String>>()?;
            for p in &members {
                if !built.contains_key(p) {
                    let b = table.get_item(p)?;
                    built.insert(
                        p.clone(),
                        (b.get_item(0)?.extract()?, b.get_item(1)?.extract()?),
                    );
                }
            }
            group.push((
                run.get_item(1)?.extract()?,
                run.get_item(2)?.extract()?,
                members,
            ));
        }
        groups.push(group);
    }
    art::repairs(&order, &groups, &built).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(live_control, module)?)?;
    module.add_function(wrap_pyfunction!(image_cells, module)?)?;
    module.add_function(wrap_pyfunction!(image_unused, module)?)?;
    module.add_function(wrap_pyfunction!(branch_repairs, module)?)?;
    module.add_function(wrap_pyfunction!(grid_key, module)?)?;
    module.add_function(wrap_pyfunction!(owner_key, module)?)?;
    Ok(())
}
