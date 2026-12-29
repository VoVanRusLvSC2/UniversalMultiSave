//! Finalize the Recovery dialog projection and export confirmed presets in
//! bank signature order. Preserve the actual list type of each link pair.
use super::domains::field;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyList},
};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::dialog_projection::{self as projection, Layout, Preset},
    transfer::Names,
};

#[pyfunction]
fn dialog_projection(json: &str, imports: Names, hide: bool, scroll: bool) -> PyResult<String> {
    projection::normalize(json, &imports, hide, scroll).map_err(PyValueError::new_err)
}
#[pyfunction]
fn retains_dialog(code: &str, ranges: Vec<(usize, usize)>) -> bool {
    projection::retained(code, &ranges)
}

#[pyfunction]
fn dialog_presets<'py>(
    rows: &Bound<'py, PyList>,
    presets: &Bound<'py, PyDict>,
    builders: &Bound<'py, PyDict>,
    children: &Bound<'py, PyDict>,
    blocked: Names,
    report: &Bound<'py, PyList>,
) -> PyResult<Bound<'py, PyList>> {
    let fields = rows
        .iter()
        .map(|row| field(&row))
        .collect::<PyResult<Vec<_>>>()?;
    let parents = children
        .iter()
        .map(|(key, value)| Ok((key.extract()?, value.get_item(0)?.extract()?)))
        .collect::<PyResult<_>>()?;
    let names = builders
        .iter()
        .map(|(key, _)| key.extract())
        .collect::<PyResult<_>>()?;
    let mut layout = Layout::new(&fields, blocked, parents, names);
    let mut specs = BTreeMap::new();
    for (owner, row) in presets.iter() {
        let links = row.get_item(2)?;
        let pairs = links
            .try_iter()?
            .map(|entry| entry?.extract::<[String; 2]>())
            .collect::<PyResult<_>>()?;
        let spec = Preset {
            helper: row.get_item(0)?.extract()?,
            members: row.get_item(1)?.extract()?,
            links: pairs,
        };
        specs.insert(owner.extract::<String>()?, (spec, links));
    }
    let sites = PyList::empty(rows.py());
    for (owner, (preset, links)) in specs {
        if !layout.accepts(&owner, &preset) {
            if layout.builders.remove(&owner) {
                builders.del_item(&owner)?;
            }
            for child in &preset.members {
                if layout.parents.remove(child).is_some() {
                    children.del_item(child)?;
                }
            }
            continue;
        }
        let members = PyList::empty(rows.py());
        for child in &preset.members {
            members.append((child, children.as_any().get_item(child)?.get_item(1)?))?;
        }
        report.append(preset.note(&owner))?;
        sites.append((
            &owner,
            preset.helper,
            builders.as_any().get_item(&owner)?,
            members,
            links,
        ))?;
    }
    Ok(sites)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(dialog_projection, module)?)?;
    module.add_function(wrap_pyfunction!(retains_dialog, module)?)?;
    module.add_function(wrap_pyfunction!(dialog_presets, module)?)?;
    Ok(())
}
