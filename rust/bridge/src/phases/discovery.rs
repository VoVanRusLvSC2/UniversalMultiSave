//! Transfer listener proofs after all batch ordinals are assigned.
use super::listeners::inventory;
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::prelude::*;
use std::collections::HashMap;
use ums_galaxy::transfer::Names;

#[pyfunction]
fn discover_listeners(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    readers: Names,
    analysis: &RecoveryAnalysis,
) -> PyResult<()> {
    let inv = inventory(state)?;
    let mut startup = HashMap::<String, String>::new();
    for row in state.getattr("startup_regions")?.try_iter()? {
        let row = row?;
        startup.insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
    }
    let rows = analysis.with(state.py(), move |reader| {
        reader.owned_listeners(inv, &sources, &startup, &readers)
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
