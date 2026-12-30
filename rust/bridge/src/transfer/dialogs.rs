//! Ordered Python mappings carry the constructor order chosen by Recovery.
//! Keep Python callbacks only at the AST constructor-guard boundary.
use super::names;
use pyo3::{
    prelude::*,
    types::{PyBool, PyDict, PyList, PyString},
};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::dialogs::{Claim, Control, Edge, Staged, Workers},
    keys::binding_key,
    transfer::{
        dialogs::{self, children::Inputs, Families},
        Names, Routes,
    },
};

fn families(rows: &Bound<'_, PyDict>) -> PyResult<Families> {
    rows.iter()
        .map(|(owner, members)| Ok((owner.extract()?, members.extract()?)))
        .collect()
}
pub(super) fn owners(rows: &Bound<'_, PyDict>) -> PyResult<Routes> {
    rows.iter()
        .map(|(child, row)| Ok((child.extract()?, row.get_item(0)?.extract()?)))
        .collect()
}
fn control(child: &Bound<'_, PyAny>, row: &Bound<'_, PyAny>) -> PyResult<Control> {
    Ok(Control {
        child: child.extract()?,
        callback: row.get_item(0)?.extract()?,
        trigger: row.get_item(1)?.extract()?,
        kind: row.get_item(2)?.extract()?,
        writes: row.get_item(3)?.extract()?,
    })
}
fn staged(child: &Bound<'_, PyAny>, row: &Bound<'_, PyAny>) -> PyResult<Staged> {
    Ok(Staged {
        control: control(child, row)?,
        fade: row.get_item(4)?.is_truthy()?,
        members: row.get_item(5)?.extract()?,
        profile: (7..row.len()?)
            .map(|i| row.get_item(i)?.extract())
            .collect::<PyResult<_>>()?,
    })
}
fn edge(row: &Bound<'_, PyAny>) -> PyResult<Edge> {
    if row.len()? != 2 {
        return Ok(Edge::Other);
    }
    let mode = row.get_item(1)?;
    let target = row.get_item(0)?.extract()?;
    Ok(if mode.is_instance_of::<PyBool>() {
        if mode.is_truthy()? {
            Edge::Child(target)
        } else {
            Edge::Parent(target)
        }
    } else if mode.is_instance_of::<PyString>() && mode.extract::<String>()? == "profile" {
        Edge::Profile(target)
    } else {
        Edge::Other
    })
}

type ChildPlan = (
    Names,
    Names,
    Names,
    Names,
    Vec<Claim>,
    Vec<Claim>,
    Families,
    Vec<String>,
    Vec<String>,
    Vec<String>,
);
#[pyfunction]
#[pyo3(signature=(scripts, fields, children, private, scalar, flags, images, **options))]
#[allow(clippy::too_many_arguments)]
fn child_plan(
    scripts: &Bound<'_, PyAny>,
    fields: &Bound<'_, PyList>,
    children: &Bound<'_, PyDict>,
    private: &Bound<'_, PyDict>,
    scalar: &Bound<'_, PyDict>,
    flags: &Bound<'_, PyDict>,
    images: &Bound<'_, PyDict>,
    options: Option<&Bound<'_, PyDict>>,
) -> PyResult<ChildPlan> {
    let opts = options
        .ok_or_else(|| pyo3::exceptions::PyTypeError::new_err("Missing dialog inputs"))?
        .as_any();
    let fields = fields
        .iter()
        .map(|row| super::domains::field(&row))
        .collect::<PyResult<Vec<_>>>()?;
    let factories = scalar
        .iter()
        .map(|(name, row)| {
            Ok((
                name.extract()?,
                row.get_item(0)?.is_truthy()?,
                row.get_item(1)?.extract()?,
            ))
        })
        .collect::<PyResult<_>>()?;
    let flags = flags
        .iter()
        .map(|(child, row)| control(&child, &row))
        .collect::<PyResult<Vec<_>>>()?;
    let images = images
        .iter()
        .map(|(child, row)| staged(&child, &row))
        .collect::<PyResult<Vec<_>>>()?;
    let mut workers = Workers::default();
    if !images.is_empty() {
        for value in scripts
            .getattr("staged_bindings")?
            .call_method0("values")?
            .try_iter()?
        {
            let value = value?;
            let edges = value
                .get_item(1)?
                .try_iter()?
                .map(|pair| edge(&pair?))
                .collect::<PyResult<_>>()?;
            workers.record(value.get_item(0)?.extract()?, edges);
        }
    }
    let input = Inputs {
        flags,
        images,
        workers,
        factories,
        parents: owners(children)?,
        families: families(private)?,
        imports: names(scripts, "include_names")?,
        builders: opts.get_item("builders")?.extract()?,
        shared: opts.get_item("shared")?.extract()?,
        specialized: opts.get_item("specialized")?.extract()?,
        initializers: opts.get_item("initializers")?.extract()?,
        copies: opts.get_item("copies")?.extract()?,
        image_candidates: opts.get_item("image_candidates")?.extract()?,
        moving: opts.get_item("moving")?.extract()?,
        positioned: opts.get_item("positioned")?.extract()?,
        rebuild: opts.get_item("rebuild")?.is_truthy()?,
        forget: opts.get_item("forget")?.is_truthy()?,
        guards: opts.get_item("guards")?.extract()?,
    };
    let plan = input.plan(&fields);
    Ok((
        plan.eligible,
        plan.children,
        plan.private,
        plan.discard,
        plan.direct,
        plan.staged,
        plan.panels,
        plan.extra,
        plan.lines,
        plan.notes,
    ))
}

#[pyfunction]
fn retire_dialogs(
    private: &Bound<'_, PyDict>,
    children: Names,
    imports: Names,
    keys: Routes,
    indexed: bool,
) -> PyResult<(Names, Vec<String>, Vec<String>)> {
    let out = dialogs::retirement(families(private)?, &children, &imports, &keys, indexed);
    Ok((out.owners, out.code, out.notes))
}
#[pyfunction]
fn reset_labels(
    staged: &Bound<'_, PyDict>,
    panels: &Bound<'_, PyDict>,
) -> PyResult<(Names, Vec<String>)> {
    let out = dialogs::label_resets(&owners(staged)?, families(panels)?);
    Ok((out.owners, out.code))
}
#[pyfunction]
fn inherited_labels(
    labels: BTreeMap<String, String>,
    scalar: &Bound<'_, PyDict>,
) -> PyResult<(Routes, Vec<String>, Vec<String>)> {
    Ok(dialogs::inherited(labels, &owners(scalar)?))
}

#[pyfunction]
fn dialog_constructors(
    lines: &Bound<'_, PyList>,
    report: &Bound<'_, PyList>,
    children: &Bound<'_, PyDict>,
    builders: &Bound<'_, PyDict>,
    eligible: Names,
    paired: Names,
    guard: &Bound<'_, PyAny>,
) -> PyResult<()> {
    for (name, row) in children.iter() {
        let field: String = name.extract()?;
        let owner: String = row.get_item(0)?.extract()?;
        let key = binding_key(&field, "Control");
        let body: String = guard.call1((row.get_item(1)?, &key))?.extract()?;
        let (code, note) = dialogs::constructor(&field, Some(&owner), &body, &key);
        lines.append(code)?;
        if let Some(note) = note {
            report.append(note)?;
        }
    }
    for (name, row) in builders.iter() {
        let field: String = name.extract()?;
        if !eligible.contains(&field) {
            continue;
        }
        let key = binding_key(&field, "Dialog");
        let body: String = guard
            .call1((row, &key, paired.contains(&field)))?
            .extract()?;
        lines.append(dialogs::constructor(&field, None, &body, &key).0)?;
    }
    Ok(())
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(child_plan, module)?)?;
    module.add_function(wrap_pyfunction!(retire_dialogs, module)?)?;
    module.add_function(wrap_pyfunction!(reset_labels, module)?)?;
    module.add_function(wrap_pyfunction!(inherited_labels, module)?)?;
    module.add_function(wrap_pyfunction!(dialog_constructors, module)?)?;
    Ok(())
}
