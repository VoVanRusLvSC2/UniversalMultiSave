//! Adapt one Recovery field table and its fragment parser. Keep evaluation
//! of the AST in the existing worker, and decisions about replay in Rust.
use super::{
    live_owners::names,
    widget_sites::{records, rows, syntax},
};
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyTuple},
};
use ums_galaxy::{
    inventory::factories::{Body, Recipe},
    inventory::widget_sites::{
        builders::{Builders, Scope},
        dimensions::{self, Counts, Dimensions, Handles, Type},
        fragment::{Fragment, CREATORS},
        late::Late,
    },
    transfer::{Names, Routes},
};

fn handles(tree: &Bound<'_, PyAny>) -> PyResult<Handles> {
    let state = tree.get_item("state")?;
    let facts = tree.get_item("widgets")?;
    let mut result = Handles::default();
    for row in state.get_item("globals")?.try_iter()? {
        let row = row?;
        result.globals.insert(
            row.get_item(0)?.extract()?,
            Type {
                name: row.get_item(1)?.extract()?,
                dims: row.get_item(2)?.extract()?,
            },
        );
    }
    for record in state.get_item("records")?.try_iter()? {
        let record = record?;
        let owner = record.get_item(0)?.extract::<String>()?;
        for entry in record.get_item(1)?.try_iter()? {
            let entry = entry?;
            result.fields.insert(
                (owner.clone(), entry.get_item(0)?.extract()?),
                Type {
                    name: entry.get_item(1)?.extract()?,
                    dims: entry.get_item(2)?.extract()?,
                },
            );
        }
    }
    result.unsafe_names = names(&records(&facts, "unsafeScalar")?)?;
    result
        .unsafe_names
        .extend(names(&records(&facts, "invalidWrites")?)?);
    result.whole = names(&records(tree, "wholeRecords")?)?;
    for (name, value) in rows::<(String, String)>(tree, "intConstants")? {
        if value.len() < 10 && value.bytes().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = value.parse() {
                result.constants.insert(name, n);
            }
        }
    }
    Ok(result)
}
#[pyfunction]
fn widget_dimensions<'py>(
    tree: &Bound<'py, PyAny>,
    candidates: &Bound<'py, PyAny>,
    records_only: bool,
) -> PyResult<(Bound<'py, PyDict>, usize)> {
    let (dims, evaluated) = handles(tree)?
        .resolve(&names(candidates)?, records_only)
        .map_err(PyValueError::new_err)?;
    let result = PyDict::new(tree.py());
    for (name, axes) in dims {
        result.set_item(name, PyTuple::new(tree.py(), axes)?)?;
    }
    Ok((result, evaluated))
}
#[pyfunction]
fn fixed_widget_slots<'py>(
    facts: &Bound<'py, PyAny>,
    dimensions: Dimensions,
    counts: Counts,
    observed: Routes,
) -> PyResult<Bound<'py, PyDict>> {
    let result = PyDict::new(facts.py());
    for (name, slots) in dimensions::literal_cells(
        rows(facts, "literalSlots")?,
        &dimensions,
        &counts,
        &observed,
    ) {
        result.set_item(name, slots)?;
    }
    Ok(result)
}
#[pyfunction]
fn widget_loop_members<'py>(
    plan: &Bound<'py, PyDict>,
    leaves: Dimensions,
    observed: Routes,
    counts: Counts,
) -> PyResult<Bound<'py, PyDict>> {
    let loops = plan
        .get_item("loopFamilies")?
        .ok_or_else(|| PyValueError::new_err("Missing widget loops"))?
        .downcast_into::<PyDict>()?;
    let dialogs = plan
        .get_item("dialogs")?
        .ok_or_else(|| PyValueError::new_err("Missing dialog bodies"))?;
    let result = PyDict::new(plan.py());
    for (owner, data) in loops.iter() {
        if !dialogs.contains(&owner)? {
            continue;
        }
        let mut groups = vec![];
        for range in data.get_item(0)?.try_iter()? {
            let range = range?;
            groups.push((
                range.get_item(0)?.extract()?,
                range.get_item(1)?.extract()?,
                range.get_item(2)?.extract()?,
            ));
        }
        if let Some(fields) = dimensions::loop_members(
            groups,
            data.get_item(1)?.extract()?,
            &leaves,
            &counts,
            &observed,
        ) {
            result.set_item(owner, fields)?;
        }
    }
    Ok(result)
}

#[pyfunction]
fn project_widgets(
    body: &str,
    required: Vec<String>,
    indexed: &Bound<'_, PyAny>,
    bounded: bool,
    borrowed: &Bound<'_, PyAny>,
    layered: bool,
    parse: &Bound<'_, PyAny>,
) -> PyResult<Option<String>> {
    let fragment = Fragment {
        required,
        indexed: names(indexed)?,
        borrowed: names(borrowed)?,
        bounded,
        layered,
    };
    project(fragment, body, parse)
}
pub(super) fn project(
    fragment: Fragment,
    body: &str,
    parse: &Bound<'_, PyAny>,
) -> PyResult<Option<String>> {
    let text = fragment.source(body);
    let tree = parse.call1((&text,))?;
    if tree.get_item("errors")?.is_truthy()? {
        return Ok(None);
    }
    let mut calls = vec![];
    for call in tree.get_item("calls")?.try_iter()? {
        let call = call?;
        calls.push((
            call.get_item(0)?.extract()?,
            call.get_item(1)?.extract()?,
            call.get_item(3)?.extract()?,
        ));
    }
    fragment
        .emit(&text, &syntax(&tree)?, &calls)
        .map_err(PyValueError::new_err)
}
fn read_builders(
    plan: &Bound<'_, PyAny>,
    registered: &Bound<'_, PyDict>,
    repair: bool,
) -> PyResult<Builders> {
    let mut result = Builders {
        windows: plan.get_item("dialogs")?.extract()?,
        loops: names(&records(plan, "loopFamilies")?)?,
        ..Default::default()
    };
    for (name, row) in plan.get_item("children")?.downcast::<PyDict>()?.iter() {
        result.controls.insert(
            name.extract()?,
            (row.get_item(0)?.extract()?, row.get_item(1)?.extract()?),
        );
    }
    for (name, members) in registered.iter() {
        result
            .registered
            .push((name.extract()?, members.extract()?));
    }
    for entry in records(plan, "repeated")?.try_iter()? {
        let entry = entry?;
        let mut children = vec![];
        for pair in entry.get_item(3)?.try_iter()? {
            let pair = pair?;
            children.push((pair.get_item(0)?.extract()?, pair.get_item(1)?.extract()?));
        }
        result.repeated.push((
            entry.get_item(0)?.extract()?,
            entry.get_item(1)?.extract()?,
            entry.get_item(2)?.extract()?,
            children,
        ));
    }
    if repair {
        result.repairs = rows(plan, "loopChildren")?;
    }
    Ok(result)
}
fn save_recipe(result: &Bound<'_, PyDict>, row: Recipe) -> PyResult<()> {
    let members = PyTuple::new(result.py(), row.members)?;
    match row.body {
        Body::Single(source) => result.set_item(row.name, (row.owner, source, members)),
        Body::Indexed(cells) => {
            let body = PyDict::new(result.py());
            for cell in cells {
                if let Some(window) = cell.window {
                    body.set_item(cell.target, (window, cell.source))?;
                } else {
                    body.set_item(cell.target, cell.source)?;
                }
            }
            result.set_item(row.name, (row.owner, body, members))
        }
    }
}
#[pyfunction]
fn widget_families<'py>(
    plan: &Bound<'py, PyAny>,
    registered: &Bound<'py, PyDict>,
    cells: &Bound<'py, PyDict>,
    evidence: &Bound<'py, PyAny>,
    outputs: &Bound<'py, PyTuple>,
    parse: &Bound<'py, PyAny>,
) -> PyResult<(Bound<'py, PyDict>, Names)> {
    let equivalent = outputs.get_item(0)?;
    let repairs = outputs.get_item(1)?;
    let builders = read_builders(plan, registered, !repairs.is_none())?;
    let scope = read_scope(evidence, cells)?;
    let compiled = builders.bind(&scope, |query, code| project(query, code, parse))?;
    let result = PyDict::new(plan.py());
    for row in compiled.recipes {
        save_recipe(&result, row)?;
    }
    let mut repeated = Names::new();
    for (name, count) in compiled.equivalent {
        if !equivalent.is_none() {
            equivalent.set_item(&name, count)?;
        }
        repeated.insert(name);
    }
    for (name, parent, lo, hi, body) in compiled.repairs {
        repairs.set_item(name, (parent, lo, hi, body))?;
    }
    Ok((result, repeated))
}
fn read_scope(evidence: &Bound<'_, PyAny>, cells: &Bound<'_, PyDict>) -> PyResult<Scope> {
    let mut scope = Scope {
        counts: evidence.get_item("counts")?.extract()?,
        observed: evidence.get_item("observed")?.extract()?,
        eligible: evidence.get_item("eligible")?.extract()?,
        candidates: evidence.get_item("candidates")?.extract()?,
        borrowed: evidence.get_item("borrowed")?.extract()?,
        workers: names(&evidence.get_item("workers")?)?,
        ..Default::default()
    };
    for (name, slots) in cells.iter() {
        scope.slots.push((name.extract()?, slots.extract()?));
    }
    Ok(scope)
}
#[pyfunction]
fn late_widgets(
    tree: &Bound<'_, PyAny>,
    plan: &Bound<'_, PyAny>,
    result: &Bound<'_, PyDict>,
    evidence: &Bound<'_, PyAny>,
    outputs: &Bound<'_, PyTuple>,
    parse: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let delayed = outputs.get_item(0)?;
    let repairs = outputs.get_item(1)?;
    let facts = tree.get_item("widgets")?;
    let scope = read_scope(
        evidence,
        &evidence.get_item("slots")?.downcast_into::<PyDict>()?,
    )?;
    let mut late = Late {
        registrations: rows(&facts, "registrations")?,
        delayed: rows(&facts, "delayedChildren")?,
        repeated: evidence.get_item("repeated")?.extract()?,
        dimensions: evidence.get_item("dimensions")?.extract()?,
        ..Default::default()
    };
    if !delayed.is_none() && !late.repeated.is_empty() {
        late.explicit = rows(&facts, "explicitChildren")?;
        late.eligible = scope.eligible.clone();
        for row in tree.get_item("state")?.get_item("globals")?.try_iter()? {
            let row = row?;
            let key = row.get_item(0)?.extract::<String>()?;
            if row.get_item(1)?.eq("int")?
                && !row.get_item(2)?.is_truthy()?
                && scope.candidates.contains(&key)
                && scope.counts.get(&key) == Some(&1)
            {
                late.eligible.insert(key);
            }
        }
    }
    if !repairs.is_none() {
        late.repairs = names(&repairs)?;
        late.detached = rows(plan, "detachedRows")?;
    }
    for (field, row) in result.iter() {
        let key = field.extract::<String>()?;
        if !row.get_item(0)?.is_truthy()? && !row.get_item(1)?.is_instance_of::<PyDict>() {
            late.hosts.insert(key.clone(), row.get_item(2)?.extract()?);
        }
        late.fields.insert(key);
    }
    let additions = late.bind(&scope, |query, code| project(query, code, parse))?;
    for (owner, member) in additions.members {
        let row = result
            .get_item(&owner)?
            .ok_or_else(|| PyValueError::new_err("Missing constructor owner"))?;
        let mut members = row.get_item(2)?.extract::<Vec<String>>()?;
        members.push(member);
        result.set_item(
            owner,
            (
                row.get_item(0)?,
                row.get_item(1)?,
                PyTuple::new(result.py(), members)?,
            ),
        )?;
    }
    for row in additions.controls {
        if !delayed.is_none() {
            let targets = match &row.body {
                Body::Single(_) => vec![&row.name],
                Body::Indexed(cells) => cells.iter().map(|c| &c.target).collect(),
            };
            delayed.set_item(&row.name, (&row.owner, PyTuple::new(result.py(), targets)?))?;
        }
        save_recipe(result, row)?;
    }
    for (field, owner, lo, hi, text) in additions.loops {
        repairs.set_item(field, (owner, lo, hi, text))?;
    }
    Ok(())
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("WIDGET_CREATORS", PyTuple::new(module.py(), CREATORS)?)?;
    module.add_function(wrap_pyfunction!(late_widgets, module)?)?;
    module.add_function(wrap_pyfunction!(widget_families, module)?)?;
    module.add_function(wrap_pyfunction!(widget_dimensions, module)?)?;
    module.add_function(wrap_pyfunction!(fixed_widget_slots, module)?)?;
    module.add_function(wrap_pyfunction!(widget_loop_members, module)?)?;
    module.add_function(wrap_pyfunction!(project_widgets, module)?)?;
    Ok(())
}
