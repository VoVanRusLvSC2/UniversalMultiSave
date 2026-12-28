//! Decode Recovery lists at the boundary, keeping source order and descriptor identities.
use pyo3::prelude::*;
use std::collections::HashMap;
use ums_galaxy::transfer::{
    shared_hosts::{self, Descriptor, Field, Origins},
    Names, Routes,
};

fn fields(rows: &Bound<'_, PyAny>) -> PyResult<Vec<Field>> {
    let mut fields = Vec::new();
    for row in rows.try_iter()? {
        let row = row?;
        let kind = row.get_item(1)?.extract::<String>()?;
        if !matches!(kind.as_str(), "Control" | "Dialog") {
            continue;
        }
        let axes = row.get_item(2)?;
        let width = match axes.len()? {
            0 => None,
            1 => Some(axes.get_item(0)?.get_item(1)?.str()?.to_string()),
            _ => continue,
        };
        fields.push(Field {
            path: row.get_item(0)?.extract()?,
            kind,
            width,
        });
    }
    Ok(fields)
}

type Binding = (String, String, String);
#[pyfunction]
fn shared_bindings(
    rows: &Bound<'_, PyAny>,
    sites: &Bound<'_, PyAny>,
    includes: Names,
    excluded: Names,
) -> PyResult<Vec<Binding>> {
    let mut origins = Origins::new();
    for site in sites.try_iter()? {
        let site = site?;
        let evidence = site.get_item(1)?;
        origins.insert(
            site.get_item(0)?.extract()?,
            (
                evidence.get_item(0)?.extract()?,
                evidence.get_item(1)?.extract()?,
            ),
        );
    }
    if origins.is_empty() {
        return Ok(vec![]);
    }
    Ok(shared_hosts::bindings(
        &fields(rows)?,
        &origins,
        &includes,
        &excluded,
    ))
}

type Family = (String, String, Vec<usize>, Option<(String, String)>);
#[pyfunction]
fn shared_families(
    source: &str,
    rows: &Bound<'_, PyAny>,
    entries: &Bound<'_, PyAny>,
    shared: Routes,
    excluded: Names,
) -> PyResult<HashMap<usize, Family>> {
    let mut descriptors = vec![];
    for pair in entries.try_iter()? {
        let pair = pair?;
        let v = pair.get_item(1)?;
        descriptors.push(Descriptor {
            name: pair.get_item(0)?.extract()?,
            parent: v.get_item("parent")?.extract()?,
            field: v.call_method1("get", ("field",))?.extract()?,
            single: v.call_method1("get", ("single",))?.is_truthy()?,
        });
    }
    let hosts = shared_hosts::families(source, &fields(rows)?, &descriptors, &shared, &excluded);
    Ok(hosts
        .into_iter()
        .map(|(i, f)| (i, (f.name, f.path, f.children, f.probe)))
        .collect())
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(shared_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(shared_families, module)?)?;
    Ok(())
}
