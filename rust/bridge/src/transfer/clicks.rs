//! Borrow frozen tokens from the caller instead of copying the packed
//! script or trusting delimiter offsets computed for another map.
use super::{
    live_owners::triples,
    subscriptions::{counts, events, pairs, rows},
};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::{
    clicks::{self, Evidence},
    transfer::{Names, Routes},
};

#[pyfunction]
fn indexed_path(target: &str) -> String {
    clicks::indexed_path(target)
}

#[pyfunction]
fn click_report(
    facts: &Bound<'_, PyAny>,
    triggers: Routes,
    controls: Names,
    projected: Names,
    children: bool,
) -> PyResult<Vec<String>> {
    let clicks = rows(facts, "clicks")?;
    let mut proof = Evidence {
        events: events(facts)?,
        local: triples(&rows(facts, "localClicks")?)?,
        ..Evidence::default()
    };
    if !clicks.is_empty()? {
        proof.listeners = counts(&clicks.get_item(0)?)?;
    }
    if !children {
        proof.excluded = pairs(&rows(facts, "excludedClicks")?)?;
        for entry in rows(facts, "clickPredicates")?.try_iter()? {
            let r = entry?;
            proof.predicates.push((
                r.get_item(0)?.extract()?,
                r.get_item(1)?.extract()?,
                r.get_item(2)?.extract()?,
                r.get_item(3)?.extract()?,
            ));
        }
        for entry in rows(facts, "clickSelections")?.try_iter()? {
            let r = entry?;
            proof.selections.push((
                r.get_item(0)?.extract()?,
                r.get_item(1)?.extract()?,
                r.get_item(2)?.extract()?,
                r.get_item(3)?.extract()?,
                r.get_item(4)?.extract()?,
                r.get_item(5)?.extract()?,
                r.get_item(6)?.extract()?,
                r.get_item(7)?.extract()?,
            ));
        }
    }
    Ok(proof.describe(&triggers, &controls, &projected, children))
}

#[pyfunction]
fn verify_click_routes(
    py: Python<'_>,
    stream: &Bound<'_, PyAny>,
    rows: Vec<String>,
) -> PyResult<usize> {
    if !clicks::packed::relevant(&rows) {
        return Ok(0);
    }
    let tokens: Vec<Py<crate::Token>> = stream.extract()?;
    py.allow_threads(|| {
        let words: Vec<_> = tokens.iter().map(|t| t.get().text.as_str()).collect();
        clicks::packed::verify(&words, &rows)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn resumed_local_hits(words: Vec<String>, owner: &str, alias: &str, target: &str) -> usize {
    let items: Vec<_> = words.iter().map(String::as_str).collect();
    clicks::dispatch::resumed_local_hits(&items, owner, alias, target)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(indexed_path, module)?)?;
    module.add_function(wrap_pyfunction!(click_report, module)?)?;
    module.add_function(wrap_pyfunction!(verify_click_routes, module)?)?;
    module.add_function(wrap_pyfunction!(resumed_local_hits, module)?)?;
    Ok(())
}
