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
use std::collections::BTreeSet;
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
#[pyo3(signature=(ast,code,adapter,campaign,snippets))]
fn observe_export(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    code: &str,
    adapter: &str,
    campaign: Option<bool>,
    snippets: Vec<String>,
) -> PyResult<(String, String, Vec<String>, String)> {
    ast.with(py, move |a| {
        a.observe_export(code, adapter, campaign, snippets)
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

use ums_map::gui::{document, transaction::Patch};
type Paired = (String, usize, Vec<Patch>);

#[pyfunction]
fn gate_events(py: Python<'_>, xml: &str, code: &str, library: &str) -> PyResult<Paired> {
    let (script, count, tx) = py
        .allow_threads(|| document::pause(xml, code, library))
        .map_err(PyValueError::new_err)?;
    Ok((script, count, tx.patches()))
}
#[pyfunction]
fn placed_conditions(py: Python<'_>, xml: &str, code: &str) -> PyResult<Paired> {
    let (script, count, tx) = py
        .allow_threads(|| document::conditions(xml, code))
        .map_err(PyValueError::new_err)?;
    Ok((script, count, tx.patches()))
}

type EditorOutput = (String, String, String, String, Vec<Patch>);
#[pyfunction]
fn visual_bindings(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    xml: &str,
    code: &str,
    runtime: &str,
    settings: (bool, bool, Vec<i32>),
) -> PyResult<EditorOutput> {
    let (cinema, vision, ids) = settings;
    let options = edit::Options {
        cinema,
        vision,
        doodads: placed(ids),
    };
    ast.with(py, move |a| {
        let (out, tx) = document::visual(a, xml, code, runtime, options)?;
        Ok((out.code, out.runtime, out.repaint, out.report, tx.patches()))
    })
}

use std::path::PathBuf;
use ums_galaxy::presentation::doodads::Values;

#[pyfunction]
#[pyo3(signature=(ast,code,runtime,ids,folder=None))]
fn placed_doodads(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    code: String,
    runtime: String,
    ids: Vec<i32>,
    folder: Option<PathBuf>,
) -> PyResult<(String, String, String)> {
    ast.with(py, move |ctx| {
        ums_map::doodads::project(ctx, code, runtime, placed(ids), folder.as_deref())
    })
}

#[pyfunction]
fn doodad_defaults(folder: PathBuf, ids: Vec<i32>) -> (Values, Values) {
    let data = ums_map::doodads::defaults(Some(&folder), &placed(ids));
    let heights = data
        .coordinates
        .into_iter()
        .map(|(id, [_, _, z])| (id, z))
        .collect();
    (heights, data.tints)
}

#[pyfunction]
fn verify_doodad_actions(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    script: &str,
    rows: Vec<String>,
) -> PyResult<()> {
    ast.with(py, |ctx| ctx.verify_doodad_actions(script, &rows))
}

type LinkInputs = (String, String, String, String, Option<bool>);
type EditorOptions = (
    String,
    std::collections::HashSet<String>,
    bool,
    String,
    Vec<(String, String)>,
    bool,
    bool,
);

#[pyfunction]
fn export_scenario(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &crate::effects::Effects,
    xml: &str,
    source: &str,
    inputs: LinkInputs,
    options: EditorOptions,
) -> PyResult<(String, String, String)> {
    let (id, adapter, workers, events, cinema) = inputs;
    let (load, required, inspect_scripts, watcher, external, expanded, films) = options;
    ast.with(py, move |a| {
        let scenario = ums_galaxy::linker::Scenario {
            id: &id,
            adapter: &adapter,
            workers: &workers,
            events: &events,
            cinema,
        };
        document::export::link(
            a,
            &effects.0,
            xml,
            source,
            document::export::Plan {
                scenario,
                load: &load,
                required,
                inspect_scripts,
                watcher: &watcher,
                external,
                expanded,
                films,
            },
        )
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(placed_doodads, module)?)?;
    module.add_function(wrap_pyfunction!(doodad_defaults, module)?)?;
    module.add_function(wrap_pyfunction!(verify_doodad_actions, module)?)?;
    module.add_function(wrap_pyfunction!(gate_events, module)?)?;
    module.add_function(wrap_pyfunction!(placed_conditions, module)?)?;
    module.add_function(wrap_pyfunction!(visual_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(presentation_token, module)?)?;
    module.add_function(wrap_pyfunction!(observe_actions, module)?)?;
    module.add_function(wrap_pyfunction!(unit_animations, module)?)?;
    module.add_function(wrap_pyfunction!(index_table_names, module)?)?;
    module.add_function(wrap_pyfunction!(placed_actions, module)?)?;
    module.add_function(wrap_pyfunction!(export_scenario, module)?)?;
    module.add_function(wrap_pyfunction!(observe_export, module)?)?;
    module.add_function(wrap_pyfunction!(observed_calls, module)?)?;
    Ok(())
}
