//! Adapt Recovery array facts and keep legacy schema tuples at the boundary.
use pyo3::prelude::*;
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    inventory::stock::{Cells, Child, Part, Roster, Rule, Slots, Startup},
    transfer::{Names, Routes},
};

type Scope = (Routes, Names, Names);
type Layout = (usize, String, bool, Cells);
type Attachment = (String, String, String, String, usize, usize, usize, usize);
type ArrayFact = (String, usize, bool, Vec<String>);
type ChildFact = (
    String,
    String,
    String,
    String,
    usize,
    Option<(usize, usize)>,
    usize,
    Vec<String>,
);
type Edit<T> = (usize, String, String, T);

type CheckedStock = (Vec<(String, Layout)>, Vec<Attachment>);
fn array((path, slots): (String, Slots)) -> (String, Layout) {
    (path, (slots.width, slots.kind, slots.sized, slots.cells))
}

fn attachment(part: Part) -> Attachment {
    (
        part.path,
        part.panel,
        part.kind,
        part.slots,
        part.offset,
        part.width,
        part.low,
        part.high,
    )
}

#[pyfunction]
fn checked_stock(rows: Vec<String>) -> PyResult<CheckedStock> {
    let verified = ums_galaxy::inventory::stock::report::verify(&rows)
        .map_err(pyo3::exceptions::PyValueError::new_err)?;
    Ok((
        verified.arrays.into_iter().map(array).collect(),
        verified.children.into_iter().map(attachment).collect(),
    ))
}

fn context(rows: &Bound<'_, PyAny>, scope: Scope, report: Vec<String>) -> PyResult<Startup> {
    let mut fields = Vec::new();
    for row in rows.try_iter()? {
        let row = row?;
        if row.get_item(1)?.extract::<String>()? == "Control" {
            fields.push(crate::transfer::domains::field(&row)?);
        }
    }
    let (triggers, shared, imports) = scope;
    Ok(Startup::new(fields, triggers, shared, imports, report))
}

#[pyfunction]
fn stock_arrays(
    rows: &Bound<'_, PyAny>,
    scope: Scope,
    report: Vec<String>,
    facts: Vec<ArrayFact>,
    bindings: HashMap<String, Vec<Rule>>,
    positioned: Names,
    excluded: Names,
) -> PyResult<Vec<Edit<(String, Layout)>>> {
    let ctx = context(rows, scope, report)?;
    let mut edits = vec![];
    let mut claimed = HashSet::new();
    for (name, width, sized, chain) in facts {
        let Some(rules) = bindings.get(&format!("{name}[i0]")) else {
            continue;
        };
        let candidate = Roster {
            name,
            width,
            sized,
            chain,
        };
        if let Some(change) = ctx.roster(candidate, rules, &positioned, &excluded) {
            if !claimed.insert(change.row) {
                continue;
            }
            edits.push((change.row, change.message, change.note, array(change.value)));
        }
    }
    Ok(edits)
}

#[pyfunction]
fn stock_children(
    rows: &Bound<'_, PyAny>,
    scope: Scope,
    report: Vec<String>,
    facts: Vec<ChildFact>,
    panels: Names,
    targets: HashMap<String, HashSet<usize>>,
) -> PyResult<Vec<Edit<Attachment>>> {
    let ctx = context(rows, scope, report)?;
    let mut edits = vec![];
    let mut claimed = HashSet::new();
    for (name, panel, kind, base, offset, range, writes, chain) in facts {
        let candidate = Child {
            name,
            panel,
            kind,
            base,
            offset,
            range,
            writes,
            chain,
        };
        if let Some(change) = ctx.child(candidate, &panels, &targets) {
            if !claimed.insert(change.row) {
                continue;
            }
            edits.push((
                change.row,
                change.message,
                change.note,
                attachment(change.value),
            ));
        }
    }
    Ok(edits)
}

#[pyfunction]
fn stock_layout_symbol(field: &str) -> String {
    Slots::symbol(field)
}

#[pyfunction]
fn stock_layout(field: &str, layout: Layout, phase: usize) -> String {
    let (width, kind, sized, cells) = layout;
    let plan = Slots {
        width,
        kind,
        sized,
        cells,
    };
    if phase == 0 {
        plan.render(field)
    } else {
        plan.guard(field, phase)
    }
}

#[pyfunction]
fn stock_attachment(part: Attachment, before: bool) -> String {
    let (path, panel, kind, slots, offset, width, low, high) = part;
    Part {
        path,
        panel,
        kind,
        slots,
        offset,
        width,
        low,
        high,
    }
    .guard(before)
}

#[pyfunction]
fn stock_paths(
    entries: &Bound<'_, PyAny>,
    positioned: Names,
    positions: &Bound<'_, PyAny>,
) -> PyResult<(Vec<String>, Names)> {
    let mut recipes = Vec::new();
    for pair in entries.try_iter()? {
        let pair = pair?;
        let mut rules = Vec::new();
        for row in pair.get_item(1)?.try_iter()? {
            let row = row?;
            rules.push((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
            ));
        }
        recipes.push((pair.get_item(0)?.extract()?, rules));
    }
    let mut startup = Vec::new();
    for row in positions.try_iter()? {
        let row = row?;
        startup.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
            row.get_item(3)?.extract()?,
            row.get_item(4)?.extract()?,
            row.get_item(5)?.extract()?,
        ));
    }
    ums_galaxy::inventory::stock::layouts::resolve(&recipes, positioned, startup)
        .map_err(pyo3::exceptions::PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(stock_paths, module)?)?;
    module.add_function(wrap_pyfunction!(checked_stock, module)?)?;
    module.add_function(wrap_pyfunction!(stock_arrays, module)?)?;
    module.add_function(wrap_pyfunction!(stock_children, module)?)?;
    module.add_function(wrap_pyfunction!(stock_layout_symbol, module)?)?;
    module.add_function(wrap_pyfunction!(stock_layout, module)?)?;
    module.add_function(wrap_pyfunction!(stock_attachment, module)?)?;
    Ok(())
}
