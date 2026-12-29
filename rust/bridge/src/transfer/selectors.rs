//! Only typed report edits cross the bridge. Python retains references to
//! its mutable UI graph until the entire family has been proven.
use super::{graph_controls::read_effects, subscriptions::rows as items};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::transfer::{
    dialogs,
    registry::packed,
    selectors::{self, windows},
    staged, Axes, Names, Routes,
};

type Owners = (Routes, Routes, Vec<staged::Edge>);
type Fields = Vec<(String, Axes)>;

pub(super) fn stages(
    facts: &Bound<'_, PyAny>,
) -> PyResult<Vec<ums_galaxy::transfer::builder::bind::Stage>> {
    let mut builders = Vec::new();
    for row in items(facts, "stagedControls")?.try_iter()? {
        let row = row?;
        let effect = row.get_item(2)?;
        builders.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            effect.get_item(0)?.extract()?,
            read_effects(&effect, 1)?,
        ));
    }
    Ok(builders)
}

#[pyfunction]
fn selector_plans(
    facts: &Bound<'_, PyAny>,
    rows: Vec<String>,
    fields: Fields,
    owners: Owners,
    reconstructed: Names,
    includes: Names,
) -> PyResult<selectors::Changes> {
    let mut arrays = Vec::new();
    for row in items(facts, "selectorArrays")?.try_iter()? {
        let row = row?;
        let mut tests = Vec::new();
        for test in row.get_item(2)?.try_iter()? {
            let test = test?;
            tests.push((test.get_item(0)?.extract()?, test.get_item(1)?.extract()?));
        }
        arrays.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            tests,
        ));
    }
    let builders = stages(facts)?;
    let (parents, triggers, edges) = owners;
    let controls = fields
        .into_iter()
        .map(|(p, d)| (selectors::shape(&p), (p, d)))
        .collect();
    let input = selectors::Inputs {
        controls,
        parents,
        triggers,
        edges,
        reconstructed,
        includes,
        builders,
    };
    Ok(input.bind(&rows, arrays))
}

type Graph = (
    HashMap<String, selectors::Builder>,
    HashMap<String, selectors::Plan>,
);
type Scope = (Names, Names, Names, Names);
#[pyfunction]
fn selector_windows(
    rows: Vec<String>,
    pending: HashMap<String, usize>,
    order: Vec<String>,
    graph: Graph,
    scope: Scope,
    candidates: Vec<windows::Family>,
    closed: dialogs::Families,
) -> windows::Updates {
    let (built, selectors) = graph;
    let (available, private, children, includes) = scope;
    windows::Inputs {
        pending,
        available,
        private,
        children,
        includes,
        order,
        built,
        selectors,
    }
    .bind(&rows, candidates, closed)
}
#[pyfunction]
fn selector_recipe(path: &str, dims: Axes, targets: Vec<String>) -> PyResult<String> {
    selectors::recipe(path, &dims, &targets).map_err(PyValueError::new_err)
}
#[pyfunction]
fn emit_selectors(plans: BTreeMap<String, selectors::Plan>) -> PyResult<selectors::Emitted> {
    selectors::emit(plans).map_err(PyValueError::new_err)
}
#[pyfunction]
fn verify_selectors(
    py: Python<'_>,
    words: Vec<String>,
    rows: Vec<String>,
    owners: Names,
) -> PyResult<()> {
    py.allow_threads(|| {
        let refs: Vec<_> = words.iter().map(String::as_str).collect();
        packed::selectors::verify(&refs, &rows, &owners)
    })
    .map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(selector_plans, module)?)?;
    module.add_function(wrap_pyfunction!(selector_windows, module)?)?;
    module.add_function(wrap_pyfunction!(selector_recipe, module)?)?;
    module.add_function(wrap_pyfunction!(emit_selectors, module)?)?;
    module.add_function(wrap_pyfunction!(verify_selectors, module)?)?;
    Ok(())
}
