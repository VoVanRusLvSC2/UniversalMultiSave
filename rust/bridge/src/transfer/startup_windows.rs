//! Adapt one snapshot of Recovery's widget evidence to the native startup
//! planner. No map-specific conventions are interpreted by this bridge.
use super::{
    live_owners::{names, triples},
    registry::WidgetRegistry,
};
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{prelude::*, types::PyDict};
use ums_galaxy::transfer::{
    startup::{self, Effects, Evidence, Family, Graph, Pending},
    Names, Routes,
};
use ums_recovery::Failure;

fn evidence(facts: &Bound<'_, PyAny>, retained: Names) -> PyResult<Option<Evidence>> {
    let get = |key: &str| facts.call_method1("get", (key, Vec::<String>::new()));
    for key in ["all", "unknownRetirement", "opaqueRetirement"] {
        if get(key)?.is_truthy()? {
            return Ok(None);
        }
    }
    for row in get("widgetRetirements")?.try_iter()? {
        let r = row?;
        if r.get_item(0)?.eq("?")? && r.get_item(1)?.eq("DialogDestroy")? {
            return Ok(None);
        }
    }
    let mut ev = Evidence {
        owners: triples(&get("widgetOwners")?)?,
        unknown: names(&get("invalidWrites")?)?,
        closed: names(&get("closedNamed")?)?,
        retained,
        ..Default::default()
    };
    ev.unknown.extend(names(&get("destroyed")?)?);
    for row in get("fixedWindows")?.try_iter()? {
        let r = row?;
        ev.sources.push((
            r.get_item(0)?.extract()?,
            r.get_item(1)?.extract()?,
            r.get_item(2)?.extract()?,
        ));
    }
    for row in get("windowEffects")?.try_iter()? {
        let r = row?;
        let key = r.get_item(0)?.extract::<String>()?;
        let effect = Effects {
            count: r.get_item(1)?.extract()?,
            writes: r.get_item(2)?.extract()?,
            children: r.get_item(3)?.is_truthy()?,
            escapes: r.get_item(4)?.extract()?,
        };
        if ev.effects.insert(key.clone(), effect).is_some() {
            ev.effects.insert(key, Effects::default());
        }
    }
    for row in get("fixedBorrows")?.try_iter()? {
        let r = row?;
        ev.borrowed
            .entry(r.get_item(0)?.extract()?)
            .or_default()
            .extend(names(&r.get_item(2)?)?);
    }
    for row in get("unboundChildren")?.try_iter()? {
        ev.unbound.insert(row?.get_item(0)?.extract()?);
    }
    for row in get("eagerChildren")?.try_iter()? {
        let r = row?;
        ev.eager
            .push((r.get_item(0)?.extract()?, r.get_item(1)?.extract()?));
    }
    for row in get("projectedRosters")?.try_iter()? {
        let r = row?;
        ev.projected.push((
            r.get_item(0)?.extract()?,
            triples(&r.get_item(1)?)?,
            r.get_item(2)?.extract()?,
        ));
    }
    for row in get("boundedRosters")?.try_iter()? {
        let r = row?;
        let mut slots = vec![];
        for slot in r.get_item(1)?.try_iter()? {
            let s = slot?;
            slots.push((
                s.get_item(0)?.extract()?,
                s.get_item(1)?.extract()?,
                s.get_item(2)?.extract()?,
                s.get_item(3)?.extract()?,
            ));
        }
        ev.bounded
            .push((r.get_item(0)?.extract()?, slots, r.get_item(2)?.extract()?));
    }
    for row in get("atomicWindows")?.try_iter()? {
        let r = row?;
        ev.families.push(Family {
            parent: r.get_item(0)?.extract()?,
            route: r.get_item(1)?.extract()?,
            members: r.get_item(2)?.extract()?,
            sites: if r.len()? > 3 {
                r.get_item(3)?
                    .extract::<Vec<usize>>()?
                    .into_iter()
                    .collect()
            } else {
                Default::default()
            },
            elapsed: r.len()? == 5 && r.get_item(4)?.eq("elapsed")?,
        });
    }
    Ok(Some(ev))
}

type ResultRows = (
    Vec<startup::Fixed>,
    Vec<startup::Cell>,
    Vec<startup::Group>,
    Vec<String>,
    Vec<String>,
    Vec<(usize, String)>,
);
type Inputs = (Routes, Names, Routes, Pending, Pending, bool, Names);
#[pyfunction]
fn startup_windows(
    ast: &RecoveryAnalysis,
    facts: &Bound<'_, PyAny>,
    graph: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    report: Vec<String>,
    builders: &Bound<'_, PyDict>,
    inputs: Inputs,
) -> PyResult<ResultRows> {
    let (triggers, includes, clocks, candidate, isolated, atomic, retained) = inputs;
    let Some(ev) = evidence(facts, retained)? else {
        return Ok(Default::default());
    };
    if ev.sources.is_empty() && ev.families.is_empty() {
        return Ok(Default::default());
    }
    let registry = if atomic && !ev.families.is_empty() {
        let extras = PyDict::new(facts.py());
        Some(WidgetRegistry::new(facts, extras.as_any())?.0)
    } else {
        None
    };
    let mut data = Graph {
        private: names(&graph.getattr("private_windows")?)?,
        built: graph.getattr("built")?.extract()?,
        triggers,
        includes,
        clocks,
        candidate,
        isolated,
        clock_installed: graph.getattr("once_windows")?.is_truthy()?,
        ..Default::default()
    };
    for (path, children) in graph.getattr("windows")?.downcast::<PyDict>()?.iter() {
        data.windows.push((path.extract()?, children.extract()?));
    }
    for (path, edge) in graph.getattr("edges")?.downcast::<PyDict>()?.iter() {
        data.edges
            .insert(path.extract()?, edge.getattr("expression")?.extract()?);
    }
    for (path, body) in builders.iter() {
        data.builders.push((path.extract()?, body.extract()?));
    }
    let fields = super::fields(rows)?;
    let out = ast.with(facts.py(), move |a| {
        let mut failure = None;
        let result = startup::bind(
            &ev,
            &data,
            &fields,
            &report,
            registry.as_ref(),
            |body, key| {
                a.guarded_dialog(body.to_owned(), key, false).map_err(|e| {
                    failure = Some(e);
                    format!("Rejected window constructor {key}")
                })
            },
        );
        result.map_err(|message| failure.unwrap_or(Failure::Query(message)))
    })?;
    Ok((
        out.fixed, out.cells, out.groups, out.code, out.notes, out.edits,
    ))
}

#[pyfunction]
fn guarded_dialog(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    body: String,
    identity: String,
    release_pair: bool,
) -> PyResult<String> {
    ast.with(py, move |a| a.guarded_dialog(body, &identity, release_pair))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(startup_windows, module)?)?;
    module.add_function(wrap_pyfunction!(guarded_dialog, module)?)?;
    Ok(())
}
