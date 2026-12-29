//! Project the Recovery subscription tables without converting executable
//! references to text. Original placed listener operands stay on the host.
use super::names;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::inventory::subscriptions::{Input, Observed, Placed, Startup, Subscriptions};

fn text(value: &Bound<'_, PyAny>) -> PyResult<String> {
    value.str()?.extract()
}
fn column(row: &Bound<'_, PyAny>, index: usize) -> PyResult<String> {
    text(&row.get_item(index)?)
}

pub(super) fn project(
    plan: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
) -> PyResult<Subscriptions> {
    let mut result = Subscriptions {
        factories: plan.getattr("factories")?.extract()?,
        clocks: plan.getattr("clock_keys")?.extract()?,
        ranges: plan.getattr("range_points")?.extract()?,
        filters: plan.getattr("timer_filters")?.extract()?,
        players: plan.getattr("player_events")?.extract()?,
        shared: names(plan, "batch_handlers")?,
        circles: names(scripts, "circle_events")?,
        modes: scripts.getattr("session_modes")?.extract()?,
        destroyed: names(plan, "destroyed")?,
        region_ids: scripts
            .getattr("region_ids")?
            .try_iter()?
            .map(|entry| text(&entry?))
            .collect::<PyResult<_>>()?,
        ..Default::default()
    };
    let regions = plan.getattr("region_events")?;
    for key in regions.try_iter()? {
        let key = key?;
        let row = regions.get_item(&key)?;
        result
            .regions
            .insert(key.extract()?, (column(&row, 0)?, column(&row, 1)?));
    }
    let workers = scripts.getattr("worker_triggers")?;
    for key in workers.try_iter()? {
        let key = key?;
        let tuple = workers.get_item(&key)?;
        let worker = tuple.get_item(1)?;
        let owner = if worker.is_none() {
            None
        } else {
            Some(text(&worker)?)
        };
        result
            .workers
            .insert(key.extract()?, (tuple.get_item(0)?.extract()?, owner));
    }
    let registrations = plan.getattr("persistent")?;
    for key in registrations.try_iter()? {
        let key = key?;
        let row = registrations.get_item(&key)?;
        let mut start = Startup {
            callback: row.get_item(0)?.extract()?,
            events: row.get_item(1)?.extract()?,
            ..Default::default()
        };
        match row.len()? {
            2 => {}
            3 => {
                start.units = row.get_item(2)?.extract()?;
                if start.units.is_empty() {
                    return Err(PyValueError::new_err(format!(
                        "Missing variable unit targets for {key}"
                    )));
                }
            }
            4 => {
                for slot in row.get_item(3)?.try_iter()? {
                    let slot = slot?;
                    if slot.len()? != 5 {
                        return Err(PyValueError::new_err(format!(
                            "Invalid placed listener for {key}"
                        )));
                    }
                    start.placed.push(Placed {
                        event: column(&slot, 0)?,
                        target: column(&slot, 1)?,
                        id: column(&slot, 2)?,
                        center: slot.get_item(4)?.is_truthy()?,
                    });
                }
            }
            _ => {
                return Err(PyValueError::new_err(format!(
                    "Invalid trigger registration for {key}"
                )))
            }
        }
        result.persistent.insert(key.extract()?, start);
    }
    let loops = scripts.getattr("library_loops")?;
    for key in loops.try_iter()? {
        let key = key?;
        let owner = loops.get_item(&key)?.getattr("owner")?;
        if owner.is_truthy()? {
            result.loops.insert(key.extract()?, text(&owner)?);
        }
    }
    let waits = scripts.getattr("library_waits")?;
    for key in waits.try_iter()? {
        let key = key?;
        let site = waits.get_item(&key)?;
        if site.is_truthy()? {
            result.waits.insert(key.extract()?, text(&site)?);
        }
    }
    for source in ["named_inputs", "unit_inputs", "key_inputs"] {
        let observed = scripts.getattr(source)?;
        for key in observed.try_iter()? {
            let key = key?;
            let row = observed.get_item(&key)?;
            let operand = match source {
                "named_inputs" => Input::Named {
                    size: column(&row, 2)?,
                    digest: column(&row, 3)?,
                },
                "unit_inputs" => Input::Unit(column(&row, 2)?),
                _ => Input::Key(column(&row, 2)?),
            };
            result
                .observed
                .entry(key.extract()?)
                .or_default()
                .push(Observed {
                    operand,
                    number: column(&row, 0)?,
                    owner: row.get_item(1)?.extract()?,
                })
        }
    }
    Ok(result)
}
