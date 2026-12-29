//! Adapt ordered Rust registry results to existing emitter objects without
//! converting the original dimensions, placement operands or identity tuples.
use super::values::strings;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyList},
};
use std::collections::HashMap;
use ums_galaxy::inventory::{
    policy::Field,
    projection::{Identity, Notice, Pairs, Projection},
    regions,
    selection::{Facts, Route, Selected},
    startup::Callbacks,
};

fn mapping(py: Python<'_>, pairs: Pairs) -> PyResult<Bound<'_, PyDict>> {
    let result = PyDict::new(py);
    for (name, value) in pairs {
        result.set_item(name, value)?;
    }
    Ok(result)
}

pub(super) struct Host<'a, 'py> {
    pub decl: &'a Bound<'py, PyAny>,
    pub regions: &'a Bound<'py, PyAny>,
    pub ui: &'a Bound<'py, PyAny>,
    pub events: &'a Bound<'py, PyAny>,
    pub inputs: &'a Bound<'py, PyAny>,
    pub report: &'a Bound<'py, PyList>,
}

impl<'py> Host<'_, 'py> {
    pub fn project(
        &self,
        fields: &[Field],
        mut selected: Vec<Selected>,
        facts: &Facts,
    ) -> PyResult<Bound<'py, PyDict>> {
        let scripts = self.decl.getattr("scripts")?;
        let aliases = scripts.getattr("static_refs")?;
        let mut ids = HashMap::new();
        for path in &facts.handles.areas {
            ids.insert(path.clone(), strings(&aliases.get_item(path)?)?);
        }

        // Only the source editor can attest that all required sites really
        // were rewritten. Keep the original fallback on a failed probe.
        for (field, decision) in fields.iter().zip(&mut selected) {
            if let Some(Route::Region(plan)) = &mut decision.route {
                if plan.probe {
                    let notes = PyList::empty(scripts.py());
                    let recipe = self
                        .regions
                        .call_method1("probe", (&field.path, self.decl, &notes))?;
                    if !recipe.is_none() {
                        let mut replacement = regions::rectangle(
                            &field.path,
                            &strings(&recipe.get_item(0)?)?,
                            &recipe.get_item(1)?.extract::<Vec<String>>()?,
                        );
                        let mut diagnostics: Vec<String> = notes.extract()?;
                        diagnostics.append(&mut replacement.notes);
                        replacement.notes = diagnostics;
                        *plan = replacement;
                    }
                }
            }
        }
        let output = Projection::build(fields, selected, &facts.events, &ids)
            .map_err(PyValueError::new_err)?;
        let callbacks = facts
            .events
            .callbacks(&output.fixed, &facts.widgets.include_names);
        self.export(fields, output, callbacks, &scripts)
    }

    fn export(
        &self,
        fields: &[Field],
        out: Projection,
        callbacks: Callbacks,
        scripts: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let py = scripts.py();
        let data = PyDict::new(py);
        let rows = PyList::empty(py);
        for (index, kind) in out.rows {
            rows.append((
                &fields[index].path,
                kind,
                self.inputs.get_item(index)?.get_item(2)?,
            ))?;
        }
        data.set_item("rows", rows)?;
        let mut dispatch = HashMap::new();
        for (index, offset) in out.dispatch {
            dispatch.insert(index, self.report.len() + offset);
        }
        data.set_item("dispatch_candidates", dispatch)?;
        for note in out.notices {
            match note {
                Notice::Text(text) => self.report.append(text)?,
                Notice::Builder(path) => self
                    .report
                    .append(self.ui.call_method1("window", (path, false))?)?,
                Notice::Isolated(path) => self
                    .report
                    .append(self.ui.call_method1("window", (path, true))?)?,
                Notice::Registered(path, kind) => self
                    .report
                    .append(self.ui.call_method1("registered", (path, kind))?)?,
            }
        }
        let bindings = PyDict::new(py);
        for identity in out.identities {
            match identity {
                Identity::Map(kind) => {
                    bindings.set_item(&kind, scripts.getattr("identities")?.get_item(&kind)?)?
                }
                Identity::Region => bindings.set_item("region", scripts.getattr("region_ids")?)?,
            }
        }
        data.set_item("bindings", bindings)?;
        let arguments = PyDict::new(py);
        for path in out.arguments {
            arguments.set_item(
                &path,
                self.regions
                    .getattr("sources")?
                    .get_item(&path)?
                    .get_item(1)?,
            )?;
        }
        data.set_item("region_args", arguments)?;
        data.set_item("startup_callbacks", callbacks.ui)?;
        for (key, pairs) in [
            ("initializers", callbacks.initializers),
            ("dispatchable", callbacks.dispatchable),
            ("derived", out.derived),
            ("fixed_triggers", out.fixed),
            ("immediate", out.immediate),
            ("managed_triggers", out.factories),
            ("isolated", out.isolated),
            ("live_fields", out.live),
            ("dormant", out.dormant),
            ("geometries", out.geometries),
        ] {
            data.set_item(key, mapping(py, pairs)?)?;
        }
        for (key, paths) in [
            ("absent", out.absent),
            ("tick_triggers", out.ticks),
            ("empty_controls", out.empty),
            ("observed", out.observed),
            ("grids", out.grids),
            ("placed_fields", out.placed),
            ("dynamic_regions", out.dynamic),
        ] {
            data.set_item(key, paths)?;
        }
        for path in out.listeners {
            let item = self
                .events
                .getattr("persistent")?
                .get_item(path)?
                .get_item(3)?;
            for tuple in item.try_iter()? {
                scripts.getattr("required_listeners")?.call_method1(
                    "append",
                    (pyo3::types::PyTuple::new(
                        py,
                        tuple?.try_iter()?.collect::<PyResult<Vec<_>>>()?,
                    )?,),
                )?;
            }
        }
        Ok(data)
    }
}
