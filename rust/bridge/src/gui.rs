use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::collections::{BTreeMap, HashSet};
use ums_map::gui;

type GuiProjection = (Vec<usize>, usize, Vec<(String, usize)>);

#[pyfunction]
fn gui_tree(
    items: Vec<gui::Item>,
    enabled: bool,
    definitions: Vec<gui::Definition>,
    scripts: HashSet<String>,
    names: Vec<String>,
    prefix: &str,
) -> PyResult<GuiProjection> {
    let order =
        gui::walk(&items, enabled, &definitions, &scripts).map_err(PyValueError::new_err)?;
    let bindings = if names.is_empty() {
        vec![]
    } else {
        gui::bindings(&order.triggers, &definitions, &names, prefix)
    };
    Ok((order.triggers, order.after_scripts, bindings))
}

#[pyfunction]
fn campaign_includes(
    code: &str,
    local: HashSet<String>,
    used: HashSet<String>,
) -> PyResult<BTreeMap<String, String>> {
    ums_galaxy::libraries::campaign(code, &local, &used).map_err(PyValueError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(gui_tree, module)?)?;
    module.add_function(wrap_pyfunction!(campaign_includes, module)?)?;
    Ok(())
}
