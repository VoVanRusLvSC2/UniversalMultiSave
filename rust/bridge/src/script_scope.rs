//! Project the dense Recovery tree down to the few facts used across files.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::BTreeMap;
use ums_galaxy::inventory::scope::{self, Facts};

struct QueryError(PyErr);
impl From<String> for QueryError {
    fn from(error: String) -> Self {
        Self(PyValueError::new_err(error))
    }
}
impl From<PyErr> for QueryError {
    fn from(error: PyErr) -> Self {
        Self(error)
    }
}

fn pairs(node: &Bound<'_, PyAny>, key: &str) -> PyResult<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    for row in node.call_method1("get", (key, ()))?.try_iter()? {
        let row = row?;
        result.insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
    }
    Ok(result)
}
fn project(tree: Bound<'_, PyAny>, init: bool) -> PyResult<Facts> {
    if tree.get_item("errors")?.is_truthy()? {
        return Ok(Facts {
            errors: true,
            ..Facts::default()
        });
    }
    let mut facts = Facts::default();
    let state = tree.get_item("state")?;
    for row in state.get_item("aliases")?.try_iter()? {
        let r = row?;
        facts.aliases.push((
            r.get_item(0)?.extract()?,
            r.get_item(1)?.extract()?,
            r.get_item(2)?.extract()?,
        ));
    }
    facts.literal = pairs(&state, "literalHandles")?;
    facts.derived = pairs(&state, "unitHandles")?;
    facts.reset = pairs(&tree, "resetOnlyMembers")?;
    if init {
        let mut entries = vec![];
        for (i, row) in tree.get_item("functions")?.try_iter()?.enumerate() {
            if row?.get_item(2)?.eq("InitMap")? {
                entries.push(i);
            }
        }
        if let [entry] = entries.as_slice() {
            for row in tree.get_item("calls")?.try_iter()? {
                let r = row?;
                if r.get_item(2)?.eq(*entry)? && r.get_item(4)?.eq(0)? {
                    facts.startup.push(r.get_item(3)?.extract()?);
                }
            }
        }
    }
    Ok(facts)
}

#[pyfunction]
fn script_scope(
    state: &Bound<'_, PyAny>,
    sources: Vec<String>,
    index: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let scope = scope::resolve::<QueryError>(&sources, |i, init| {
        Ok(project(index.call1((&sources[i],))?, init)?)
    })
    .map_err(|e| e.0)?;
    state.setattr("include_names", scope.include)?;
    state.setattr("include_actions", scope.actions)?;
    state.setattr("private_include_names", scope.private)?;
    state.setattr(
        "startup_imports",
        pyo3::types::PyFrozenSet::new(state.py(), scope.imports)?,
    )?;
    state.setattr("aliases", scope.aliases)?;
    state.setattr("literal_handles", scope.literal)?;
    state.setattr("unit_handles", scope.derived)?;
    state.setattr("reset_members", scope.reset)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(script_scope, module)?)?;
    Ok(())
}
