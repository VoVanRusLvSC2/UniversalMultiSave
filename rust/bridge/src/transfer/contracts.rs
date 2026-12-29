//! Keep Python string subclasses intact until native code actually replaces a
//! row. Converting the entire list to plain strings would lose origin proofs.
use super::dialogs::owners;
use pyo3::{
    prelude::*,
    types::{PyDict, PyList},
};
use std::collections::HashMap;
use ums_galaxy::transfer::{
    contracts::{self, Change, Inventory, Row, Shared},
    Names, Routes,
};

fn keys(value: &Bound<'_, PyAny>) -> PyResult<Names> {
    value.try_iter()?.map(|k| k?.extract()).collect()
}
fn shared(data: &Bound<'_, PyAny>) -> PyResult<Shared> {
    let members = |name: &str| -> PyResult<Names> {
        if data.hasattr(name)? {
            keys(&data.getattr(name)?)
        } else {
            Ok(Names::new())
        }
    };
    Ok(Shared {
        recipes: keys(data)?,
        artwork: if data.hasattr("artwork")? {
            data.getattr("artwork")?.extract()?
        } else {
            Routes::new()
        },
        derived_art: members("derived_art")?,
        lists: members("lists")?,
        edits: members("edits")?,
        seat_captions: members("seat_captions")?,
        native_labels: members("native_labels")?,
        labels: members("labels")?,
        buttons: members("buttons")?,
        checkboxes: members("checkboxes")?,
        retired: members("retired")?,
        windows: members("windows")?,
    })
}
fn refine(
    report: &Bound<'_, PyList>,
    candidate: Option<&Bound<'_, PyAny>>,
    describe: impl Fn(&Row) -> Option<Change>,
) -> PyResult<()> {
    for (index, entry) in report.iter().enumerate() {
        let line = entry.extract::<String>()?;
        let Some(change) = Row::parse(&line).and_then(|row| describe(&row)) else {
            continue;
        };
        match change {
            Change::Text(text) => report.set_item(index, text)?,
            Change::Rebuild(path, reason) | Change::Surviving(path, reason) => {
                let factory = candidate.ok_or_else(|| {
                    pyo3::exceptions::PyValueError::new_err("Missing UI evidence factory")
                })?;
                report.set_item(index, factory.call1((path, reason))?)?;
            }
        }
    }
    Ok(())
}
#[pyfunction]
fn ui_layouts(report: &Bound<'_, PyList>, sizes: HashMap<String, usize>) -> PyResult<()> {
    refine(report, None, |row| row.layout(&sizes))
}
#[pyfunction]
fn ui_live(
    report: &Bound<'_, PyList>,
    owners: Routes,
    kinds: Routes,
    displaced: HashMap<String, usize>,
    factory: &Bound<'_, PyAny>,
) -> PyResult<()> {
    refine(report, Some(factory), |row| {
        row.live(&owners, &kinds, &displaced)
    })
}
#[pyfunction]
fn ui_widgets(
    report: &Bound<'_, PyList>,
    family: &Bound<'_, PyAny>,
    facts: &Bound<'_, PyDict>,
    factory: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let facts = facts.as_any();
    let data = Inventory {
        shared: shared(family)?,
        parents: owners(facts.get_item("children")?.downcast::<PyDict>()?)?,
        builders: keys(&facts.get_item("builders")?)?,
        eligible: keys(&facts.get_item("eligible")?)?,
        private: keys(&facts.get_item("private")?)?,
        panels: facts.get_item("flag_panels")?.extract()?,
        staged: owners(facts.get_item("staged")?.downcast::<PyDict>()?)?,
        verified: facts.get_item("verified_controls")?.extract()?,
    };
    refine(report, Some(factory), |row| data.describe(row))
}
#[pyfunction]
fn ui_player_images(
    report: &Bound<'_, PyList>,
    pairs: Vec<(String, String, Vec<String>)>,
) -> PyResult<()> {
    let mut rows = report.extract::<Vec<String>>()?;
    let notes = contracts::images(&mut rows, pairs);
    for (index, line) in rows.into_iter().enumerate() {
        if !report.get_item(index)?.eq(&line)? {
            report.set_item(index, line)?;
        }
    }
    for line in notes {
        report.append(line)?;
    }
    Ok(())
}
#[pyfunction]
fn ui_slots(items: Vec<(usize, String, String)>, origins: Vec<String>) -> Vec<(String, usize)> {
    let mut slots: Vec<_> = contracts::unique_slots(items, &origins)
        .into_iter()
        .collect();
    slots.sort_unstable_by_key(|(_, index)| *index);
    slots
}

#[pyfunction]
fn filter_copies(
    copies: &Bound<'_, PyDict>,
    fields: &Bound<'_, PyList>,
    private: &Bound<'_, PyDict>,
    children: &Bound<'_, PyDict>,
    imports: Names,
    shared: &Bound<'_, PyAny>,
    staged: &Bound<'_, PyAny>,
) -> PyResult<()> {
    if copies.is_empty() {
        return Ok(());
    }
    let mut available = Names::new();
    for row in fields.iter() {
        let item = super::domains::field(&row)?;
        if item.kind == "Control" && item.axes.is_empty() {
            available.insert(item.path);
        }
    }
    let (invalid, discard) = ums_galaxy::transfer::copies::filter(
        &copies.extract()?,
        &available,
        &keys(private)?,
        &owners(children)?,
        &imports,
        &keys(shared)?,
        &keys(staged)?,
    );
    for owner in invalid {
        if private.contains(&owner)? {
            private.del_item(owner)?;
        }
    }
    for key in discard {
        copies.del_item(key)?;
    }
    Ok(())
}
#[pyfunction]
fn certify_copies(
    copies: &Bound<'_, PyDict>,
    staged: &Bound<'_, PyAny>,
    report: &Bound<'_, PyList>,
    checks: &Bound<'_, PyList>,
) -> PyResult<Vec<(String, String)>> {
    let pairs = copies
        .iter()
        .map(|(k, v)| Ok((k.extract()?, v.extract()?)))
        .collect::<PyResult<_>>()?;
    let result = ums_galaxy::transfer::copies::verify(
        pairs,
        &keys(staged)?,
        &report.extract::<Vec<String>>()?,
    )
    .map_err(pyo3::exceptions::PyValueError::new_err)?;
    for key in result.remove {
        copies.del_item(key)?;
    }
    for line in result.checks {
        checks.append(line)?;
    }
    for (i, line) in result.notes {
        report.set_item(i, line)?;
    }
    Ok(result.signature.into_iter().collect())
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(ui_layouts, module)?)?;
    module.add_function(wrap_pyfunction!(ui_live, module)?)?;
    module.add_function(wrap_pyfunction!(ui_widgets, module)?)?;
    module.add_function(wrap_pyfunction!(ui_player_images, module)?)?;
    module.add_function(wrap_pyfunction!(ui_slots, module)?)?;
    module.add_function(wrap_pyfunction!(filter_copies, module)?)?;
    module.add_function(wrap_pyfunction!(certify_copies, module)?)?;
    Ok(())
}
