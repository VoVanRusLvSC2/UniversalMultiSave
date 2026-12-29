//! Keep constructor order and bank argument types when moving the approved
//! scalar projection back into the remaining host emitters.
use super::{domains::field, names};
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyList, PySet},
};
use ums_galaxy::{
    inventory::{
        factories::{self, Body, Cell, Factories, Loops, Recipe, Row},
        policy::Field,
    },
    transfer::{Names, Routes},
};

fn recipe(name: String, row: &Bound<'_, PyAny>) -> PyResult<Recipe> {
    let owner = row.get_item(0)?.extract()?;
    let body = row.get_item(1)?;
    let members = row.get_item(2)?.extract()?;
    let body = if let Ok(rows) = body.downcast::<PyDict>() {
        let mut cells = vec![];
        for (target, entry) in rows.iter() {
            let (window, source) = if let Ok(code) = entry.extract::<String>() {
                (None, code)
            } else {
                (
                    Some(entry.get_item(0)?.extract()?),
                    entry.get_item(1)?.extract()?,
                )
            };
            cells.push(Cell {
                target: target.extract()?,
                window,
                source,
            });
        }
        Body::Indexed(cells)
    } else {
        Body::Single(body.extract()?)
    };
    Ok(Recipe {
        name,
        owner,
        body,
        members,
    })
}

fn loop_inputs(scripts: &Bound<'_, PyAny>, observed: Names, conflicts: Names) -> PyResult<Loops> {
    let mut inputs = Loops {
        observed,
        conflicts,
        direct: names(scripts, "direct_claims")?,
        borrowed: names(scripts, "borrowed_controls")?,
        effects: names(scripts, "registered_effects")?,
        payloads: names(scripts, "loop_payloads")?,
        ..Default::default()
    };
    let recipes = scripts.getattr("scalar_widgets")?;
    for (name, row) in recipes.downcast::<PyDict>()?.iter() {
        let members = row
            .get_item(2)?
            .try_iter()?
            .map(|entry| entry?.extract())
            .collect::<PyResult<_>>()?;
        inputs.members.insert(name.extract()?, members);
    }
    for (name, row) in scripts
        .getattr("loop_children")?
        .downcast::<PyDict>()?
        .iter()
    {
        let body = row.get_item(3)?;
        let layers = if body.hasattr("columns")? {
            Some(body.getattr("columns")?.extract()?)
        } else {
            None
        };
        inputs.children.insert(
            name.extract()?,
            Row {
                parent: row.get_item(0)?.extract()?,
                low: row.get_item(1)?.extract()?,
                high: row.get_item(2)?.extract()?,
                layers,
            },
        );
    }
    Ok(inputs)
}

fn fields(rows: &Bound<'_, PyList>) -> PyResult<Vec<Field>> {
    rows.iter().map(|row| field(&row)).collect()
}

#[pyfunction]
fn loop_repairs<'py>(
    rows: &Bound<'py, PyList>,
    scripts: &Bound<'py, PyAny>,
    scalar: &Bound<'py, PyDict>,
    observed: Names,
    conflicts: Names,
) -> PyResult<Bound<'py, PyDict>> {
    let output = PyDict::new(scripts.py());
    let children = scripts.getattr("loop_children")?;
    if children.is_empty()? {
        return Ok(output);
    }
    let mut roots = Names::new();
    for (name, row) in scalar.iter() {
        if !row.get_item(0)?.is_truthy()? {
            roots.insert(name.extract()?);
        }
    }
    let inputs = loop_inputs(scripts, observed, conflicts)?;
    for (path, key) in inputs.repairs(&fields(rows)?, &roots) {
        output.set_item(path, children.get_item(key)?)?;
    }
    Ok(output)
}

#[pyfunction]
fn observed_families<'py>(
    rows: &Bound<'py, PyList>,
    scripts: &Bound<'py, PyAny>,
    observed: Names,
    conflicts: Names,
    report: &Bound<'py, PyList>,
) -> PyResult<Bound<'py, PyDict>> {
    let inputs = loop_inputs(scripts, observed, conflicts)?;
    let recipes = scripts
        .getattr("scalar_widgets")?
        .downcast_into::<PyDict>()?;
    let recipes = recipes
        .iter()
        .map(|(key, row)| recipe(key.extract()?, &row))
        .collect::<PyResult<Vec<_>>>()?;
    let missing = if inputs.payloads.is_empty() && inputs.children.is_empty() {
        Names::new()
    } else {
        let roots = recipes
            .iter()
            .filter(|row| row.owner.is_empty())
            .map(|row| row.name.clone())
            .collect();
        inputs.missing(&inputs.repairs(&fields(rows)?, &roots))
    };
    let compiled = Factories::build(&recipes, &inputs.observed, &inputs.borrowed, &missing)
        .map_err(PyValueError::new_err)?;
    let output = PyDict::new(scripts.py());
    for (name, constructor) in compiled.code {
        output.set_item(name, constructor)?;
    }
    for note in compiled.notes {
        report.append(note)?;
    }
    Ok(output)
}

#[pyfunction]
fn expand_fixed_controls<'py>(
    rows: &Bound<'py, PyList>,
    observed: &Bound<'py, PySet>,
    compiled: Names,
) -> PyResult<(Bound<'py, PyList>, Routes)> {
    if !compiled.iter().any(|key| key.contains('[')) {
        return Ok((rows.clone(), Routes::new()));
    }
    let fields = fields(rows)?;
    let result = factories::expand(&fields, &observed.extract()?, &compiled)
        .map_err(PyValueError::new_err)?;
    let expanded = PyList::empty(rows.py());
    for (index, target) in result.cells {
        if let Some(target) = target {
            observed.add(&target)?;
            expanded.append((target, &fields[index].kind, PyList::empty(rows.py())))?;
        } else {
            expanded.append(rows.get_item(index)?)?;
        }
    }
    Ok((expanded, result.fallback))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(loop_repairs, module)?)?;
    module.add_function(wrap_pyfunction!(observed_families, module)?)?;
    module.add_function(wrap_pyfunction!(expand_fixed_controls, module)?)?;
    Ok(())
}
