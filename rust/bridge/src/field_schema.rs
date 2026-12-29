//! Boundary conversion for the remaining emitters. No Python objects are
//! retained by a schema. The core decides section order and normalization.
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBool, PyDict, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple},
};
use ums_galaxy::field_schema::{Events, Handles, Roots, Schema, Value};

type Obj<'a, 'py> = &'a Bound<'py, PyAny>;
fn value(x: Obj) -> PyResult<Value> {
    convert(x, 0)
}

fn convert(x: Obj, depth: usize) -> PyResult<Value> {
    if depth > 128 {
        return Err(PyValueError::new_err("Cyclic or over-deep field signature"));
    }
    if x.is_none() {
        return Ok(Value::Null);
    }
    if x.is_instance_of::<PyString>() {
        return Ok(Value::Text(x.extract()?));
    }
    if x.is_instance_of::<PyBool>() {
        return Ok(Value::Bool(x.extract()?));
    }
    if x.is_instance_of::<PyInt>() {
        return Ok(Value::Integer(x.extract()?));
    }
    let seq = || {
        x.try_iter()?
            .map(|e| convert(&e?, depth + 1))
            .collect::<PyResult<Vec<_>>>()
    };
    if x.is_exact_instance_of::<PyTuple>() {
        return Ok(Value::Tuple(seq()?));
    }
    if x.is_instance_of::<PyList>() {
        return Ok(Value::List(seq()?));
    }
    if let Ok(items) = x.downcast::<PyDict>() {
        return Ok(Value::Map(
            items
                .iter()
                .map(|(k, v)| Ok((convert(&k, depth + 1)?, convert(&v, depth + 1)?)))
                .collect::<PyResult<_>>()?,
        ));
    }
    if depth == 0 && (x.is_instance_of::<PySet>() || x.is_instance_of::<PyFrozenSet>()) {
        // Top-level sets occur only in sections ordered by the core.
        let mut elements = seq()?;
        elements.sort();
        return Ok(Value::List(elements));
    }
    let kind = x.get_type().name()?.to_str()?.to_owned();
    let mut fields = Vec::new();
    if x.is_instance_of::<PyTuple>() && x.hasattr("_fields")? {
        for name in x.getattr("_fields")?.extract::<Vec<String>>()? {
            fields.push((
                name.clone(),
                convert(&x.getattr(name.as_str())?, depth + 1)?,
            ));
        }
    } else if let Ok(spec) = x.getattr("__dataclass_fields__") {
        // Computed caches and native helpers are deliberately repr=False.
        for (k, v) in spec.downcast::<PyDict>()?.iter() {
            if v.getattr("repr")?.is_truthy()? {
                let name = k.extract::<String>()?;
                fields.push((
                    name.clone(),
                    convert(&x.getattr(name.as_str())?, depth + 1)?,
                ));
            }
        }
    } else {
        return Err(PyValueError::new_err(format!(
            "Unsupported UMS12 schema value {kind}"
        )));
    }
    Ok(Value::Record(kind, fields))
}
fn attr(x: Obj, key: &str) -> PyResult<Value> {
    value(&x.getattr(key)?)
}

#[pyclass(module = "_ums_native")]
struct FieldSchema(Schema, Option<[Value; 3]>);

#[pymethods]
impl FieldSchema {
    #[new]
    fn new(expanded: bool, pins: Obj, owners: Obj, absent: Obj) -> PyResult<Self> {
        let bindings = if expanded {
            Some([value(pins)?, value(owners)?, value(absent)?])
        } else {
            None
        };
        Ok(Self(Schema::default(), bindings))
    }

    #[allow(clippy::too_many_arguments)]
    fn roots(
        &mut self,
        out: Obj,
        scripts: Obj,
        camera_sites: Obj,
        declarations: Obj,
        families: Obj,
        clicks: Obj,
        aliases: Obj,
        sparse: Obj,
        color_runs: bool,
    ) -> PyResult<()> {
        self.0
            .roots(Roots {
                empty_controls: attr(out, "empty_controls")?,
                camera_sites: value(camera_sites)?,
                declarations: value(declarations)?,
                families: value(families)?,
                immediate: attr(out, "immediate")?,
                managed: attr(out, "managed_triggers")?,
                clicks: value(clicks)?,
                aliases: value(aliases)?,
                sparse: value(sparse)?,
                color_runs,
                external: attr(scripts, "external_widgets")?,
                isolated: attr(out, "isolated")?,
                observed: attr(out, "observed")?,
            })
            .map_err(PyValueError::new_err)
    }

    #[allow(clippy::too_many_arguments)]
    fn handles(
        &mut self,
        out: Obj,
        scripts: Obj,
        cells: Obj,
        scalar: Obj,
        labels: Obj,
        family_plan: Obj,
        sound: bool,
        actor_table: bool,
        actor_paths: Obj,
    ) -> PyResult<()> {
        let geometries = out.getattr("geometries")?;
        let candidates = scripts.getattr("rectangle_candidates")?;
        let mut witnesses = std::collections::BTreeMap::new();
        for path in geometries.try_iter()? {
            let path = path?;
            if candidates.contains(&path)? {
                witnesses.insert(
                    path.extract()?,
                    value(&candidates.get_item(path)?.get_item(2)?)?,
                );
            }
        }
        self.0
            .handles(Handles {
                cells: value(cells)?,
                scalar: value(scalar)?,
                siblings: attr(scripts, "delayed_siblings")?,
                labels: value(labels)?,
                family_plan: (!family_plan.is_none())
                    .then(|| value(family_plan))
                    .transpose()?,
                derived: attr(out, "derived")?,
                geometries: value(&geometries)?,
                witnesses,
                literals: attr(scripts, "literal_handles")?,
                triggers: attr(scripts, "external_triggers")?,
                modes: attr(scripts, "session_modes")?,
                areas: attr(scripts, "area_aliases")?,
                refs: attr(scripts, "static_refs")?,
                bindings: attr(out, "bindings")?,
                sound,
                actor_table,
                actor_paths: (!actor_paths.is_none())
                    .then(|| value(actor_paths))
                    .transpose()?,
            })
            .map_err(PyValueError::new_err)
    }
    #[allow(clippy::too_many_arguments)]
    fn events(
        &mut self,
        out: Obj,
        scripts: Obj,
        expanded: bool,
        tables: Obj,
        units: Obj,
        clocks: Obj,
        motion: Obj,
        vision: bool,
        durations: bool,
        playable: bool,
        vision_table: bool,
        user: Obj,
        board: bool,
        boards: Obj,
        timer: Obj,
        routes: Obj,
    ) -> PyResult<()> {
        self.0
            .events(Events {
                tables: value(tables)?,
                units: value(units)?,
                clocks: value(clocks)?,
                batches: if expanded {
                    attr(scripts, "region_batches")?
                } else {
                    Value::Null
                },
                startup: if expanded {
                    attr(scripts, "startup_regions")?
                } else {
                    Value::Null
                },
                regions: attr(out, "region_args")?,
                placed: attr(out, "placed_fields")?,
                motion: value(motion)?,
                vision,
                durations,
                playable,
                vision_table,
                user: value(user)?,
                board,
                boards: value(boards)?,
                windows: attr(timer, "owned")?,
                checked: attr(timer, "checked")?,
                routes: value(routes)?,
            })
            .map_err(PyValueError::new_err)
    }
}

#[pyfunction]
fn field_signature(signature: Obj, rows: &Bound<'_, PyList>) -> PyResult<String> {
    // UI emitters migrate independently. Drain their existing tagged tails
    // iteratively, so maps with thousands of tags cannot overflow the stack.
    let mut head = signature.clone();
    let mut parts = Vec::new();
    while let Ok(row) = head.downcast::<PyTuple>() {
        if row.len() < 2 {
            return Err(PyValueError::new_err("Incomplete UMS12 section"));
        }
        let tag = row.get_item(1)?.extract::<String>()?;
        let args = row
            .iter()
            .skip(2)
            .map(|arg| value(&arg))
            .collect::<PyResult<Vec<_>>>()?;
        parts.push((tag, args));
        head = row.get_item(0)?;
    }
    let plan = head.extract::<PyRef<FieldSchema>>()?;
    let mut schema = Schema::start(value(rows)?, plan.1.clone()).map_err(PyValueError::new_err)?;
    schema.append(&plan.0);
    for (tag, values) in parts.into_iter().rev() {
        schema.add(&tag, &values);
    }
    Ok(schema.key())
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<FieldSchema>()?;
    module.add_function(wrap_pyfunction!(field_signature, module)?)?;
    Ok(())
}
