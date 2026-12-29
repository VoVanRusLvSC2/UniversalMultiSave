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
        proofs::{self, Candidates, Proof},
        Context, Mixed, Registry,
    },
};

fn fields(rows: &Bound<'_, PyAny>) -> PyResult<Vec<Field>> {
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

fn codes(py: Python<'_>, value: &Rule) -> PyResult<Py<PyAny>> {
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

type Rows = Vec<serde_json::Value>;
#[pyfunction]
fn vision_sources<'py>(
    rows: &Bound<'py, PyAny>,
    ids: Vec<i32>,
    query: &Bound<'py, PyAny>,
    whole: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let candidates = Candidates::new(&fields(rows)?);
    let out = PyDict::new(rows.py());
    if candidates.keys.is_empty() {
        return Ok(out);
    }
    let records = |keys: &[String], lifted: bool| -> PyResult<Rows> {
        let input =
            serde_json::to_string(keys).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let raw = query.call1((input, lifted))?.extract::<String>()?;
        serde_json::from_str(&raw).map_err(|e| PyValueError::new_err(e.to_string()))
    };
    let initial = records(&candidates.keys, false)?;
    let proofs = if whole {
        let before = candidates.trace(&initial);
        if before.is_empty() {
            return Ok(out);
        }
        let keys = before.iter().map(|v| v.key.clone()).collect::<Vec<_>>();
        let after = candidates.trace(&records(&keys, true)?);
        proofs::matching(before, &after)
    } else {
        candidates.placed(&ids, &initial)
    };
    for (name, count, recipe) in proofs {
        out.set_item(name, (count, codes(rows.py(), &recipe)?))?;
    }
    Ok(out)
}

#[pyclass(module = "_ums_native", frozen)]
struct VisionRegistry(Registry);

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

type Program<'py> = (
    String,
    String,
    Vec<Entry>,
    Bound<'py, PyDict>,
    Vec<String>,
    Vec<&'static str>,
    Vec<&'static str>,
);

#[pymethods]
impl VisionRegistry {
    fn __bool__(&self) -> bool {
        !self.0.fields.is_empty()
    }

    fn generate<'py>(
        &self,
        namespace: &str,
        other: &str,
        options: (bool, bool, bool),
        mixed: Mixed,
        named: &Bound<'py, PyDict>,
        placed: &Bound<'py, PyDict>,
    ) -> PyResult<Option<Program<'py>>> {
        let (table, timed, playable) = options;
        let ctx = Context {
            namespace,
            other,
            table,
            timed,
            playable,
        };
        let counts = named
            .iter()
            .map(|(k, v)| Ok((k.extract()?, v.len()?)))
            .collect::<PyResult<_>>()?;
        let fixed: Vec<Proof> = placed
            .iter()
            .map(|(k, v)| {
                Ok((
                    k.extract()?,
                    v.get_item(0)?.extract()?,
                    rule(&v.get_item(1)?)?,
                ))
            })
            .collect::<PyResult<_>>()?;
        let Some(p) = self
            .0
            .generate(&ctx, &counts, &fixed, &mixed)
            .map_err(PyValueError::new_err)?
        else {
            return Ok(None);
        };
        let recipes = PyDict::new(placed.py());
        for (path, _, _) in &p.entries {
            if let Some(value) = p.recipes.get(path) {
                recipes.set_item(path, codes(placed.py(), value)?)?;
            }
        }
        Ok(Some((
            p.header, p.state, p.entries, recipes, p.owners, p.capture, p.restore,
        )))
    }
}

#[pyfunction]
fn vision_fixed<'py>(
    rows: &Bound<'py, PyAny>,
    query: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(rows.py());
    let fields = fields(rows)?;
    let names = fixed::candidates(&fields);
    if names.is_empty() {
        return Ok(out);
    }
    let keys = serde_json::to_string(&names).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let sites = query.call1((keys,))?.extract::<String>()?;
    let result: Vec<fixed::Factory> =
        serde_json::from_str(&sites).map_err(|e| PyValueError::new_err(e.to_string()))?;
    for (field, recipe) in fixed::resolve(&fields, &result) {
        out.set_item(field, recipe)?;
    }
    Ok(out)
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

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("VISION_HOOKS", hooks::HOOKS.to_vec())?;
    module.add_class::<VisionRegistry>()?;
    module.add_function(wrap_pyfunction!(vision_include, module)?)?;
    module.add_function(wrap_pyfunction!(vision_span, module)?)?;
    module.add_function(wrap_pyfunction!(vision_prototypes, module)?)?;
    module.add_function(wrap_pyfunction!(vision_fixed, module)?)?;
    module.add_function(wrap_pyfunction!(fixed_vision_workers, module)?)?;
    module.add_function(wrap_pyfunction!(camera_bounds, module)?)?;
    module.add_function(wrap_pyfunction!(vision_registry, module)?)?;
    module.add_function(wrap_pyfunction!(vision_sources, module)?)?;
    module.add_function(wrap_pyfunction!(vision_codec, module)?)?;
    module.add_function(wrap_pyfunction!(vision_describe, module)?)?;
    module.add_function(wrap_pyfunction!(vision_observe, module)?)?;
    module.add_function(wrap_pyfunction!(vision_release, module)?)?;
    Ok(())
}
