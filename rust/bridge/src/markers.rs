//! Adapt ordered Recovery rows and the existing public clock tuples.
//! Analysis and code generation share the native chronology descriptions.
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::collections::BTreeMap;
use ums_galaxy::{
    markers::{self, edits, owners, Clock, Clocks, Creation},
    transfer::Names,
    vision::hooks::Site,
};

fn clock(spec: &Bound<'_, PyAny>) -> PyResult<Clock> {
    let id = spec
        .get_item(0)?
        .str()?
        .to_str()?
        .parse()
        .map_err(|_| PyValueError::new_err("Invalid marker clock"))?;
    let span = spec.get_item(1)?.str()?.extract()?;
    let model = if spec.len()? == 3 {
        Some(spec.get_item(2)?.extract()?)
    } else {
        None
    };
    Ok(Clock { id, span, model })
}

pub(crate) fn clocks(records: &Bound<'_, PyDict>) -> PyResult<Clocks> {
    records
        .iter()
        .map(|(field, spec)| Ok((field.extract()?, clock(&spec)?)))
        .collect()
}

#[pyfunction]
fn marker_key(field: &str) -> String {
    markers::key(field)
}

#[pyfunction]
fn marker_template(name: &str, field: &str, spec: &Bound<'_, PyAny>) -> PyResult<String> {
    clock(spec)?
        .template(name, field)
        .map_err(PyValueError::new_err)
}

pub(crate) type Handlers = (Vec<Creation>, Vec<(String, String, String)>);
#[pyfunction]
fn marker_preflight(fields: Vec<String>, catalog: &Bound<'_, PyDict>) -> PyResult<String> {
    Ok(markers::preflight(fields, &clocks(catalog)?))
}

#[pyfunction]
fn marker_resume(
    source: &str,
    parsed: &str,
    prefix: usize,
    name: &str,
    offsets: [usize; 5],
    timed: bool,
) -> Option<String> {
    edits::resume(source, parsed, prefix, name, offsets, timed)
}

type Updates = (String, String, Vec<(String, usize, String, Option<String>)>);
#[pyfunction]
fn marker_clocks(
    source: String,
    workers: String,
    libraries: Vec<String>,
    sites: [Vec<Site>; 2],
    fields: edits::Timings,
    existing: usize,
) -> PyResult<Updates> {
    let result = edits::publications([source, workers], &libraries, sites, fields, existing)
        .map_err(PyValueError::new_err)?;
    let [main, code] = result.units;
    let changes = result
        .clocks
        .into_iter()
        .map(|(name, c)| (name, c.id, c.span, c.model))
        .collect();
    Ok((main, code, changes))
}

#[pyfunction]
fn presentation_owners(
    original: &str,
    transformed: &str,
    repaint: &str,
    markers: Names,
    excluded: Names,
    catalog: &Bound<'_, PyDict>,
    scripts: &Bound<'_, pyo3::types::PyTuple>,
) -> PyResult<(BTreeMap<String, String>, Names)> {
    let code = scripts
        .get_item(0)?
        .downcast_into::<pyo3::types::PyString>()?;
    let workers = scripts
        .get_item(1)?
        .downcast_into::<pyo3::types::PyString>()?;
    let fact = owners::Inputs {
        original,
        transformed,
        repaint,
        code: code.to_str()?,
        excluded,
        clocks: clocks(catalog)?,
        workers: workers.to_str()?,
    }
    .classify(markers);
    Ok((fact.owners, fact.verified))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(marker_key, module)?)?;
    module.add_function(wrap_pyfunction!(marker_template, module)?)?;
    module.add_function(wrap_pyfunction!(marker_preflight, module)?)?;
    module.add_function(wrap_pyfunction!(marker_resume, module)?)?;
    module.add_function(wrap_pyfunction!(marker_clocks, module)?)?;
    module.add_function(wrap_pyfunction!(presentation_owners, module)?)?;
    Ok(())
}
