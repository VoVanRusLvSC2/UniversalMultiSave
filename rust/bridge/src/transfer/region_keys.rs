//! Adapt Recovery region recipes while preserving tuple-based schema inputs.
use super::names;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyList, PyTuple},
};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::{
        region_keys::{self, Keys, Startup},
        shapes,
    },
    transfer::Names,
};

use std::path::PathBuf;
use ums_map::anchors;

type Placed = (Vec<i32>, Vec<String>, Vec<i32>, Vec<i32>);
#[pyfunction]
fn placed_manifest(py: Python<'_>, folder: PathBuf) -> Placed {
    py.allow_threads(|| {
        let regions = anchors::placed_regions(&folder);
        let [points, units] = anchors::placed_objects(&folder, ["ObjectPoint", "ObjectUnit"]);
        (regions.ids, regions.labels, points, units)
    })
}
#[pyfunction]
fn placed_regions(py: Python<'_>, folder: PathBuf) -> (Vec<i32>, Vec<String>) {
    py.allow_threads(|| {
        let regions = anchors::placed_regions(&folder);
        (regions.ids, regions.labels)
    })
}
#[pyfunction]
fn placed_points(py: Python<'_>, folder: PathBuf, tag: &str) -> Vec<i32> {
    py.allow_threads(|| {
        let [ids] = anchors::placed_objects(&folder, [tag]);
        ids
    })
}

pub(crate) fn keys(ids: &Bound<'_, PyAny>, startup: &Bound<'_, PyAny>) -> PyResult<Keys> {
    let ids = ids
        .try_iter()?
        .map(|n| n?.extract())
        .collect::<PyResult<_>>()?;
    let anchors = startup
        .try_iter()?
        .map(|r| {
            let r = r?;
            Ok((r.get_item(0)?.extract()?, r.get_item(1)?.str()?.extract()?))
        })
        .collect::<PyResult<Vec<Startup>>>()?;
    Keys::new(ids, anchors).map_err(PyValueError::new_err)
}

#[pyfunction]
fn region_codes(
    ids: &Bound<'_, PyAny>,
    startup: &Bound<'_, PyAny>,
) -> PyResult<Vec<(String, String, i32)>> {
    Ok(keys(ids, startup)?.startup)
}

#[pyfunction]
fn region_address(path: &str) -> String {
    region_keys::address(path)
}

#[pyfunction]
fn region_code(
    ids: &Bound<'_, PyAny>,
    startup: &Bound<'_, PyAny>,
    target: &str,
) -> PyResult<String> {
    let plan = keys(ids, startup)?;
    match target {
        "fields" => Ok(plan.fields()),
        "waits" => Ok(plan.waits()),
        "keys" => Ok(plan.keys()),
        _ => Err(PyValueError::new_err("Unknown region emitter")),
    }
}

type Owners<'py> = (BTreeMap<String, String>, Names, Bound<'py, PyDict>);

#[pyfunction]
fn region_owners<'py>(scripts: &Bound<'py, PyAny>, expanded: bool) -> PyResult<Owners<'py>> {
    let plan = keys(
        &scripts.getattr("region_ids")?,
        &scripts.getattr("startup_regions")?,
    )?;
    let args = if expanded {
        scripts.getattr("region_arguments")?.extract()?
    } else {
        vec![]
    };
    let owners = plan.owners(
        &names(scripts, "union_events")?,
        &names(scripts, "mutable_geometry")?,
        args,
    );
    let sources = PyDict::new(scripts.py());
    for (field, (function, keys)) in owners.sources {
        sources.set_item(field, (function, PyTuple::new(scripts.py(), keys)?))?;
    }
    Ok((owners.startup, owners.batches, sources))
}

#[pyfunction]
fn pending_verdicts(report: Vec<String>, candidates: Names) -> PyResult<HashMap<String, usize>> {
    shapes::pending(&report, &candidates).map_err(PyValueError::new_err)
}

#[pyfunction]
fn bind_region_shapes(
    scripts: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyList>,
    report: &Bound<'_, PyList>,
    candidates: Names,
    geometries: &Bound<'_, PyDict>,
) -> PyResult<u32> {
    if candidates.is_empty() {
        return Ok(0);
    }
    let positions = shapes::pending(&report.extract::<Vec<String>>()?, &candidates)
        .map_err(PyValueError::new_err)?;
    let fields = rows
        .iter()
        .map(|row| super::domains::field(&row))
        .collect::<PyResult<Vec<_>>>()?;
    let mut available = candidates;
    for (key, _) in geometries.iter() {
        available.remove(&key.extract::<String>()?);
    }
    let (width, claims) = shapes::bind(
        &fields,
        available,
        &scripts.getattr("scope_regions")?.extract()?,
        scripts.getattr("shape_families")?.extract()?,
    );
    for claim in claims {
        report.set_item(positions[&claim.path], claim.verdict)?;
        report.append(claim.evidence)?;
        geometries.set_item(claim.path, claim.recipe)?;
    }
    Ok(width)
}

#[pyfunction]
fn region_helpers(
    shapes: BTreeMap<String, String>,
    slots: u32,
    scripts: &Bound<'_, PyAny>,
) -> PyResult<Vec<String>> {
    ums_galaxy::transfer::region_helpers::emit(
        shapes,
        slots,
        names(scripts, "rectangle_candidates")?,
    )
    .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(placed_manifest, module)?)?;
    module.add_function(wrap_pyfunction!(placed_regions, module)?)?;
    module.add_function(wrap_pyfunction!(placed_points, module)?)?;
    module.add_function(wrap_pyfunction!(region_codes, module)?)?;
    module.add_function(wrap_pyfunction!(region_address, module)?)?;
    module.add_function(wrap_pyfunction!(region_code, module)?)?;
    module.add_function(wrap_pyfunction!(region_owners, module)?)?;
    module.add_function(wrap_pyfunction!(pending_verdicts, module)?)?;
    module.add_function(wrap_pyfunction!(bind_region_shapes, module)?)?;
    module.add_function(wrap_pyfunction!(region_helpers, module)?)?;
    module.add("REGION_FAMILY_CAPACITY", shapes::MAX_CELLS)?;
    Ok(())
}
