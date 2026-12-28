//! The remaining host callback allocates synthetic trigger IDs. All direct
//! calls, nested expressions and returns are lowered by the Rust compiler.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::inline::{self, expressions, Helpers, Names, Sites};

#[pyfunction]
fn action_locals(source: &str) -> PyResult<(Vec<String>, String)> {
    inline::locals::hoist(source).map_err(PyValueError::new_err)
}

#[pyfunction]
fn first_result(
    line: &str,
    kinds: HashMap<String, String>,
    temp: &str,
    indices: Names,
) -> PyResult<Option<expressions::Split>> {
    expressions::first(line, |name| kinds.get(name).cloned(), temp, &indices)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
#[pyo3(signature=(body,helpers,defer=None))]
fn flatten_calls(
    body: &str,
    helpers: Helpers,
    defer: Option<&Bound<'_, PyAny>>,
) -> PyResult<(String, Sites)> {
    let Some(defer) = defer else {
        return inline::expand(body, &helpers, |_, _, _, _| Ok(None))
            .map_err(PyValueError::new_err);
    };
    let split = if defer.hasattr("split")? {
        Some(defer.getattr("split")?)
    } else {
        None
    };
    let mut failure = None;
    let request = |name: &str,
                   args: &[&str],
                   dest: Option<&str>,
                   recursive: bool|
     -> PyResult<Option<String>> {
        if !recursive {
            let Some(split) = &split else { return Ok(None) };
            if !split.call1((name,))?.is_truthy()? {
                return Ok(None);
            }
        }
        let result = if let Some(var) = dest {
            if split.is_none() || helpers[name].0 != "bool" {
                return Err(PyValueError::new_err(format!("recursive call to {name}")));
            }
            defer.call1((name, args.to_vec(), var))?
        } else {
            defer.call1((name, args.to_vec()))?
        };
        Ok(Some(result.extract()?))
    };
    let result = inline::expand(body, &helpers, |name, args, dest, recursive| {
        request(name, args, dest, recursive).map_err(|error| {
            failure = Some(error);
            String::new()
        })
    });
    result.map_err(|msg| failure.unwrap_or_else(|| PyValueError::new_err(msg)))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("MAX_EXPANDED_BYTES", inline::LIMIT)?;
    module.add_function(wrap_pyfunction!(action_locals, module)?)?;
    module.add_function(wrap_pyfunction!(first_result, module)?)?;
    module.add_function(wrap_pyfunction!(flatten_calls, module)?)?;
    Ok(())
}
