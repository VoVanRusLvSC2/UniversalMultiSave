//! Adapt Recovery array proofs without changing the order or the scalar
//! types in the existing bank signature.
use super::{domains::field, names};
use pyo3::{
    prelude::*,
    types::{PyDict, PyList, PyTuple},
};
use ums_galaxy::{
    inventory::startup_controls::{Candidates, Groups, Panel, Producer, Slots},
    transfer::{startup_controls::emit, Routes},
};

fn slots(items: &Bound<'_, PyAny>) -> PyResult<Slots> {
    items
        .call_method0("items")?
        .try_iter()?
        .map(|pair| pair?.extract())
        .collect()
}
fn groups(items: &Bound<'_, PyAny>) -> PyResult<Groups> {
    items
        .try_iter()?
        .map(|key| {
            let key = key?;
            Ok((key.extract()?, slots(&items.get_item(&key)?)?))
        })
        .collect()
}
fn panel(row: &Bound<'_, PyAny>) -> PyResult<Panel> {
    Ok(Panel {
        trigger: row.get_item(0)?.extract()?,
        callback: row.get_item(1)?.extract()?,
        local: row.get_item(2)?.extract()?,
        base: row.get_item(3)?.extract()?,
        slot: row.get_item(4)?.extract()?,
        kind: row.get_item(5)?.extract()?,
        groups: groups(&row.get_item(6)?)?,
    })
}

type Signature<'py> = (Bound<'py, PyTuple>, Bound<'py, PyTuple>);

#[pyfunction]
fn startup_controls<'py>(
    scripts: &Bound<'py, PyAny>,
    rows: &Bound<'py, PyList>,
    initializers: Routes,
    producers: &Bound<'py, PyDict>,
    report: &Bound<'py, PyList>,
    checks: &Bound<'py, PyList>,
    lines: &Bound<'py, PyList>,
) -> PyResult<Signature<'py>> {
    let py = scripts.py();
    let locals = scripts.getattr("local_panels")?.downcast_into::<PyList>()?;
    if producers.is_empty() && locals.is_empty() {
        return Ok((PyTuple::empty(py), PyTuple::empty(py)));
    }
    let mut input = Candidates {
        initializers,
        imports: names(scripts, "include_names")?,
        panels: locals
            .iter()
            .map(|row| panel(&row))
            .collect::<PyResult<_>>()?,
        ..Default::default()
    };
    for (name, row) in producers.iter() {
        input.producers.insert(
            name.extract()?,
            Producer {
                callback: row.get_item(0)?.extract()?,
                trigger: row.get_item(1)?.extract()?,
                slots: slots(&row.get_item(2)?)?,
            },
        );
    }
    let mut owners = vec![];
    let mut labels = vec![];
    if !input.panels.is_empty() {
        let workers = scripts.getattr("staged_bindings")?;
        for owner in workers.try_iter()? {
            let owner = owner?;
            input
                .workers
                .push(workers.get_item(&owner)?.get_item(0)?.extract()?);
            labels.push(owner.str()?.extract()?);
            owners.push(owner);
        }
    }
    let fields = rows
        .iter()
        .map(|row| field(&row))
        .collect::<PyResult<Vec<_>>>()?;
    let plan = input.plan(&fields, &report.extract::<Vec<String>>()?);
    let output = emit(&plan, &labels);
    let arrays = PyList::empty(py);
    for array in plan.arrays {
        let path = format!("{}[i0]", array.field);
        let slots = PyTuple::new(py, array.slots)?;
        if let Some(parent) = array.parent {
            arrays.append((path, array.callback, slots, parent))?;
        } else {
            arrays.append((path, array.callback, slots))?;
        }
    }
    locals.call_method0("clear")?;
    for host in plan.hosts {
        locals.append((
            &owners[host.owner],
            host.local,
            host.child,
            host.kind,
            host.key,
        ))?;
    }
    for (i, value) in output.verdicts {
        report.set_item(i, value)?;
    }
    for row in output.notes {
        report.append(row)?;
    }
    for line in output.lines {
        lines.append(line)?;
    }
    for check in output.checks {
        checks.append(check)?;
    }
    Ok((locals.to_tuple(), arrays.to_tuple()))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(startup_controls, module)?)?;
    Ok(())
}
