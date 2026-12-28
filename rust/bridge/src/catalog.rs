use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use serde_json::Value;
use ums_recovery::catalog::{self, Catalog};

fn decode(input: &str) -> PyResult<Value> {
    serde_json::from_str(input).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn sdk_signatures(sdk: &str, catalog: &str) -> PyResult<String> {
    catalog::merge(sdk, catalog).map_err(PyValueError::new_err)
}

#[pyfunction]
fn sdk_prelude(
    symbols: &str,
    catalog: &str,
    messages: &str,
    reads: &str,
    worker: bool,
) -> PyResult<String> {
    let symbols = decode(symbols)?;
    let records = decode(catalog)?;
    let wrappers = decode(messages)?;
    let ctx = Catalog::new(&symbols["core"], &records, &wrappers);
    ctx.prelude(&decode(reads)?, worker)
        .map(|v| v.to_string())
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn sdk_evidence(group: &str, symbols: &str, catalog: &str, messages: &str) -> PyResult<String> {
    Catalog::new(&decode(symbols)?, &decode(catalog)?, &decode(messages)?)
        .evidence(group)
        .map(|v| v.to_string())
        .ok_or_else(|| PyValueError::new_err("unknown SDK evidence group"))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("SDK_RULES", catalog::RULES)?;
    module.add_function(wrap_pyfunction!(sdk_signatures, module)?)?;
    module.add_function(wrap_pyfunction!(sdk_prelude, module)?)?;
    module.add_function(wrap_pyfunction!(sdk_evidence, module)?)?;
    Ok(())
}
