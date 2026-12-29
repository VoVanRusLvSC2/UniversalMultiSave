//! Only typed sites and intervals cross the bridge. The native compiler and
//! the packed verifier share the binding key and the interval rules.
use super::{
    graph_controls::read_effects,
    live_owners::{names, triples},
    subscriptions::rows,
    widget_sites::rows as records,
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::transfer::{
    cells::{self, Choices, Interval, Site},
    mixed::{self, Evidence, Record},
    Names,
};

fn sites(facts: &Bound<'_, PyAny>) -> PyResult<Vec<Site>> {
    let limits = records::<(usize, i64, i64)>(facts, "cellRanges")?;
    if limits.is_empty() {
        return Ok(vec![]);
    }
    let mut result = Vec::new();
    for row in rows(facts, "widgetOwners")?.try_iter()? {
        let r = row?;
        let owner = if r.get_item(1)?.extract::<String>()? == "Control" {
            Some(r.get_item(0)?.extract()?)
        } else {
            None
        };
        result.push(Site {
            owner,
            ..Site::default()
        });
    }
    for (site, low, high) in limits {
        if let Some(record) = result.get_mut(site) {
            record.limits.push((low, high));
        }
    }
    for row in rows(facts, "rawControls")?.try_iter()? {
        let r = row?;
        if let Some(record) = result.get_mut(r.get_item(0)?.extract::<usize>()?) {
            record.kinds.push(r.get_item(1)?.extract()?);
        }
    }
    for row in rows(facts, "relativeControls")?.try_iter()? {
        if let Some(record) = result.get_mut(row?.get_item(0)?.extract::<usize>()?) {
            record.relative = true;
        }
    }
    Ok(result)
}

#[pyfunction]
fn cell_selector(path: &str) -> String {
    cells::selector(path)
}
#[pyfunction]
fn cell_definition(path: &str, parts: Vec<Interval>) -> String {
    cells::definition(path, &parts)
}
#[pyfunction]
fn cell_candidates(
    facts: &Bound<'_, PyAny>,
    owners: &Bound<'_, PyAny>,
    dimensions: &Bound<'_, PyAny>,
    raw: &Bound<'_, PyAny>,
) -> PyResult<Choices> {
    let sites = sites(facts)?;
    if sites.is_empty() {
        return Ok(Vec::new());
    }
    let mut axes = BTreeMap::new();
    for entry in owners.try_iter()? {
        let key = entry?;
        if raw.contains(&key)? {
            continue;
        }
        let path = key.extract::<String>()?;
        if !path.ends_with("[i0]") {
            continue;
        }
        let dims = dimensions.get_item(&key)?;
        if dims.len()? == 1 {
            let limit = dims
                .get_item(0)?
                .get_item(1)?
                .str()?
                .to_str()?
                .parse()
                .map_err(|_| PyValueError::new_err(format!("Invalid size for {path}")))?;
            axes.insert(path, limit);
        }
    }
    Ok(cells::candidates(&sites, axes))
}
#[pyfunction]
fn cell_emit(
    choices: &Bound<'_, PyDict>,
    active: &Bound<'_, PyAny>,
) -> PyResult<(Vec<String>, Vec<String>)> {
    let options = choices
        .iter()
        .map(|(k, v)| Ok((k.extract()?, v.extract()?)))
        .collect::<PyResult<_>>()?;
    Ok(cells::emit(options, &names(active)?))
}
#[pyfunction]
fn verify_cells(py: Python<'_>, stream: &Bound<'_, PyAny>, report: Vec<String>) -> PyResult<Names> {
    if !report.iter().any(|r| r.starts_with("CellRange48\t")) {
        return Ok(Names::new());
    }
    let tokens: Vec<Py<crate::Token>> = stream.extract()?;
    py.allow_threads(|| {
        let words: Vec<_> = tokens.iter().map(|t| t.get().text.as_str()).collect();
        cells::verify(&words, &report)
    })
    .map_err(PyValueError::new_err)
}

fn evidence(facts: &Bound<'_, PyAny>) -> PyResult<Evidence> {
    let mut data = Evidence {
        sites: sites(facts)?,
        writes: triples(&rows(facts, "slotWrites")?)?,
        clicks: triples(&rows(facts, "localClicks")?)?,
        ..Default::default()
    };
    for row in rows(facts, "slotEffects")?.try_iter()? {
        let r = row?;
        data.initial
            .entry(r.get_item(0)?.extract()?)
            .or_default()
            .push((
                r.get_item(1)?.extract()?,
                names(&r.get_item(2)?)?,
                names(&r.get_item(3)?)?,
            ));
    }
    Ok(data)
}
#[pyfunction]
fn mixed_contracts(
    facts: &Bound<'_, PyAny>,
    path: &str,
    effects: &Bound<'_, PyAny>,
) -> PyResult<Vec<Record>> {
    Ok(evidence(facts)?
        .contracts(path, &read_effects(effects, 0)?)
        .unwrap_or_default())
}
#[pyfunction]
fn bind_mixed(
    facts: &Bound<'_, PyAny>,
    path: &str,
    parent: &str,
    native: &str,
    effects: &Bound<'_, PyAny>,
    report: Vec<String>,
    routes: HashSet<(String, String)>,
) -> PyResult<Option<Vec<String>>> {
    Ok(evidence(facts)?.bind(
        path,
        parent,
        native,
        &read_effects(effects, 0)?,
        &report,
        &routes,
    ))
}
#[pyfunction]
fn verify_mixed(rows: Vec<String>, built: Vec<Vec<String>>) -> PyResult<Names> {
    mixed::verify(&rows, &built).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(cell_selector, module)?)?;
    module.add_function(wrap_pyfunction!(cell_definition, module)?)?;
    module.add_function(wrap_pyfunction!(cell_candidates, module)?)?;
    module.add_function(wrap_pyfunction!(cell_emit, module)?)?;
    module.add_function(wrap_pyfunction!(verify_cells, module)?)?;
    module.add_function(wrap_pyfunction!(mixed_contracts, module)?)?;
    module.add_function(wrap_pyfunction!(bind_mixed, module)?)?;
    module.add_function(wrap_pyfunction!(verify_mixed, module)?)?;
    Ok(())
}
