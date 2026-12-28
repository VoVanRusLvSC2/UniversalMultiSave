//! Keep authored subscription order in analysis. Emission only needs the
//! callback, subscription count and the slot chosen by the input observer.
use super::{names, Lines, TransferRow};
use pyo3::prelude::*;
use std::collections::HashMap;
use ums_galaxy::transfer::events::Events;

fn project<T>(
    src: &Bound<'_, PyAny>,
    key: &str,
    f: impl Fn(Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<HashMap<String, T>> {
    let dict = src.getattr(key)?;
    dict.try_iter()?
        .map(|k| {
            let k = k?;
            Ok((k.extract::<String>()?, f(dict.get_item(k)?)?))
        })
        .collect()
}

#[pyclass(frozen, module = "_ums_native")]
pub(super) struct TriggerTransfer(Events);

#[pymethods]
impl TriggerTransfer {
    #[new]
    fn new(events: &Bound<'_, PyAny>, scripts: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(Events {
            fixed: events.getattr("fixed_triggers")?.extract()?,
            managed: events.getattr("managed_triggers")?.extract()?,
            immediate: events.getattr("immediate")?.extract()?,
            reconnect: events.getattr("reconnect")?.extract()?,
            ticks: names(events, "tick_triggers")?,
            modes: scripts.getattr("session_modes")?.extract()?,
            named: project(scripts, "named_inputs", |v| {
                Ok((v.get_item(0)?.extract()?, v.get_item(2)?.extract()?))
            })?,
            units: project(scripts, "unit_inputs", |v| v.get_item(0)?.extract())?,
            keys: project(scripts, "key_inputs", |v| v.get_item(0)?.extract())?,
            ranges: project(events, "range_points", |v| v.len())?,
            areas: project(events, "region_events", |v| v.len())?,
            players: project(events, "player_events", |v| v.len())?,
        }))
    }
    fn emit(&self, row: &TransferRow) -> (String, Lines) {
        let s = self.0.emit(&row.0);
        (s.code, s.checks)
    }
}
