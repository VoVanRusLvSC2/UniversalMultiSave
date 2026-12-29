//! Transfer dense syntax rows directly. Only the small untyped event and
//! diagnostic lists, and the final printable report, cross as JSON.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::consequences::{self, catalog, Definition, Ledger, Node, Unit};

type Source = (
    String,
    String,
    Vec<Definition>,
    Vec<Node>,
    HashMap<usize, String>,
    String,
    String,
);

#[pyfunction]
fn action_effect(name: &str) -> &'static str {
    catalog::classify(name)
}

#[pyfunction]
fn action_evidence(name: &str, effect: &str, parsed: bool, resolved: bool) -> String {
    catalog::evidence(name, effect, parsed, resolved).to_string()
}

#[pyfunction]
fn consequence_graph(sources: Vec<Source>, catalog: Ledger) -> PyResult<String> {
    let mut files = vec![];
    let invalid = |e: serde_json::Error| PyValueError::new_err(e.to_string());
    for (path, source, definitions, nodes, types, triggers, errors) in sources {
        files.push(Unit {
            path,
            source,
            definitions,
            nodes,
            types,
            triggers: serde_json::from_str(&triggers).map_err(invalid)?,
            errors: serde_json::from_str(&errors).map_err(invalid)?,
        });
    }
    consequences::graph(&files, &catalog)
        .map(|v| v.to_string())
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn action_ledger(
    editor: &str,
    sdk: &str,
    files: Vec<consequences::ledger::Source>,
) -> PyResult<String> {
    consequences::ledger::audit(editor, sdk, &files)
        .map(|report| report.to_string())
        .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("ACTION_PROPERTIES", catalog::PROPERTIES.clone())?;
    module.add_function(wrap_pyfunction!(action_ledger, module)?)?;
    module.add_function(wrap_pyfunction!(action_effect, module)?)?;
    module.add_function(wrap_pyfunction!(action_evidence, module)?)?;
    module.add_function(wrap_pyfunction!(consequence_graph, module)?)?;
    Ok(())
}
