//! Translate Recovery shape tuples into proofs over the full include closure.
use pyo3::prelude::*;
use std::collections::HashMap;
use ums_galaxy::{inventory::readers, transfer::Names};

use crate::queries::analysis::RecoveryAnalysis;
use ums_recovery::analysis::readers::Definition;
#[pyfunction]
fn region_readers(
    definitions: &Bound<'_, PyAny>,
    inherited: Names,
    analysis: &RecoveryAnalysis,
) -> PyResult<Names> {
    let inputs = definitions_from(definitions)?;
    analysis.with(definitions.py(), move |reader| {
        reader.region_readers(inputs, inherited)
    })
}

pub(crate) fn definitions_from(definitions: &Bound<'_, PyAny>) -> PyResult<Vec<Definition>> {
    let mut inputs = vec![];
    for function in definitions.try_iter()? {
        let f = function?;
        let text = |attr: &str| f.getattr(attr)?.extract::<String>();
        let declaration = if f.getattr("arguments")?.contains("region")? {
            Some((text("kind")?, text("arguments")?, text("body")?))
        } else {
            None
        };
        inputs.push(Definition {
            name: text("name")?,
            declaration,
        });
    }
    Ok(inputs)
}

#[pyfunction(signature=(analysis,parts,names,forwarded,allowed=None))]
fn local_shapes(
    py: Python<'_>,
    analysis: &RecoveryAnalysis,
    parts: (String, String, String),
    names: Vec<String>,
    forwarded: std::collections::BTreeMap<String, String>,
    allowed: Option<Names>,
) -> PyResult<HashMap<String, String>> {
    analysis.with(py, move |reader| {
        reader.local_shapes((&parts.0, &parts.1, &parts.2), names, allowed, forwarded)
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("STOCK_REGION_READERS", readers::STOCK.to_vec())?;
    module.add(
        "NATIVE_REGION_READERS",
        readers::DIRECT
            .iter()
            .chain(&readers::GEOMETRY)
            .copied()
            .collect::<Vec<_>>(),
    )?;
    module.add_function(wrap_pyfunction!(local_shapes, module)?)?;
    module.add_function(wrap_pyfunction!(region_readers, module)?)?;
    Ok(())
}
