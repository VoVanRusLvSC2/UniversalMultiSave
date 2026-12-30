//! Project storage declarations into the existing compiler's row protocol.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use ums_galaxy::declarations::{self, Detail};

type Row = (
    String,
    String,
    Option<(usize, usize)>,
    Vec<Vec<String>>,
    Option<Vec<String>>,
);

#[pyfunction]
fn global_declarations(py: Python<'_>, source: &str) -> PyResult<Vec<Row>> {
    py.allow_threads(|| {
        let nodes = declarations::declarations(source).map_err(PyValueError::new_err)?;
        Ok(nodes
            .into_iter()
            .map(|d| {
                let name = d.name.to_owned();
                match d.detail {
                    Detail::Record { start, end } => {
                        ("struct".to_owned(), name, Some((start, end)), vec![], None)
                    }
                    Detail::Constant(value) => (
                        "const".to_owned(),
                        name,
                        None,
                        vec![],
                        Some(value.into_iter().map(String::from).collect()),
                    ),
                    Detail::Variable { kind, dimensions } => (
                        kind.to_owned(),
                        name,
                        None,
                        dimensions
                            .into_iter()
                            .map(|d| d.into_iter().map(String::from).collect())
                            .collect(),
                        None,
                    ),
                }
            })
            .collect())
    })
}

#[pyfunction]
fn array_extent(expr: Vec<String>, constants: &Bound<'_, PyDict>) -> Option<i32> {
    declarations::extent(&expr, |name| constants.get_item(name).ok()??.extract().ok())
}

use std::collections::{HashMap, HashSet};
use ums_galaxy::{inventory, storage};

type ScriptRows = (
    Vec<storage::Field>,
    HashSet<String>,
    HashSet<String>,
    HashMap<String, i32>,
);

use crate::queries::analysis::RecoveryAnalysis;
use inventory::project;
type ExternalRows = (
    Vec<inventory::Constant>,
    Vec<(String, String)>,
    Vec<inventory::Variable>,
);
type Collected = (
    std::collections::BTreeMap<String, &'static str>,
    ScriptRows,
    HashSet<String>,
    HashSet<String>,
    HashSet<Option<String>>,
    Vec<String>,
    Vec<String>,
);

#[pyfunction]
fn script_project(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    xml: &str,
    sources: Vec<String>,
    includes: Vec<String>,
    external: ExternalRows,
    aliases: Vec<inventory::Alias>,
) -> PyResult<Collected> {
    let (constants, records, variables) = external;
    let inputs = project::Declarations {
        constants,
        records,
        variables,
    };
    let export = sources
        .first()
        .ok_or_else(|| PyValueError::new_err("Missing map script"))?;
    let state = ast.with(py, |a| {
        ums_map::gui::storage::collect(a, xml, export, includes, inputs, aliases, &sources)
    })?;
    let plan = state.plan;
    let data = plan.storage;
    let rows = (data.fields, data.roots, data.handles, data.external_sizes);
    Ok((
        state.hints,
        rows,
        plan.local,
        plan.unused,
        plan.scripts,
        plan.banks,
        plan.warnings,
    ))
}

#[pyfunction]
fn script_fields(
    constants: Vec<inventory::Constant>,
    records: Vec<(String, String)>,
    variables: Vec<inventory::Variable>,
    aliases: Vec<inventory::Alias>,
) -> PyResult<ScriptRows> {
    let data = inventory::inventory(constants, records, variables, aliases)
        .map_err(PyValueError::new_err)?;
    Ok((data.fields, data.roots, data.handles, data.external_sizes))
}

type Handles = (
    std::collections::BTreeMap<String, &'static str>,
    HashSet<String>,
    bool,
);

#[pyfunction]
#[pyo3(signature=(sources,roots=None))]
fn handle_hints(sources: Vec<String>, roots: Option<HashSet<String>>) -> PyResult<Handles> {
    let mut facts = ums_galaxy::handles::Evidence::default();
    for source in sources {
        facts
            .collect(&source, roots.as_ref())
            .map_err(PyValueError::new_err)?;
    }
    Ok((facts.hints, facts.boards, facts.creates_board))
}

type MapFacts = (
    Handles,
    HashSet<String>,
    HashSet<&'static str>,
    HashSet<String>,
    HashSet<String>,
    HashSet<String>,
);

#[pyfunction]
fn map_handle_facts(source: &str, script_roots: HashSet<String>) -> PyResult<MapFacts> {
    let mut data = ums_galaxy::handles::Evidence::default();
    let life = data
        .collect_map(source, &script_roots)
        .map_err(PyValueError::new_err)?;
    Ok((
        (data.hints, data.boards, data.creates_board),
        life.destroyed,
        life.destroyed_all,
        life.objectives,
        life.retired_triggers,
        life.single_use,
    ))
}

#[pyfunction]
fn fragment_fields(source: &str, sizes: HashMap<String, i32>) -> PyResult<Vec<storage::Field>> {
    ums_galaxy::fragment::fields(source, sizes).map_err(PyValueError::new_err)
}

#[pyfunction]
fn prior_units(code: &str) -> String {
    ums_galaxy::schema::prior_units(code)
}

#[pyfunction]
fn wait_schemas(
    py: Python<'_>,
    workers: Vec<ums_galaxy::schema::Worker>,
    joins: bool,
    doodads: Vec<u32>,
) -> Vec<String> {
    py.allow_threads(|| ums_galaxy::schema::signatures(&workers, joins, &doodads))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(prior_units, module)?)?;
    module.add_function(wrap_pyfunction!(wait_schemas, module)?)?;
    module.add_function(wrap_pyfunction!(fragment_fields, module)?)?;
    module.add_function(wrap_pyfunction!(map_handle_facts, module)?)?;
    module.add_function(wrap_pyfunction!(handle_hints, module)?)?;
    module.add_function(wrap_pyfunction!(script_project, module)?)?;
    module.add_function(wrap_pyfunction!(script_fields, module)?)?;
    module.add_function(wrap_pyfunction!(global_declarations, module)?)?;
    module.add_function(wrap_pyfunction!(array_extent, module)?)?;
    Ok(())
}
