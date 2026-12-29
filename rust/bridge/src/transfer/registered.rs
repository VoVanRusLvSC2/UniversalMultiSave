//! Translate resolved UI plans, never raw Galaxy source. Factory analysis is
//! complete before any of the save, preflight or repair passes are emitted.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::registered::{self, Creator, Slot, Target, Widget};
use ums_galaxy::transfer::{pipeline::Site, router::Route, Output};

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

type SlotInfo = (
    String,
    String,
    usize,
    bool,
    String,
    Option<(String, String, String)>,
    Option<usize>,
    String,
);
type Lines = Vec<String>;
type Stamps = std::collections::BTreeMap<String, (String, Option<(String, String)>)>;
type PlanResult = (
    Vec<(String, SlotInfo)>,
    Lines,
    Lines,
    Lines,
    Lines,
    Lines,
    Stamps,
);

use registered::panels::hosts::{Inventory, Layer, Shell};
fn decorations(values: &Bound<'_, PyAny>) -> PyResult<Vec<Layer>> {
    values
        .try_iter()?
        .map(|entry| {
            let v = entry?;
            Ok((v.get_item(0)?.extract()?, v.get_item(1)?.extract()?))
        })
        .collect()
}
fn inventory(scripts: &Bound<'_, PyAny>) -> PyResult<Inventory> {
    let mut data = Inventory::default();
    let shells = scripts.getattr("panel_shells")?;
    let rows = scripts.getattr("panel_rows")?;
    for name in shells.try_iter()? {
        let key = name?;
        let item = shells.get_item(&key)?;
        data.shells.insert(
            key.extract()?,
            Shell {
                panel: item.get_item(0)?.extract()?,
                cell: item.get_item(1)?.extract()?,
                modal: item.get_item(2)?.extract()?,
                before: decorations(&item.get_item(3)?)?,
                after: decorations(&item.get_item(4)?)?,
            },
        );
        if rows.contains(&key)? {
            let grid = rows.get_item(&key)?;
            let mut facts = vec![];
            for item in grid.get_item(0)?.try_iter()? {
                let v = item?;
                facts.push((
                    v.get_item(0)?.extract()?,
                    v.get_item(1)?.extract()?,
                    v.get_item(2)?.extract()?,
                    v.get_item(3)?.extract()?,
                    v.get_item(4)?.extract()?,
                ));
            }
            data.grids
                .insert(key.extract()?, (facts, grid.get_item(1)?.extract()?));
        }
    }
    Ok(data)
}
fn names(seq: &Bound<'_, PyAny>) -> PyResult<ums_galaxy::transfer::Names> {
    seq.try_iter()?
        .map(|entry| entry?.extract::<String>())
        .collect()
}

#[pyfunction]
fn widget_fades(
    rows: &Bound<'_, PyAny>,
    ui: &Bound<'_, PyAny>,
    external: &Bound<'_, PyAny>,
) -> PyResult<Option<(String, Vec<String>)>> {
    let source = ui.getattr("widget_slots")?;
    let mut slots = std::collections::HashMap::new();
    for key in source.try_iter()? {
        let key = key?;
        slots.insert(key.extract()?, slot(&source.get_item(&key)?)?);
    }
    let mut factories = names(&ui.getattr("scalar")?)?;
    factories.extend(names(&ui.getattr("rebuild")?)?);
    let plan = registered::fades::Fades {
        slots,
        factories,
        observed: names(&ui.getattr("observed")?)?,
        isolated: ui.getattr("isolated")?.extract()?,
        external: external.extract()?,
        gaps: names(&ui.getattr("unbound_cells")?)?,
        grids: names(&ui.getattr("grids")?)?,
    };
    plan.emit(&super::fields(rows)?)
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_panel_repairs(words: Vec<String>, rows: Vec<String>) -> PyResult<usize> {
    let words = words.iter().map(String::as_str).collect::<Vec<_>>();
    ums_galaxy::transfer::registry::packed::panels::verify(&words, &rows)
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn widget_plan(
    rows: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
    observed: &Bound<'_, PyAny>,
    isolated: &Bound<'_, PyAny>,
    gaps: &Bound<'_, PyAny>,
    scalar: &Bound<'_, PyAny>,
    conflicts: &Bound<'_, PyAny>,
) -> PyResult<PlanResult> {
    use ums_galaxy::transfer::registered::panels::Evidence;

    let fields = super::fields(rows)?;
    let mut input = Evidence::default();
    for owner in scalar.try_iter()? {
        let owner = owner?;
        let recipes = scripts.getattr("scalar_widgets")?;
        if recipes.contains(&owner)? {
            input.scalar.push((
                owner.extract()?,
                recipes.get_item(&owner)?.get_item(2)?.extract()?,
            ));
        }
    }
    if !scripts.is_none() {
        input.direct = names(&scripts.getattr("direct_claims")?)?;
        input.borrowed = names(&scripts.getattr("borrowed_controls")?)?;
        input.cells = names(&scripts.getattr("observed_cells")?)?;
        input.branches = scripts.getattr("branch_claims")?.extract()?;
        if scripts.hasattr("panel_templates")? {
            input.templates = scripts.getattr("panel_templates")?.extract()?;
        }
        if scripts.hasattr("panel_roots")? {
            input.roots = scripts.getattr("panel_roots")?.extract()?;
        }
    }
    let isolated = isolated.extract()?;
    let conflicts = names(conflicts)?;
    let mut plan = input
        .plan(
            &fields,
            &names(observed)?,
            &isolated,
            &names(gaps)?,
            &conflicts,
        )
        .map_err(PyValueError::new_err)?;
    let surfaces = if plan.links.is_empty() {
        Default::default()
    } else {
        inventory(scripts)?
            .emit(&mut plan, &fields, &isolated, &conflicts)
            .map_err(PyValueError::new_err)?
    };
    let mut slots = vec![];
    for (path, _, _) in fields {
        if let Some(s) = plan.slots.remove(&path) {
            let rank = plan.order.remove(&path);
            slots.push((
                path,
                (
                    s.kind,
                    s.parent,
                    s.branches,
                    s.borrowed,
                    s.replay_parent,
                    s.panel,
                    rank,
                    s.root_dialog,
                ),
            ));
        }
    }
    Ok((
        slots,
        plan.notes,
        plan.preflight,
        plan.verify,
        plan.links,
        surfaces.code,
        surfaces.signatures,
    ))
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

fn observed(site: &Site, plan: &Bound<'_, PyAny>, ui: &Bound<'_, PyAny>) -> PyResult<Widget> {
    let row = site.row;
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
        indexed_repair: site.bounds.get(p).copied(),
        repair: site.repairs.get(p).cloned(),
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

pub(super) fn registered_widget(
    site: &Site,
    plan: &Bound<'_, PyAny>,
    ui: &Bound<'_, PyAny>,
) -> PyResult<Output> {
    let path = &site.row.path;
    let has = |attr: &str| ui.getattr(attr)?.contains(path);
    let target = if has("unbound_cells")? {
        Target::Vacant(ui.getattr("unbound_cells")?.get_item(path)?.extract()?)
    } else if has("observed")? {
        Target::Observed(Box::new(observed(site, plan, ui)?))
    } else if has("isolated")? {
        Target::Isolated(ui.getattr("isolated")?.get_item(path)?.extract()?)
    } else if site.route == Route::IndexGrid {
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
        .emit(site.row, site.key, claim.as_ref())
        .map_err(PyValueError::new_err)?;
    Ok(out)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(variant_guard, module)?)?;
    module.add_function(wrap_pyfunction!(borrowed_guard, module)?)?;
    module.add_function(wrap_pyfunction!(verify_panel_repairs, module)?)?;
    module.add_function(wrap_pyfunction!(widget_plan, module)?)?;
    module.add_function(wrap_pyfunction!(widget_fades, module)?)?;
    module.add_function(wrap_pyfunction!(slot_guard, module)?)?;
    module.add_function(wrap_pyfunction!(slot_owns, module)?)?;
    Ok(())
}
