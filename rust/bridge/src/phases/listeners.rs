//! Convert Recovery rows once per generation. Keep insertion order for
//! handler creation and the independently ordered registration statements.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::collections::{HashMap, HashSet};
use ums_galaxy::transfer::{
    dispatch::Table,
    listeners::{
        self, circles,
        ownership::Inventory,
        replay::{self, Batch},
        Callbacks, Entry, Local, Schedule, Union,
    },
};

fn ordered<'py, T: FromPyObject<'py>>(values: &Bound<'py, PyAny>) -> PyResult<Vec<(String, T)>> {
    values
        .downcast::<PyDict>()?
        .iter()
        .map(|(key, value)| Ok((key.extract()?, value.extract()?)))
        .collect()
}
fn batch(plan: &Bound<'_, PyAny>) -> PyResult<Batch> {
    Ok(Batch {
        guard: plan.get_item(0)?.extract()?,
        ops: plan.get_item(1)?.extract()?,
        handlers: ordered(&plan.get_item(2)?)?,
    })
}
fn batches(scripts: &Bound<'_, PyAny>) -> PyResult<Vec<Batch>> {
    scripts
        .getattr("region_batches")?
        .try_iter()?
        .map(|entry| batch(&entry?))
        .collect()
}

#[pyfunction]
fn local_listener(guard: &str, plan: Local) -> String {
    listeners::local(guard, &plan)
}
#[pyfunction]
fn union_listener(area: &str, plan: Union) -> String {
    listeners::union(area, &plan)
}
#[pyfunction]
fn union_record(area: &str, handler: &str) -> String {
    listeners::record(area, handler)
}
#[pyfunction]
fn region_bindings(ops: Vec<Vec<String>>) -> PyResult<Vec<Entry>> {
    replay::bindings(&ops).map_err(PyValueError::new_err)
}
#[pyfunction(signature=(number,entries,callbacks=None))]
fn region_journal(
    number: usize,
    entries: Vec<Entry>,
    callbacks: Option<&Bound<'_, PyAny>>,
) -> PyResult<(Vec<String>, String, String)> {
    let handlers: Callbacks = callbacks.map(ordered).transpose()?.unwrap_or_default();
    let data = listeners::journal(number, &entries, &handlers).map_err(PyValueError::new_err)?;
    Ok((data.records, data.verify, data.release))
}
#[pyfunction(signature=(idx,plan,keys,*,observed=false))]
fn region_replay(
    idx: usize,
    plan: &Bound<'_, PyAny>,
    keys: HashMap<String, i32>,
    observed: bool,
) -> PyResult<String> {
    batch(plan)?
        .render(idx, &keys, observed)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_region_listeners(
    py: Python<'_>,
    sources: Vec<String>,
    rows: Vec<String>,
) -> PyResult<usize> {
    py.allow_threads(move || listeners::single::verify(&sources, &rows))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_region_replay(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    packed: bool,
) -> PyResult<()> {
    py.allow_threads(move || {
        let text = words.iter().map(String::as_str).collect::<Vec<_>>();
        listeners::packed::verify(&text, &rows, packed)
    })
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_region_observers(
    py: Python<'_>,
    sources: Vec<String>,
    rows: Vec<String>,
) -> PyResult<usize> {
    py.allow_threads(move || listeners::packed::observers(&sources, &rows))
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn expand_region_claims(rows: Vec<String>, claims: Vec<String>) -> PyResult<Vec<String>> {
    listeners::packed::expand(&rows, &claims).map_err(PyValueError::new_err)
}

type Changes = (Vec<usize>, Vec<String>, Vec<(usize, String)>);
#[pyfunction]
fn observe_regions(
    texts: Vec<String>,
    scripts: &Bound<'_, PyAny>,
    analysis: &RecoveryAnalysis,
) -> PyResult<Changes> {
    let plans = batches(scripts)?;
    let candidates = ordered(&scripts.getattr("union_candidates")?)?;
    let circles = super::keys(&scripts.getattr("circle_events")?)?
        .into_iter()
        .collect();
    let changes = analysis.with(scripts.py(), move |reader| {
        reader.observe_regions(&texts, &plans, &candidates, &circles)
    })?;
    Ok((changes.batches, changes.unions, changes.text))
}

type Tables = Vec<(String, Vec<u32>, Vec<String>)>;
type Output = (Vec<String>, Vec<String>, Vec<String>);
#[pyfunction]
fn event_tables(
    rows: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
    tables: Tables,
    derived: &Bound<'_, PyAny>,
) -> PyResult<Output> {
    let mut schedule = Schedule {
        circles: ordered(&scripts.getattr("circle_events")?)?,
        local: scripts.getattr("local_events")?.extract()?,
        unions: scripts.getattr("union_events")?.extract()?,
        batches: batches(scripts)?,
        observed: scripts.getattr("observed_batches")?.extract()?,
        tables: tables
            .into_iter()
            .map(|(root, sizes, targets)| Table {
                root,
                sizes,
                targets,
            })
            .collect(),
        ..Schedule::default()
    };
    if !schedule.batches.is_empty() {
        let keys = crate::transfer::region_keys::keys(
            &scripts.getattr("region_ids")?,
            &scripts.getattr("startup_regions")?,
        )?;
        schedule.codes = keys
            .startup
            .into_iter()
            .map(|(name, _, code)| (name, code))
            .collect();
    }
    for row in rows.try_iter()? {
        let row = row?;
        let kind = row.get_item(1)?;
        if kind.eq("wave")? && derived.contains(row.get_item(0)?)? {
            schedule.waves = true;
        }
        if !schedule.circles.is_empty() && kind.eq("trigger")? && !row.get_item(2)?.is_truthy()? {
            schedule.triggers.insert(row.get_item(0)?.extract()?);
        }
    }
    let out = schedule.emit().map_err(PyValueError::new_err)?;
    Ok((out.lines, out.checks, out.report))
}

#[pyfunction]
fn circle_inputs(source: &str, runtime: &str) -> bool {
    circles::eligible(source, runtime)
}

#[pyfunction]
fn instrument_circles(
    runtime: &str,
    scripts: &Bound<'_, PyAny>,
    libraries: Vec<String>,
    plans: &Bound<'_, PyDict>,
    sites: &Bound<'_, PyAny>,
    owner: &Bound<'_, PyAny>,
) -> PyResult<Option<circles::Changes>> {
    let mut inputs = circles::Inputs {
        plans: Default::default(),
        calls: HashSet::new(),
        libraries,
        private: scripts.getattr("private_include_names")?.extract()?,
        included: scripts.getattr("include_names")?.extract()?,
        reserved: super::keys(&scripts.getattr("worker_triggers")?)?
            .into_iter()
            .collect(),
    };
    inputs
        .reserved
        .extend(super::keys(&scripts.getattr("static_refs")?)?);
    for (name, row) in plans.iter() {
        inputs.plans.insert(
            name.extract()?,
            (row.get_item(0)?.extract()?, row.get_item(1)?.extract()?),
        );
    }
    for site in sites.try_iter()? {
        if !inputs.calls.insert(site?.get_item(0)?.extract()?) {
            return Ok(None);
        }
    }
    inputs
        .instrument(runtime, |source, key, callback| {
            owner
                .call1((source, key, callback))
                .and_then(|v| v.is_truthy())
                .map_err(|e| e.to_string())
        })
        .map_err(PyValueError::new_err)
}

type Discovered<'py> = (String, Vec<Vec<String>>, Bound<'py, PyDict>);
type Discoveries<'py> = (
    Vec<Discovered<'py>>,
    Vec<(String, String)>,
    Vec<(usize, usize, String, String)>,
);

pub(super) fn inventory(state: &Bound<'_, PyAny>) -> PyResult<Inventory> {
    let fields = state
        .getattr("rows")?
        .try_iter()?
        .map(|row| crate::transfer::domains::field(&row?))
        .collect::<PyResult<_>>()?;
    let occupied = super::column(&state.getattr("startup_regions")?, 0)?
        .into_iter()
        .collect();
    let private = super::keys(&state.getattr("private_shapes")?)?
        .into_iter()
        .collect();
    Ok(Inventory::new(fields, private, occupied))
}

#[pyfunction]
fn discover_batches<'py>(
    state: &Bound<'py, PyAny>,
    sources: Vec<String>,
    candidates: std::collections::BTreeSet<usize>,
    analysis: &RecoveryAnalysis,
) -> PyResult<Discoveries<'py>> {
    let inv = inventory(state)?;
    let tables = analysis.with(state.py(), move |reader| {
        reader.region_batches(inv, &sources, candidates)
    })?;
    let mut result = vec![];
    for batch in tables.batches {
        let callbacks = PyDict::new(state.py());
        for (key, value) in batch.handlers {
            callbacks.set_item(key, value)?
        }
        result.push((batch.guard, batch.ops, callbacks));
    }
    Ok((result, tables.regions, tables.records))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(discover_batches, module)?)?;
    module.add_function(wrap_pyfunction!(instrument_circles, module)?)?;
    module.add_function(wrap_pyfunction!(circle_inputs, module)?)?;
    module.add_function(wrap_pyfunction!(event_tables, module)?)?;
    module.add_function(wrap_pyfunction!(local_listener, module)?)?;
    module.add_function(wrap_pyfunction!(union_listener, module)?)?;
    module.add_function(wrap_pyfunction!(union_record, module)?)?;
    module.add_function(wrap_pyfunction!(region_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(region_journal, module)?)?;
    module.add_function(wrap_pyfunction!(region_replay, module)?)?;
    module.add_function(wrap_pyfunction!(verify_region_replay, module)?)?;
    module.add_function(wrap_pyfunction!(verify_region_listeners, module)?)?;
    module.add_function(wrap_pyfunction!(verify_region_observers, module)?)?;
    module.add_function(wrap_pyfunction!(expand_region_claims, module)?)?;
    module.add_function(wrap_pyfunction!(observe_regions, module)?)?;
    Ok(())
}
