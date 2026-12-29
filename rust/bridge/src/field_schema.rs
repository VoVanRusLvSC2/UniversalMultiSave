//! Boundary conversion for the remaining emitters. No Python objects are
//! retained by a schema. The core decides section order and normalization.
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBool, PyDict, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple},
};
use ums_galaxy::field_schema::{Events, Handles, Roots, Schema, Value};

use ums_galaxy::transfer::Names;
type WidgetOutput = (Names, Names, Names, Vec<&'static str>);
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
    #[allow(clippy::too_many_arguments)]
    fn widgets(
        &mut self,
        scripts: Obj,
        expanded: bool,
        rebuild: &Bound<'_, PyDict>,
        scalar: &Bound<'_, PyDict>,
        loops: &Bound<'_, PyDict>,
        staged: &Bound<'_, PyDict>,
        needs_artwork: bool,
        grids: bool,
        empty: bool,
        external: bool,
        passive: Obj,
        transparent: Obj,
        regions: Obj,
        players: Obj,
    ) -> PyResult<WidgetOutput> {
        use ums_galaxy::transfer::modules::widgets::{Inputs, Widgets};
        let mut data = Widgets {
            grids,
            empty,
            external,
            needs_artwork,
            ..Default::default()
        };
        let private = scripts.getattr("private_images")?;
        for (path, recipe) in rebuild.iter() {
            if private.contains(&path)? {
                data.images.insert(path.extract()?);
            }
            data.indexed.push((
                path.extract()?,
                recipe.get_item(0)?.is_truthy()?,
                recipe.get_item(1)?.get_item(1)?.extract()?,
            ));
        }
        for (path, recipe) in scalar.iter() {
            data.scalars
                .push((path.extract()?, recipe.get_item(0)?.is_truthy()?));
        }
        let payloads = scripts
            .getattr("loop_payloads")?
            .downcast_into::<PyDict>()?;
        for (path, _) in loops.iter() {
            let marker = payloads.get_item(&path)?.map(|v| v.extract()).transpose()?;
            data.loops.push((path.extract()?, marker));
        }
        for (path, recipe) in staged.iter() {
            if recipe.get_item(6)?.is_truthy()? {
                data.moving.insert(path.extract()?);
            }
        }
        let named = attr(scripts, "named_inputs")?;
        let inputs = Inputs {
            region_ids: if named.present() {
                attr(scripts, "region_ids")?
            } else {
                Value::Null
            },
            named,
            ages: if expanded {
                attr(scripts, "clock_ages")?
            } else {
                Value::Null
            },
            markers: attr(scripts, "marker_clocks")?,
            units: attr(scripts, "unit_inputs")?,
            keys: attr(scripts, "key_inputs")?,
            circles: attr(scripts, "circle_events")?,
            regions: value(regions)?,
            players: value(players)?,
            passive: value(passive)?,
            transparent: value(transparent)?,
        };
        let out = data
            .install(&mut self.0, inputs)
            .map_err(PyValueError::new_err)?;
        Ok((out.owners, out.moving, out.images, out.lines))
    }

    #[pyo3(signature=(tag,*args))]
    fn record(&mut self, tag: &str, args: &Bound<'_, PyTuple>) -> PyResult<()> {
        let entries = args
            .iter()
            .map(|arg| value(&arg))
            .collect::<PyResult<Vec<_>>>()?;
        self.0.add(tag, &entries);
        Ok(())
    }

    fn entries(&mut self, tag: &str, items: Obj) -> PyResult<()> {
        // Unlike optional groups, an explicit empty section is meaningful.
        let sorted = value(items)?.sorted().map_err(PyValueError::new_err)?;
        self.0.add(tag, &[Value::List(sorted)]);
        Ok(())
    }
}

#[pyfunction]
fn field_signature(plan: PyRef<'_, FieldSchema>, rows: &Bound<'_, PyList>) -> PyResult<String> {
    let mut schema = Schema::start(value(rows)?, plan.1.clone()).map_err(PyValueError::new_err)?;
    schema.append(&plan.0);
    Ok(schema.key())
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<FieldSchema>()?;
    module.add_function(wrap_pyfunction!(field_signature, module)?)?;
    Ok(())
}
