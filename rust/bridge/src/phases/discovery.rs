//! Collect the host's cached shape and reader proofs before entering Recovery.
//! Reader resolution can re-enter the parser and must not hold its mutex.
use super::listeners::inventory;
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;
use std::collections::HashMap;
use ums_galaxy::{inventory::readers::Shape, transfer::listeners::discovery::EVENT};

#[pyfunction]
fn discover_listeners(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    shapes: &Bound<'_, PyAny>,
    readers: &Bound<'_, PyAny>,
    analysis: &RecoveryAnalysis,
) -> PyResult<()> {
    let inv = inventory(state)?;
    let mut startup = HashMap::<String, String>::new();
    for row in state.getattr("startup_regions")?.try_iter()? {
        let row = row?;
        startup.insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
    }
    let mut candidates = vec![];
    for src in &sources {
        let mut names = vec![];
        if !startup.is_empty() && src.contains(EVENT) && src.contains("RegionAddRegion") {
            for shape in shapes.call1((src,))?.extract::<Vec<Shape>>()? {
                if let Some(needs) = inv.union_reads(&shape) {
                    if needs.is_empty() || readers.call1((needs,))?.is_truthy()? {
                        names.push(shape.0);
                    }
                }
            }
        }
        candidates.push(names);
    }
    let rows = analysis.with(state.py(), move |reader| {
        reader.region_listeners(inv, &sources, &startup, &candidates)
    })?;
    let locals = state.getattr("local_events")?;
    let unions = state.getattr("union_candidates")?;
    for (key, row) in rows.local {
        locals.set_item(key, row)?
    }
    for (key, row) in rows.unions {
        unions.set_item(key, row)?
    }
    Ok(())
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(discover_listeners, module)?)?;
    Ok(())
}
