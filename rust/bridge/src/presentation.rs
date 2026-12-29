use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::presentation::{rewrite, Pass};

#[pyfunction]
fn placed_actions(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Placed).map_err(PyValueError::new_err)
}

#[pyfunction]
fn unit_animations(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Animation).map_err(PyValueError::new_err)
}

#[pyfunction]
fn index_table_names(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Table).map_err(PyValueError::new_err)
}

type Pairs = Vec<(String, String)>;
type JournalOutput = (String, Pairs, Pairs, Vec<String>);

use crate::queries::analysis::RecoveryAnalysis;
use std::collections::{BTreeSet, HashSet};
use ums_map::gui::presentation as edit;

fn placed(ids: Vec<i32>) -> BTreeSet<i32> {
    ids.into_iter().filter(|n| *n > 0).collect()
}

#[pyfunction]
fn presentation_token(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    name: &str,
    values: Vec<String>,
) -> PyResult<Option<String>> {
    ast.with(py, move |a| a.presentation_token(name, &values))
}

#[pyfunction]
fn observe_actions(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    body: &str,
    vision: bool,
    doodads: Vec<i32>,
) -> PyResult<JournalOutput> {
    ast.with(py, move |a| {
        let (script, log) = a.observe_actions(body, vision, &placed(doodads))?;
        Ok((script, log.recipes, log.actors, log.counts))
    })
}

#[pyfunction]
fn observed_calls(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    body: &str,
    adapter: bool,
) -> PyResult<String> {
    ast.with(py, |a| {
        if adapter {
            a.observed_adapter(body)
        } else {
            a.observed_calls(body)
        }
    })
}

#[pyfunction]
fn gate_events(
    py: Python<'_>,
    code: &str,
    scopes: Vec<edit::PauseInput>,
) -> PyResult<edit::PauseOutput> {
    py.allow_threads(move || edit::pause(code, scopes))
        .map_err(PyValueError::new_err)
}

type EditorInput = (
    edit::Tree,
    HashSet<String>,
    edit::Actions,
    Vec<edit::Call>,
    Vec<String>,
);
type EditorOutput = (String, String, String, String, Vec<edit::Update>);

#[pyfunction]
fn visual_bindings(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    doc: EditorInput,
    code: &str,
    runtime: &str,
    settings: (bool, bool, Vec<i32>),
) -> PyResult<EditorOutput> {
    let (tree, used, actions, calls, references) = doc;
    let (cinema, vision, ids) = settings;
    let options = edit::Options {
        cinema,
        vision,
        doodads: placed(ids),
    };
    ast.with(py, move |a| {
        let doc = edit::Document {
            tree,
            used,
            actions,
            calls,
            references,
        };
        let result = edit::plan(a, doc, code, runtime, options)?;
        Ok((
            result.code,
            result.runtime,
            result.repaint,
            result.report,
            result.changes,
        ))
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(gate_events, module)?)?;
    module.add_function(wrap_pyfunction!(visual_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(presentation_token, module)?)?;
    module.add_function(wrap_pyfunction!(observe_actions, module)?)?;
    module.add_function(wrap_pyfunction!(unit_animations, module)?)?;
    module.add_function(wrap_pyfunction!(index_table_names, module)?)?;
    module.add_function(wrap_pyfunction!(placed_actions, module)?)?;
    module.add_function(wrap_pyfunction!(observed_calls, module)?)?;
    Ok(())
}
