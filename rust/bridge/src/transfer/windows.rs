//! Keep Recovery queries on the existing worker. All merging, clock
//! validation and constructor emission use the same Rust recipe reader.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    retirements,
    window_owners::{self, Constructors},
    window_recipes::{self, Clocks, Templates},
    Names,
};

#[pyfunction]
fn window_styles() -> PyResult<String> {
    serde_json::to_string(window_recipes::PRESENTATION)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}
#[pyfunction]
fn window_templates(items: &str) -> PyResult<Templates> {
    let records = serde_json::from_str(items)
        .map_err(|e| PyValueError::new_err(format!("Invalid window origins: {e}")))?;
    window_recipes::merge(records).map_err(PyValueError::new_err)
}
#[pyfunction]
fn window_startup(
    origins: Clocks,
    templates: Templates,
    started: Names,
    records: Names,
) -> PyResult<(Clocks, Clocks)> {
    let (mut clocks, layouts) =
        window_recipes::startup(&origins, &templates, &started).map_err(PyValueError::new_err)?;
    window_owners::bind_records(&mut clocks, &origins, &records, &started)
        .map_err(PyValueError::new_err)?;
    Ok((clocks, layouts))
}
#[pyfunction]
fn guarded_constructor(recipe: &str, target: &str) -> PyResult<String> {
    window_recipes::guarded(recipe, target).map_err(PyValueError::new_err)
}

#[pyfunction]
fn window_candidates(
    templates: Templates,
    imports: Names,
    records: bool,
) -> (Vec<String>, Vec<String>) {
    window_owners::candidates(&templates, &imports, records)
}
#[pyfunction]
fn window_records(rows: &str, imports: Names) -> PyResult<(Clocks, Clocks)> {
    let rows = serde_json::from_str(rows)
        .map_err(|e| PyValueError::new_err(format!("Invalid timer window record: {e}")))?;
    Ok(window_owners::record_owners(rows, &imports))
}
#[pyfunction]
fn direct_windows(private: Constructors, imports: Names) -> PyResult<(Constructors, Names)> {
    window_owners::direct(private, &imports).map_err(PyValueError::new_err)
}
#[pyfunction]
fn checked_windows(direct: Constructors, retired: Constructors) -> PyResult<(Names, Clocks)> {
    window_owners::checked(&direct, &retired).map_err(PyValueError::new_err)
}

#[pyfunction]
fn close_releases(code: &str, report: &str, query: &Bound<'_, PyAny>) -> PyResult<String> {
    retirements::close(code, report, |fragment, paths, op| {
        let requested = serde_json::to_string(paths).map_err(|e| e.to_string())?;
        let rows: Option<String> = query
            .call1(("umsWindowRetirements", fragment, requested, op))
            .and_then(|value| value.extract())
            .map_err(|e| e.to_string())?;
        let rows = rows.ok_or("Cannot verify owned handle releases in the game script")?;
        serde_json::from_str(&rows).map_err(|e| e.to_string())
    })
    .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(window_candidates, module)?)?;
    module.add_function(wrap_pyfunction!(window_records, module)?)?;
    module.add_function(wrap_pyfunction!(direct_windows, module)?)?;
    module.add_function(wrap_pyfunction!(checked_windows, module)?)?;
    module.add_function(wrap_pyfunction!(close_releases, module)?)?;
    module.add_function(wrap_pyfunction!(window_styles, module)?)?;
    module.add_function(wrap_pyfunction!(window_templates, module)?)?;
    module.add_function(wrap_pyfunction!(window_startup, module)?)?;
    module.add_function(wrap_pyfunction!(guarded_constructor, module)?)?;
    Ok(())
}
