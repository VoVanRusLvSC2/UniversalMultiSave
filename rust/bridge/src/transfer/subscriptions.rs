//! Convert Recovery rows once per include, and preserve typed callback
//! proofs until the final position and trigger owner passes have run.
use super::live_owners::{names, triples};
use super::registry::WidgetRegistry;
use pyo3::{prelude::*, types::PyDict};
use std::collections::HashMap;
use ums_galaxy::transfer::{
    profiles,
    registry::{
        factories::Factories,
        subscriptions::{self, Binding, Events, Origin, Owners, Rows, Summary},
    },
    Names, Routes,
};

#[pyclass(frozen, module = "_ums_native")]
struct EventProof(Binding);
#[pymethods]
impl EventProof {
    #[getter]
    fn journaled(&self) -> bool {
        self.0.journaled()
    }
    #[pyo3(signature=(path,triggers,*,r#loop=false,control=""))]
    fn resolve(&self, path: &str, triggers: Routes, r#loop: bool, control: &str) -> Vec<String> {
        self.0
            .resolve(path, &Owners::from_triggers(&triggers), r#loop, control)
            .unwrap_or_default()
    }
}
pub(super) fn pairs(seq: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String)>> {
    seq.try_iter()?
        .map(|pair| {
            let pair = pair?;
            Ok((pair.get_item(0)?.extract()?, pair.get_item(1)?.extract()?))
        })
        .collect()
}
pub(super) fn rows<'py>(facts: &Bound<'py, PyAny>, key: &str) -> PyResult<Bound<'py, PyAny>> {
    facts.call_method1("get", (key, Vec::<String>::new()))
}
pub(super) fn counts(seq: &Bound<'_, PyAny>) -> PyResult<HashMap<String, usize>> {
    let mut result = HashMap::new();
    for item in seq.try_iter()? {
        *result.entry(item?.extract()?).or_default() += 1;
    }
    Ok(result)
}
#[pyfunction]
fn pointer_signature(events: Vec<String>) -> Option<String> {
    subscriptions::signature(&events)
}

#[pyfunction]
fn wildcard_subscriptions(facts: &Bound<'_, PyAny>) -> PyResult<Routes> {
    let totals = rows(facts, "subscriptionCounts")?
        .try_iter()?
        .map(|item| {
            let row = item?;
            Ok((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?))
        })
        .collect::<PyResult<_>>()?;
    Ok(subscriptions::wildcards(
        totals,
        pairs(&rows(facts, "pointerListeners")?)?,
    ))
}

pub(super) fn events(facts: &Bound<'_, PyAny>) -> PyResult<Events> {
    let clicks = rows(facts, "clicks")?;
    Ok(Events {
        pointers: wildcard_subscriptions(facts)?.into(),
        checks: counts(&rows(facts, "checkedListeners")?)?.into(),
        selections: counts(&rows(facts, "selectionChanged")?)?.into(),
        scalar: if clicks.len()? > 1 {
            triples(&clicks.get_item(1)?)?
        } else {
            vec![]
        },
        indexed: pairs(&rows(facts, "indexedClicks")?)?,
        reverse: pairs(&rows(facts, "reverseClicks")?)?,
    })
}

type Journal = (String, i32, usize, Option<String>, Option<String>);
type Accepted = (String, Origin, Option<EventProof>);

#[pyfunction(signature=(registry,facts,effects,lists,outside,occupied,worker=false))]
fn control_claims(
    registry: &WidgetRegistry,
    facts: &Bound<'_, PyAny>,
    effects: &Bound<'_, PyDict>,
    lists: HashMap<String, Journal>,
    outside: &str,
    occupied: Option<Names>,
    worker: bool,
) -> PyResult<Vec<Accepted>> {
    let events = events(facts)?;
    let lists = lists
        .into_iter()
        .map(|(key, (labels, selected, publication, layout, writers))| {
            (
                key,
                Rows {
                    labels,
                    selected,
                    publication,
                    layout,
                    writers,
                },
            )
        })
        .collect();
    let mut summaries = vec![];
    for (name, row) in effects.iter() {
        summaries.push(Summary {
            name: name.extract()?,
            makers: row.get_item(0)?.extract()?,
            writes: row.get_item(1)?.extract()?,
            callbacks: names(&row.get_item(2)?)?,
            escaped: row.get_item(3)?.is_truthy()?,
            baseline: row.get_item(4)?.extract()?,
        });
    }
    Ok(registry
        .0
        .claims(summaries, &events, &lists, outside, occupied.as_ref())
        .into_iter()
        .filter(|claim| !worker || claim.private_worker())
        .map(|c| (c.name, c.origin, c.binding.map(EventProof)))
        .collect())
}

#[pyfunction]
fn registered_operations(
    kind: &str,
    writes: &Bound<'_, PyAny>,
    baseline: &Bound<'_, PyAny>,
) -> PyResult<Names> {
    Ok(profiles::registered(
        kind,
        &names(writes)?,
        &names(baseline)?,
    ))
}

fn parents(table: &Bound<'_, PyDict>) -> PyResult<Routes> {
    table
        .iter()
        .map(|(k, v)| {
            Ok((
                k.extract()?,
                v.get_item(0)?
                    .extract::<Option<String>>()?
                    .unwrap_or_default(),
            ))
        })
        .collect()
}
type Profile = (String, (String, String, String), u32, Vec<String>);
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn registered_profiles(
    paths: Vec<String>,
    effects: HashMap<String, Origin>,
    bindings: &Bound<'_, PyDict>,
    scalar: &Bound<'_, PyDict>,
    rebuild: &Bound<'_, PyDict>,
    loops: &Bound<'_, PyDict>,
    triggers: Routes,
    emit: bool,
    sampling: bool,
) -> PyResult<Vec<Profile>> {
    let factories = Factories {
        scalar: parents(scalar)?,
        rebuild: parents(rebuild)?,
        loops: parents(loops)?,
        owners: Owners::from_triggers(&triggers),
        emit,
        sampling,
    };
    let proofs = bindings
        .iter()
        .map(|(key, row)| {
            Ok((
                key.extract()?,
                row.extract::<PyRef<'_, EventProof>>()?.0.clone(),
            ))
        })
        .collect::<PyResult<_>>()?;
    Ok(factories
        .resolve(paths, &effects, &proofs)
        .into_iter()
        .map(|p| (p.path, (p.native, p.parent, p.operations), p.mask, p.report))
        .collect())
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<EventProof>()?;
    module.add_function(wrap_pyfunction!(control_claims, module)?)?;
    module.add_function(wrap_pyfunction!(pointer_signature, module)?)?;
    module.add_function(wrap_pyfunction!(wildcard_subscriptions, module)?)?;
    module.add_function(wrap_pyfunction!(registered_operations, module)?)?;
    module.add_function(wrap_pyfunction!(registered_profiles, module)?)?;
    Ok(())
}
