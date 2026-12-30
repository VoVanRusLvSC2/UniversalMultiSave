//! Convert the shared region plan at the Python boundary. Preserve tuple
//! identities and diagnostic order because both are consumed by later passes.
use crate::{effects::Effects, queries::analysis::RecoveryAnalysis};
use pyo3::{prelude::*, types::PyTuple};
use ums_galaxy::transfer::Names;
use ums_recovery::analysis::region_origins::Graph;

#[pyfunction]
fn region_origins(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    paths: &Bound<'_, PyAny>,
    analysis: &RecoveryAnalysis,
    effects: &Effects,
    dependencies: &Bound<'_, PyAny>,
) -> PyResult<(usize, Names)> {
    let py = state.py();
    let ids = state.getattr("region_ids")?.extract::<Vec<i32>>()?;
    let labels = state.getattr("region_names")?.extract::<Vec<String>>()?;
    let include: Names = state.getattr("include_names")?.extract()?;
    let private: Names = state.getattr("private_include_names")?.extract()?;
    let shared = include.difference(&private).cloned().collect();
    let mut graph = Graph::default();
    if sources.iter().any(|s| s.contains("Region")) {
        for entry in dependencies.try_iter()? {
            let f = entry?;
            let text = |attr: &str| f.getattr(attr)?.extract::<String>();
            graph.add(
                &text("name")?,
                &text("kind")?,
                &text("arguments")?,
                &text("body")?,
                &f.getattr("calls")?.extract::<Vec<(String, usize)>>()?,
                f.getattr("waits")?.is_truthy()?,
            );
        }
    }
    let plan = analysis.with(py, move |a| {
        a.project_regions(&sources, &ids, &labels, &shared, &effects.0, graph)
    })?;
    let warnings = state.getattr("warnings")?;
    for (index, key) in plan.computed {
        let path = paths.get_item(index)?.str()?;
        let message=format!("RegionNameComputed\t{path}\t{key}\tComputed name. Snapshot validates the resulting placed ID or null.");
        warnings.call_method1("append", (message,))?;
    }
    let boundary = warnings.len()?;
    state
        .getattr("placed_origins")?
        .call_method1("update", (plan.placed,))?;
    state.setattr("private_shapes", plan.private)?;
    for (key, values) in plan.scope {
        state
            .getattr("scope_regions")?
            .set_item(key, PyTuple::new(py, values)?)?;
    }
    for (key, (ids, names, witnesses)) in plan.rectangles {
        let known = PyTuple::new(py, ids)?;
        let surfaces = PyTuple::new(py, names)?;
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
    for (alias, form, writer, origins) in plan.forwarded {
        let kind = if form == "RegionCircle" {
            "localcircle"
        } else {
            "localrect"
        };
        state.getattr("shape_inputs")?.set_item(&alias, kind)?;
        warnings.call_method1(
            "append",
            (format!(
                "ShapeArgument50\tregion\t{alias}\t{form}\t{writer}\t{}",
                origins.join(",")
            ),),
        )?;
    }
    let families = plan
        .families
        .into_iter()
        .map(|(kind, fields)| Ok((kind, PyTuple::new(py, fields)?)))
        .collect::<PyResult<Vec<_>>>()?;
    let arguments = plan
        .arguments
        .into_iter()
        .map(|(slot, creator, targets)| Ok((slot, creator, PyTuple::new(py, targets)?)))
        .collect::<PyResult<Vec<_>>>()?;
    state.setattr("shape_families", PyTuple::new(py, families)?)?;
    state.setattr("region_arguments", PyTuple::new(py, arguments)?)?;
    state.setattr("startup_regions", PyTuple::new(py, plan.startup)?)?;
    state.setattr("mutable_geometry", plan.moving)?;
    Ok((boundary, plan.readers))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(region_origins, module)?)?;
    Ok(())
}
