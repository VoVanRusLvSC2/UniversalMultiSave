//! Translate resolved UI plans, never raw Galaxy source. Factory analysis is
//! complete before any of the save, preflight or repair passes are emitted.
use super::{Lines, TransferStep};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::registered::{self, Creator, Slot, Target, Widget};

fn slot(value: &Bound<'_, PyAny>) -> PyResult<Slot> {
    let panel = value.getattr("panel")?;
    Ok(Slot {
        kind: value.getattr("kind")?.extract()?,
        parent: value.getattr("parent")?.extract()?,
        branches: value.getattr("branches")?.extract()?,
        borrowed: value.getattr("borrowed")?.extract()?,
        replay_parent: value.getattr("replay_parent")?.extract()?,
        root_dialog: value.getattr("root_dialog")?.extract()?,
        panel: if panel.is_truthy()? {
            Some((
                panel.get_item(0)?.extract()?,
                panel.get_item(1)?.str()?.to_string(),
                panel.get_item(2)?.str()?.to_string(),
            ))
        } else {
            None
        },
    })
}

#[pyfunction]
fn slot_guard(value: &Bound<'_, PyAny>, stmt: &str, handle: &str, save: bool) -> PyResult<String> {
    Ok(slot(value)?.guard(stmt, handle, save))
}

#[pyfunction]
fn slot_owns(value: &Bound<'_, PyAny>, key: &str, handle: &str) -> PyResult<String> {
    Ok(slot(value)?.owns(key, handle))
}

#[pyfunction]
fn variant_guard(children: Vec<String>) -> String {
    registered::variant_guard(&children)
}
#[pyfunction]
fn borrowed_guard(path: &str, low: usize, high: usize) -> String {
    registered::borrowed_guard(path, low, high)
}

fn creator(ui: &Bound<'_, PyAny>, path: &str) -> PyResult<Option<(String, Creator)>> {
    let children = ui.getattr("loop_children")?;
    if children.contains(path)? {
        let record = children.get_item(path)?;
        let parent = record.get_item(0)?.extract()?;
        let low = record.get_item(1)?.extract()?;
        let high = record.get_item(2)?.extract()?;
        let body = record.get_item(3)?;
        let kind = if body.hasattr("columns")? {
            let columns = body.getattr("columns")?.extract::<Vec<Option<usize>>>()?;
            Creator::Layers {
                low,
                high,
                columns: columns.into_iter().flatten().collect(),
            }
        } else {
            Creator::Loop {
                low,
                high,
                code: body.extract()?,
            }
        };
        return Ok(Some((parent, kind)));
    }
    let scalar = ui.getattr("scalar")?;
    if scalar.contains(path)? {
        return Ok(Some((
            scalar.get_item(path)?.get_item(0)?.extract()?,
            Creator::Scalar,
        )));
    }
    let indexed = ui.getattr("rebuild")?;
    if !indexed.contains(path)? {
        return Ok(None);
    }
    let record = indexed.get_item(path)?;
    let args = record.get_item(1)?;
    Ok(Some((
        record.get_item(0)?.extract()?,
        Creator::Indexed {
            function: args.get_item(0)?.extract()?,
            args: args.get_item(1)?.extract()?,
        },
    )))
}

fn observed(
    step: &TransferStep,
    plan: &Bound<'_, PyAny>,
    ui: &Bound<'_, PyAny>,
    repairs: &Bound<'_, PyAny>,
    indexed: &Bound<'_, PyAny>,
) -> PyResult<Widget> {
    let row = &step.row;
    let p = &row.path;
    let Some((parent, creator)) = creator(ui, p)? else {
        return Ok(Widget::default());
    };
    let scripts = plan.getattr("scripts")?;
    let graph = ui.getattr("graph")?;
    let root = parent.split(['[', '.']).next().unwrap_or_default();
    let global = !root.is_empty() && plan.getattr("conflicts")?.contains(root)?;
    let get = |key: &str| graph.getattr(key)?.call_method1("get", (p,));
    let native = get("registered")?;
    let positioned = ui.getattr("factory_positions")?.contains(p)?;
    let private_image = positioned
        && matches!(creator, Creator::Indexed { .. })
        && scripts.getattr("private_images")?.contains(p)?;
    let payload = if matches!(creator, Creator::Loop { .. } | Creator::Layers { .. }) {
        scripts
            .getattr("loop_payloads")?
            .call_method1("get", (p,))?
            .extract::<Option<String>>()?
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let mut widget = Widget {
        parent,
        global,
        positioned,
        private_image,
        payload,
        creator: Some(creator),
        native: if native.is_none() {
            None
        } else {
            Some(native.get_item(0)?.extract()?)
        },
        sample: get("registered_samples")?
            .extract::<Option<usize>>()?
            .filter(|&n| n > 0),
        window: graph.getattr("registered_windows")?.contains(p)?,
        relative: get("relative_hosts")?.extract()?,
        variants: scripts
            .getattr("variant_panels")?
            .call_method1("get", (p,))?
            .extract()?,
        indexed_repair: indexed.call_method1("get", (p,))?.extract()?,
        repair: repairs.call_method1("get", (p,))?.extract()?,
        reset: ui.getattr("reset_labels")?.contains(p)?,
        ..Default::default()
    };
    if row.kind == "Dialog" {
        let slots = ui.getattr("widget_slots")?;
        for entry in ui
            .getattr("loop_children")?
            .call_method0("items")?
            .try_iter()?
        {
            let pair = entry?;
            let record = pair.get_item(1)?;
            if record.get_item(0)?.extract::<String>()? != *p {
                continue;
            }
            widget.layered |= record.get_item(3)?.hasattr("columns")?;
            let child = pair.get_item(0)?.extract::<String>()?;
            if !row.save()
                && slots.contains(&child)?
                && slots
                    .get_item(&child)?
                    .getattr("replay_parent")?
                    .extract::<String>()?
                    == *p
            {
                widget.borrowed.push((
                    child,
                    record.get_item(1)?.extract()?,
                    record.get_item(2)?.extract()?,
                ));
            }
        }
    }
    Ok(widget)
}

type Emission = (String, Lines, Lines, Lines, Lines);
#[pyfunction]
fn registered_widget(
    step: &TransferStep,
    plan: &Bound<'_, PyAny>,
    ui: &Bound<'_, PyAny>,
    key_line: &str,
    repairs: &Bound<'_, PyAny>,
    indexed: &Bound<'_, PyAny>,
) -> PyResult<Emission> {
    let path = &step.row.path;
    let has = |attr: &str| ui.getattr(attr)?.contains(path);
    let target = if has("unbound_cells")? {
        Target::Vacant(ui.getattr("unbound_cells")?.get_item(path)?.extract()?)
    } else if has("observed")? {
        Target::Observed(Box::new(observed(step, plan, ui, repairs, indexed)?))
    } else if has("isolated")? {
        Target::Isolated(ui.getattr("isolated")?.get_item(path)?.extract()?)
    } else if step.mode == "IndexGrid" {
        Target::IndexGrid
    } else if has("grids")? {
        let graph = ui.getattr("graph")?;
        Target::Grid {
            kind: graph
                .getattr("grid_kinds")?
                .call_method1("get", (path,))?
                .extract()?,
            history: graph.getattr("grid_history")?.contains(path)?,
        }
    } else {
        return Err(PyValueError::new_err(format!(
            "No registered widget binding for {path}"
        )));
    };
    let claim =
        if matches!(target, Target::Observed(_) | Target::Isolated(_)) && has("widget_slots")? {
            Some(slot(&ui.getattr("widget_slots")?.get_item(path)?)?)
        } else {
            None
        };
    let out = target
        .emit(&step.row, key_line, claim.as_ref())
        .map_err(PyValueError::new_err)?;
    Ok((out.code, out.checks, out.readback, out.links, out.report))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(registered_widget, module)?)?;
    module.add_function(wrap_pyfunction!(variant_guard, module)?)?;
    module.add_function(wrap_pyfunction!(borrowed_guard, module)?)?;
    module.add_function(wrap_pyfunction!(slot_guard, module)?)?;
    module.add_function(wrap_pyfunction!(slot_owns, module)?)?;
    Ok(())
}
