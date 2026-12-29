use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use serde_json::Value;
use ums_recovery::catalog::{self, Catalog};

fn decode(input: &str) -> PyResult<Value> {
    serde_json::from_str(input).map_err(|e| PyValueError::new_err(e.to_string()))
}

use ums_recovery::frontend::{self, Frontend};
#[pyclass(frozen, module = "_ums_native")]
pub(crate) struct RecoveryFrontend(pub(crate) Frontend);
#[pymethods]
impl RecoveryFrontend {
    #[new]
    fn new(root: std::path::PathBuf, sdk: &str, catalog: &str) -> PyResult<Self> {
        Frontend::load(&root, sdk, catalog)
            .map(Self)
            .map_err(PyValueError::new_err)
    }
    fn signatures(&self) -> String {
        self.0.signatures()
    }
    fn events(&self) -> &str {
        self.0.events()
    }
    fn boards(&self, excluded: Vec<String>) -> Option<&str> {
        self.0.boards(&excluded)
    }
    fn bundle(&self, role: &str) -> PyResult<String> {
        self.0.bundle(role).map_err(PyValueError::new_err)
    }
}

#[pyfunction]
fn sdk_evidence(group: &str, symbols: &str, catalog: &str) -> PyResult<String> {
    Catalog::new(&decode(symbols)?, &decode(catalog)?, &frontend::WRAPPERS)
        .evidence(group)
        .map(|v| v.to_string())
        .ok_or_else(|| PyValueError::new_err("unknown SDK evidence group"))
}

use ums_galaxy::audit;

#[pyfunction]
fn native_classes(editor: &str, sdk: &str) -> PyResult<String> {
    let classes = audit::native_classes(editor, sdk).map_err(PyValueError::new_err)?;
    serde_json::to_string(&classes).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn type_audit(
    py: Python<'_>,
    catalog: &str,
    editor: Vec<(String, Vec<String>)>,
    sources: Vec<audit::Source>,
) -> PyResult<String> {
    let catalog =
        serde_json::from_str(catalog).map_err(|e| PyValueError::new_err(e.to_string()))?;
    py.allow_threads(|| audit::report(&catalog, editor, sources))
        .map_err(PyValueError::new_err)
}

use ums_galaxy::transfer::{user_fields::Field, user_selectors};

#[pyfunction]
fn user_writers(sdk: &str) -> PyResult<String> {
    let value = decode(sdk)?;
    let names = user_selectors::names(&value).map_err(PyValueError::new_err)?;
    serde_json::to_string(&names).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
#[pyo3(signature=(result,sdk,folder=None))]
fn user_selectors_for_map(
    result: &str,
    sdk: &str,
    folder: Option<std::path::PathBuf>,
) -> PyResult<(Vec<Field>, Vec<String>)> {
    let sites = serde_json::from_str(result).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let (manifest, mut notes) = if let Some(path) = folder {
        ums_map::user_fields::catalog(&path)?
    } else {
        Default::default()
    };
    let rows = user_selectors::resolve(sites, &decode(sdk)?, &manifest, &mut notes);
    Ok((rows, notes))
}

use ums_map::catalog_targets as targets;

fn writes(result: &str) -> PyResult<Vec<targets::Write>> {
    let sites = serde_json::from_str(result).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(targets::writes(sites))
}
#[pyfunction]
fn catalog_writes(result: &str) -> PyResult<String> {
    let rows = writes(result)?;
    Ok(Value::Array(rows.iter().map(|w| w.report()).collect()).to_string())
}
#[pyfunction]
fn catalog_overlaps(result: &str, effects: Vec<(String, String)>) -> PyResult<String> {
    Ok(targets::overlaps(&writes(result)?, effects).to_string())
}
#[pyfunction]
fn catalog_prime(result: &str, sdk: &str) -> PyResult<(Vec<String>, Vec<String>)> {
    Ok(targets::prime(&writes(result)?, &decode(sdk)?))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("CATALOG_WRITERS", targets::WRITERS.to_vec())?;
    module.add_function(wrap_pyfunction!(catalog_writes, module)?)?;
    module.add_function(wrap_pyfunction!(catalog_overlaps, module)?)?;
    module.add_function(wrap_pyfunction!(catalog_prime, module)?)?;
    module.add_function(wrap_pyfunction!(user_writers, module)?)?;
    module.add_function(wrap_pyfunction!(user_selectors_for_map, module)?)?;
    module.add_function(wrap_pyfunction!(native_classes, module)?)?;
    module.add_function(wrap_pyfunction!(type_audit, module)?)?;
    module.add("SDK_RULES", catalog::RULES)?;
    module.add("SDK_MESSAGES", frontend::MESSAGES)?;
    module.add("SDK_CONTROL_READS", frontend::READS)?;
    module.add_class::<RecoveryFrontend>()?;
    module.add_function(wrap_pyfunction!(sdk_evidence, module)?)?;
    Ok(())
}
