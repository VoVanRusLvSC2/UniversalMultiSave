//! Adapt Recovery queries to one ownership proof for local and union events.
//! Query readers lazily: resolving every helper is expensive on large maps.
use super::listeners::{inventory, proven};
use pyo3::{prelude::*, types::PyDict};
use ums_galaxy::{
    inventory::readers::Shape,
    source::{self, View},
    transfer::listeners::discovery::{Kind, RegistrationSource, EVENT},
};

type Site = (String, String, String, String, usize, usize);

#[pyfunction]
fn discover_listeners(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    shapes: &Bound<'_, PyAny>,
    readers: &Bound<'_, PyAny>,
    query: &Bound<'_, PyAny>,
    owners: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let inv = inventory(state)?;
    let startup = PyDict::new(state.py());
    for row in state.getattr("startup_regions")?.try_iter()? {
        let row = row?;
        startup.set_item(row.get_item(0)?, row.get_item(1)?)?;
    }
    let locals = state.getattr("local_events")?;
    let unions = state.getattr("union_candidates")?;
    for (i, src) in sources.iter().enumerate() {
        if !src.contains(EVENT) {
            continue;
        }
        let local = src.contains("RegionRect") && !src.contains("DataTableClear");
        let mut candidates = vec![];
        if !startup.is_empty() && src.contains("RegionAddRegion") {
            for shape in shapes.call1((src,))?.extract::<Vec<Shape>>()? {
                if let Some(needs) = inv.union_reads(&shape) {
                    if needs.is_empty() || readers.call1((needs,))?.is_truthy()? {
                        candidates.push(shape.0);
                    }
                }
            }
        }
        if !local && candidates.is_empty() {
            continue;
        }
        let other: Vec<_> = sources
            .iter()
            .enumerate()
            .filter_map(|(j, s)| (i != j).then_some(s.as_str()))
            .collect();
        let text = source::mask(src, View::Recovery);
        let mut view = None;
        for kind in [Kind::Local, Kind::Union] {
            let raw = match kind {
                Kind::Local if local => query.call1(("umsLocalListeners", &text))?,
                Kind::Union if !candidates.is_empty() => {
                    query.call1(("umsUnionListeners", &text, &candidates))?
                }
                _ => continue,
            };
            for (key, second, third, direction, start, end) in raw.extract::<Vec<Site>>()? {
                let (handler, part) = match kind {
                    Kind::Local => (second, third),
                    Kind::Union => (third, second),
                };
                if !inv.isolated(kind, &key, &handler, &other) {
                    continue;
                }
                let Some(rest) = view
                    .get_or_insert_with(|| RegistrationSource::new(&text))
                    .without(start, end, &other)
                else {
                    continue;
                };
                let Some((_, callback)) = proven(owners, &rest)?
                    .into_iter()
                    .find(|(name, callback)| name == &handler && !callback.is_empty())
                else {
                    continue;
                };
                match kind {
                    Kind::Local => locals.set_item(key, (handler, callback, part, direction))?,
                    Kind::Union if candidates.contains(&key) => {
                        if let Some(recipe) = startup.get_item(&key)? {
                            unions.set_item(key, (handler, callback, direction, recipe, part))?;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(discover_listeners, module)?)?;
    Ok(())
}
