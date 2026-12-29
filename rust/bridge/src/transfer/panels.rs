//! Boundary for typed startup positions and private dialog allocations.
use super::{
    live_owners::{names, starts},
    subscriptions::rows,
};
use pyo3::{prelude::*, types::PyDict};
use ums_galaxy::transfer::{
    panels::{Hooks, Position, Private, Windows},
    Names, Routes,
};

type Updates = Vec<(usize, String)>;
type Plans = Vec<(String, String, bool)>;
#[pyfunction]
fn private_panels(
    facts: &Bound<'_, PyAny>,
    owners: Routes,
    known: Names,
    eligible: Names,
    occupied: Names,
    external: Names,
    report: Vec<String>,
) -> PyResult<(Plans, Updates, Vec<String>)> {
    let mut offsets = starts(facts)?;
    for item in rows(facts, "linkedOrigins")?.try_iter()? {
        let r = item?;
        let i = r.get_item(0)?.extract::<usize>()?;
        let field = facts
            .get_item("widgetOwners")?
            .get_item(i)?
            .get_item(0)?
            .extract()?;
        offsets
            .entry(field)
            .or_default()
            .push(r.get_item(1)?.extract()?);
    }
    let mut windows = vec![];
    for item in rows(facts, "startupWindows")?.try_iter()? {
        let r = item?;
        windows.push(Private {
            owner: r.get_item("owner")?.extract()?,
            helper: r.get_item("helper")?.extract()?,
            chain: r.get_item("chain")?.extract()?,
            recipe: r.get_item("recipe")?.extract()?,
            image: r.get_item("image")?.extract()?,
            origins: r.get_item("origins")?.extract()?,
        });
    }
    let out = Windows {
        owners,
        known,
        eligible,
        occupied,
        external,
        offsets,
    }
    .bind(windows, &report);
    Ok((out.windows, out.updates, out.notes))
}

type HookPlans = Vec<(String, String, bool, bool)>;
#[pyfunction]
fn startup_geometry(
    facts: &Bound<'_, PyAny>,
    routes: &Bound<'_, PyDict>,
    triggers: Routes,
    excluded: &Bound<'_, PyAny>,
    moved: Names,
    report: Vec<String>,
) -> PyResult<(Names, HookPlans, Updates, Vec<String>)> {
    let mut hooks = Hooks {
        positions: vec![],
        bindings: Default::default(),
        triggers,
        excluded: names(excluded)?,
    };
    for row in rows(facts, "startupPositions")?.try_iter()? {
        let r = row?;
        let field = r.get_item(0)?.extract::<String>()?;
        if let Some(seq) = routes.get_item(&field)?.filter(|s| s.len().ok() == Some(1)) {
            let first = seq.get_item(0)?;
            if first.len()? == 3 && first.get_item(0)?.len()? == 0 {
                hooks.bindings.insert(
                    field.clone(),
                    (first.get_item(1)?.extract()?, first.get_item(2)?.extract()?),
                );
            }
        }
        hooks.positions.push(Position {
            field,
            path: r.get_item(1)?.extract()?,
            writes: r.get_item(2)?.extract()?,
            callback: r.get_item(3)?.extract()?,
            trigger: r.get_item(4)?.extract()?,
            sized: r.get_item(5)?.extract()?,
        });
    }
    let out = hooks.geometry(&moved, &report);
    Ok((hooks.stationary(), out.hooks, out.updates, out.notes))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(private_panels, module)?)?;
    module.add_function(wrap_pyfunction!(startup_geometry, module)?)?;
    Ok(())
}
