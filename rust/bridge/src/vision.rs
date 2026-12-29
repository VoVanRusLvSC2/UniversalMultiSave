//! Python supplies the Recovery projections. The registry owns the ordering,
//! bank codec, hook generation and affected field inventory as one plan.
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyTuple},
};
use std::collections::{HashMap, HashSet};
use ums_galaxy::vision::{anchors, camera, fixed};
use ums_galaxy::{
    inventory::policy::Field,
    vision::{
        codec::{self, Codec, Entry, Recipes, Rule},
        hooks::{self, Site},
        Registry,
    },
};

pub(crate) fn fields(rows: &Bound<'_, PyAny>) -> PyResult<Vec<Field>> {
    let mut fields = vec![];
    for row in rows.try_iter()? {
        let row = row?;
        if row.get_item(1)?.extract::<String>()? == "revealer" {
            fields.push(crate::transfer::domains::field(&row)?);
        }
    }
    Ok(fields)
}

fn rule(value: &Bound<'_, PyAny>) -> PyResult<Rule> {
    let codes = if value.is_instance_of::<PyTuple>() {
        value.extract()?
    } else {
        vec![value.extract()?]
    };
    Rule::from_codes(codes).map_err(PyValueError::new_err)
}

pub(crate) fn codes(py: Python<'_>, value: &Rule) -> PyResult<Py<PyAny>> {
    let single = match value {
        Rule::Empty => 0,
        Rule::Entire => 1,
        Rule::Placed(ids) if ids.len() == 1 => ids[0],
        Rule::Placed(ids) => return Ok(PyTuple::new(py, ids)?.into_any().unbind()),
        Rule::Dynamic => return Err(PyValueError::new_err("Unproven vision recipe")),
    };
    Ok(single.into_pyobject(py)?.into_any().unbind())
}

fn rules(values: &Bound<'_, PyDict>) -> PyResult<Recipes> {
    values
        .iter()
        .map(|(k, v)| Ok((k.extract()?, rule(&v)?)))
        .collect()
}

#[pyfunction]
fn vision_describe(entries: Vec<Entry>, values: &Bound<'_, PyDict>) -> PyResult<Vec<String>> {
    Ok(codec::describe(&entries, &rules(values)?))
}

#[pyfunction]
fn vision_codec(
    entries: Vec<Entry>,
    values: &Bound<'_, PyDict>,
) -> PyResult<(String, String, String, String, String)> {
    let c = Codec::build(&entries, &rules(values)?).map_err(PyValueError::new_err)?;
    Ok((c.capture, c.load, c.validate, c.readback, c.release))
}

#[pyfunction]
fn vision_release(source: &str) -> PyResult<String> {
    hooks::release(source).map_err(PyValueError::new_err)
}

#[pyfunction]
fn vision_observe(
    source: &str,
    sites: Vec<Site>,
    playable: HashSet<usize>,
    timed: Vec<Site>,
) -> Option<String> {
    hooks::observe(source, sites, &playable, timed)
}

#[pyclass(module = "_ums_native", frozen)]
pub(crate) struct VisionRegistry(pub(crate) Registry);

#[pyfunction]
fn vision_registry(
    rows: &Bound<'_, PyAny>,
    ids: Vec<i32>,
    external: HashMap<String, i32>,
    prefix: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<VisionRegistry>> {
    Ok(Registry::new(
        ids,
        fields(rows)?,
        prefix.map(fields).transpose()?,
        external,
    )
    .map(VisionRegistry))
}

pub(crate) type Program<'py> = (
    String,
    String,
    Vec<Entry>,
    Bound<'py, PyDict>,
    Vec<String>,
    Vec<&'static str>,
    Vec<&'static str>,
);

pub(crate) type Patch<'py> = (Option<usize>, Program<'py>);

pub(crate) fn project(
    data: &Bound<'_, PyDict>,
) -> PyResult<ums_recovery::analysis::sight::Project> {
    let read = |field: &str| {
        data.get_item(field)?
            .ok_or_else(|| PyValueError::new_err(format!("Missing map vision input {field}")))
    };
    Ok(ums_recovery::analysis::sight::Project {
        code: read("code")?.extract()?,
        runtime: read("runtime")?.extract()?,
        includes: read("includes")?.extract()?,
        original: read("original")?.extract()?,
        fields: fields(&read("rows")?)?,
        ids: read("ids")?.extract()?,
        external: read("external")?.extract()?,
        labels: read("labels")?.extract()?,
        motion: read("motion")?.extract()?,
        mixed: read("mixed")?.extract()?,
    })
}

pub(crate) fn binding_input(
    data: &Bound<'_, PyDict>,
) -> PyResult<ums_recovery::analysis::sight::Input> {
    let read = |field: &str| {
        data.get_item(field)?
            .ok_or_else(|| PyValueError::new_err(format!("Missing vision input {field}")))
    };
    let placed = read("placed")?
        .downcast_into::<PyDict>()?
        .iter()
        .map(|(key, value)| {
            Ok((
                key.extract()?,
                value.get_item(0)?.extract()?,
                rule(&value.get_item(1)?)?,
            ))
        })
        .collect::<PyResult<_>>()?;
    let named = read("named")?
        .downcast_into::<PyDict>()?
        .iter()
        .map(|(key, value)| Ok((key.extract()?, value.len()?)))
        .collect::<PyResult<_>>()?;
    Ok(ums_recovery::analysis::sight::Input {
        source: read("source")?.extract()?,
        runtime: read("runtime")?.extract()?,
        other: read("other")?.extract()?,
        declarations: read("declarations")?.extract()?,
        mixed: read("mixed")?.extract()?,
        placed,
        named,
    })
}

pub(crate) fn bound(
    py: Python<'_>,
    out: ums_recovery::analysis::sight::Binding,
) -> PyResult<Program<'_>> {
    let p = out.program;
    let recipes = PyDict::new(py);
    for (path, _, _) in &p.entries {
        if let Some(value) = p.recipes.get(path) {
            recipes.set_item(path, codes(py, value)?)?;
        }
    }
    Ok((
        out.source,
        out.runtime,
        p.entries,
        recipes,
        p.owners,
        p.capture,
        p.restore,
    ))
}
#[pyfunction]
fn fixed_vision_workers(
    recipes: &Bound<'_, PyDict>,
    transformed: &str,
) -> PyResult<(String, HashMap<String, String>)> {
    let inputs = recipes
        .iter()
        .map(|(key, value)| Ok((key.extract()?, value.extract()?)))
        .collect::<PyResult<_>>()?;
    let result = fixed::emit(inputs, transformed);
    Ok((result.source, result.owners))
}

#[pyfunction]
fn camera_bounds(
    units: Vec<String>,
    sites: &Bound<'_, PyAny>,
) -> PyResult<Option<(Vec<String>, usize)>> {
    let Some(anchor) = units.first().and_then(|code| camera::native_header(code)) else {
        return Ok(None);
    };
    let mut output = vec![];
    let mut count = 0;
    for (i, src) in units.into_iter().enumerate() {
        if src.contains("UMS49_Camera") || src.contains("ums49Camera") {
            return Ok(None);
        }
        let positions = if src.contains("CameraSetBounds") {
            let Some(found) = sites.call1((&src,))?.extract::<Option<Vec<Site>>>()? else {
                return Ok(None);
            };
            found
        } else {
            vec![]
        };
        count += positions.len();
        if i != 0 && positions.is_empty() {
            output.push(src);
            continue;
        }
        let Some(code) = camera::instrument(&src, positions, (i == 0).then_some(anchor)) else {
            return Ok(None);
        };
        output.push(code);
    }
    Ok((count > 0).then_some((output, count)))
}

#[pyfunction]
fn vision_include(code: &str) -> Option<usize> {
    anchors::include_end(code, false).map(|pos| code[..pos].chars().count())
}
#[pyfunction]
fn vision_span(code: &str) -> Option<(usize, usize)> {
    anchors::trigger_span(code)
}
#[pyfunction]
fn vision_prototypes(runtime: &str) -> String {
    anchors::prototypes(runtime)
}

use ums_galaxy::vision::packed;

#[pyfunction]
fn verify_vision(py: Python<'_>, words: Vec<String>, rows: Vec<String>) -> PyResult<usize> {
    py.allow_threads(move || {
        let text = words.iter().map(String::as_str).collect::<Vec<_>>();
        packed::transaction(&text, &rows).map(usize::from)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_vision_cursor(
    py: Python<'_>,
    sources: Vec<String>,
    durations: Option<usize>,
) -> PyResult<usize> {
    py.allow_threads(move || packed::cursor(&sources, durations))
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn verify_vision_table(py: Python<'_>, sources: Vec<String>, declared: bool) -> PyResult<usize> {
    py.allow_threads(move || packed::table_writes(&sources, declared))
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn vision_area_routes(
    py: Python<'_>,
    sources: Vec<String>,
    declared: bool,
) -> PyResult<HashMap<&'static str, usize>> {
    py.allow_threads(move || packed::area_routes(&sources, declared))
        .map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify_vision, module)?)?;
    module.add_function(wrap_pyfunction!(verify_vision_cursor, module)?)?;
    module.add_function(wrap_pyfunction!(verify_vision_table, module)?)?;
    module.add_function(wrap_pyfunction!(vision_area_routes, module)?)?;
    module.add("VISION_HOOKS", hooks::HOOKS.to_vec())?;
    module.add_class::<VisionRegistry>()?;
    module.add_function(wrap_pyfunction!(vision_include, module)?)?;
    module.add_function(wrap_pyfunction!(vision_span, module)?)?;
    module.add_function(wrap_pyfunction!(vision_prototypes, module)?)?;
    module.add_function(wrap_pyfunction!(fixed_vision_workers, module)?)?;
    module.add_function(wrap_pyfunction!(camera_bounds, module)?)?;
    module.add_function(wrap_pyfunction!(vision_registry, module)?)?;
    module.add_function(wrap_pyfunction!(vision_codec, module)?)?;
    module.add_function(wrap_pyfunction!(vision_describe, module)?)?;
    module.add_function(wrap_pyfunction!(vision_observe, module)?)?;
    module.add_function(wrap_pyfunction!(vision_release, module)?)?;
    Ok(())
}
