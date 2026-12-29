//! Adapt Recovery layer rows and existing lifetime evidence. Only a group
//! accepted by both the owner registry and the fragment verifier is published.
use super::{
    graph_controls::read_effects, live_owners::names, registry::WidgetRegistry,
    scalar_widgets::project,
};
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyString, PyTuple},
};
use ums_galaxy::{
    inventory::widget_sites::{
        dimensions::{Counts, Dimensions},
        layers::{self, Argument, Child, Family, Layer, Scope, Slots},
    },
    transfer::{Names, Routes},
};

type Obj<'a, 'py> = &'a Bound<'py, PyAny>;

fn family(row: Obj) -> PyResult<Family> {
    let mut rows = Vec::new();
    for entry in row.get_item(4)?.try_iter()? {
        let entry = entry?;
        let mut args = vec![];
        for arg in entry.get_item("args")?.try_iter()? {
            let arg = arg?;
            args.push(if arg.is_instance_of::<PyString>() {
                Argument::Expression(arg.extract()?)
            } else {
                Argument::Texture(arg.get_item("values")?.extract()?)
            });
        }
        rows.push(Layer {
            name: entry.get_item("name")?.extract()?,
            column: entry.get_item("column")?.extract()?,
            kind: entry.get_item("kind")?.extract()?,
            args,
        });
    }
    Ok(Family {
        owner: row.get_item(0)?.extract()?,
        prefix: row.get_item(1)?.extract()?,
        low: row.get_item(2)?.extract()?,
        high: row.get_item(3)?.extract()?,
        rows,
    })
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn layer_families(
    rows: Obj,
    dims: Dimensions,
    observed: Routes,
    counts: Counts,
    result: &Bound<'_, PyDict>,
    repairs: &Bound<'_, PyDict>,
    registry: PyRef<'_, WidgetRegistry>,
    profiles: &Bound<'_, PyDict>,
    effects: &Bound<'_, PyDict>,
    windows: Obj,
    pointers: Obj,
    slots: Obj,
    parse: Obj,
) -> PyResult<()> {
    let mut occupied = names(result)?;
    occupied.extend(names(repairs)?);
    let mut controls = std::collections::HashMap::new();
    for (name, row) in effects.iter() {
        if let Some(profile) = profiles.get_item(&name)? {
            controls.insert(
                name.extract()?,
                (row.get_item(0)?.extract()?, read_effects(&profile, 0)?),
            );
        }
    }
    let mut parents_with_members = Names::new();
    for (owner, recipe) in result.iter() {
        if recipe.get_item(2)?.is_truthy()? {
            parents_with_members.insert(owner.extract()?);
        }
    }
    let mut scope = Scope {
        registry: &registry.0,
        dims,
        observed,
        counts,
        windows: names(windows)?,
        pointers: names(pointers)?,
        controls,
        occupied,
        parents_with_members,
    };
    for row in rows.try_iter()? {
        let family = family(&row?)?;
        let Some(plan) = scope.compile(&family) else {
            continue;
        };
        let Some(body) = project(plan.fragment, &plan.source, parse)? else {
            continue;
        };
        let members = PyTuple::new(rows.py(), plan.fields.iter().map(|(key, _)| key))?;
        result.set_item(&family.owner, ("", body, members))?;
        scope.occupied.insert(family.owner.clone());
        scope.parents_with_members.insert(family.owner.clone());
        for (path, layout) in plan.fields {
            let record = slots.call1((
                PyTuple::new(rows.py(), layout.columns)?,
                PyTuple::new(rows.py(), layout.order)?,
            ))?;
            repairs.set_item(&path, (&family.owner, family.low, family.high, record))?;
            scope.occupied.insert(path);
        }
    }
    Ok(())
}

#[pyfunction]
fn layer_guards(children: &Bound<'_, PyDict>) -> PyResult<(Vec<String>, Vec<String>)> {
    let mut rows = Vec::new();
    for (path, entry) in children.iter() {
        let meta = entry.get_item(3)?;
        let slots = if meta.hasattr("columns")? {
            Some(Slots {
                columns: meta.getattr("columns")?.extract()?,
                order: meta.getattr("order")?.extract()?,
            })
        } else {
            None
        };
        rows.push(Child {
            path: path.extract()?,
            parent: entry.get_item(0)?.extract()?,
            low: entry.get_item(1)?.extract()?,
            high: entry.get_item(2)?.extract()?,
            slots,
        });
    }
    layers::guards(rows).map_err(PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(layer_families, module)?)?;
    module.add_function(wrap_pyfunction!(layer_guards, module)?)?;
    Ok(())
}
