//! Decode Recovery records once per editable include. Keep authored panel
//! arguments in the host until their full ownership proof succeeds.
use super::live_owners::names;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyList, PyTuple},
};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    inventory::widget_sites::{
        self as sites, panels, rewrite::Rewrite, Assignments, Claims, Sites, State, Syntax,
    },
    transfer::{Names, Routes},
};

fn records<'py>(data: &Bound<'py, PyAny>, key: &str) -> PyResult<Bound<'py, PyAny>> {
    data.call_method1("get", (key, PyTuple::empty(data.py())))
}
fn rows<T: for<'a> FromPyObject<'a>>(data: &Bound<'_, PyAny>, key: &str) -> PyResult<Vec<T>> {
    records(data, key)?
        .try_iter()?
        .map(|row| {
            let row = row?;
            let result = if let Ok(list) = row.downcast::<PyList>() {
                list.to_tuple().extract::<T>()
            } else {
                row.extract::<T>()
            };
            result.map_err(|e| PyValueError::new_err(format!("Invalid {key} record: {e}")))
        })
        .collect()
}
fn syntax(tree: &Bound<'_, PyAny>) -> PyResult<Syntax> {
    let facts = tree.get_item("widgets")?;
    let mut syntax = Syntax {
        registrations: rows(&facts, "registrations")?,
        direct: rows(&facts, "directWidgets")?,
        owners: rows(&facts, "widgetOwners")?,
        invalid: names(&records(&facts, "invalidWrites")?)?,
        whole: names(&records(tree, "wholeRecords")?)?,
        factories: rows(&facts, "factorySites")?,
        literals: rows(&facts, "literalSlots")?,
        axes: rows(&facts, "assignmentAxes")?,
        slots: rows(&facts, "claimSlots")?,
        borrowed_only: names(&records(&facts, "borrowedOnly")?)?,
        ..Default::default()
    };
    for row in records(&facts, "borrowedControls")?.try_iter()? {
        let row = row?;
        let local = row.get_item(0)?;
        syntax.borrowed.push((
            (local.get_item(0)?.extract()?, local.get_item(1)?.extract()?),
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
        ));
    }
    for call in tree.get_item("calls")?.try_iter()? {
        let call = call?;
        let pos = call.get_item(0)?.extract()?;
        syntax.ends.insert(pos, call.get_item(1)?.extract()?);
        if !call.get_item(4)?.is_truthy()? {
            let name: String = call.get_item(3)?.extract()?;
            if matches!(
                name.as_str(),
                "DialogLastCreated" | "DialogControlLastCreated"
            ) {
                syntax.getters.insert(pos, name);
            }
        }
    }
    if !syntax.factories.is_empty() {
        for value in tree.get_item("state")?.get_item("globals")?.try_iter()? {
            let value = value?;
            if value.get_item(1)?.eq("int")? && !value.get_item(2)?.is_truthy()? {
                syntax.globals.insert(value.get_item(0)?.extract()?);
            }
        }
    }
    Ok(syntax)
}
fn input(facts: &Bound<'_, PyAny>) -> PyResult<panels::Input> {
    let mut input = panels::Input {
        sites: rows(facts, "panelSites")?,
        roots: rows(facts, "panelRoots")?,
        ..Default::default()
    };
    if input.sites.is_empty() {
        return Ok(input);
    }
    for key in ["unknownRetirement", "opaqueRetirement", "all"] {
        if facts.call_method1("get", (key,))?.is_truthy()? {
            return Ok(input);
        }
    }
    for row in records(facts, "panelShells")?.try_iter()? {
        let row = row?;
        input.shells.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
            row.get_item(3)?.extract()?,
        ));
    }
    if !input.shells.is_empty() {
        for row in records(facts, "windowEffects")?.try_iter()? {
            let row = row?;
            input.effects.push((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                names(&row.get_item(2)?)?,
                names(&row.get_item(3)?)?,
                row.get_item(4)?.is_truthy()?,
            ));
        }
        for plan in records(facts, "panelRows")?.try_iter()? {
            input.rows.push(
                plan?
                    .try_iter()?
                    .map(|r| r?.get_item(0)?.extract())
                    .collect::<PyResult<_>>()?,
            );
        }
    }
    Ok(input)
}
fn publish(
    data: panels::Panels,
    facts: &Bound<'_, PyAny>,
    state: &Bound<'_, PyAny>,
) -> PyResult<()> {
    state
        .getattr("panel_templates")?
        .call_method1("update", (data.templates,))?;
    state
        .getattr("panel_roots")?
        .call_method1("update", (data.roots,))?;
    for (host, (index, cell)) in data.shells {
        let row = facts.get_item("panelShells")?.get_item(index)?;
        state.getattr("panel_shells")?.set_item(
            host,
            (
                row.get_item(0)?,
                cell,
                row.get_item(4)?,
                row.get_item(5)?,
                row.get_item(6)?,
            ),
        )?;
    }
    for (host, (index, waits)) in data.plans {
        let row = facts.get_item("panelRows")?.get_item(index)?;
        state
            .getattr("panel_rows")?
            .set_item(host, (row, waits.into_iter().collect::<Vec<_>>()))?;
    }
    Ok(())
}
fn state(obj: &Bound<'_, PyAny>) -> PyResult<State> {
    Ok(State {
        observed: obj.getattr("observed_widgets")?.extract()?,
        guarded: obj.getattr("guarded_widgets")?.extract()?,
        recipes: super::names(obj, "widget_recipes")?,
        scalars: super::names(obj, "scalar_widgets")?,
        borrowed: super::names(obj, "borrowed_controls")?,
        claimed: super::names(obj, "direct_claims")?,
        locals: obj.getattr("control_locals")?.extract()?,
        cells: super::names(obj, "observed_cells")?,
    })
}
#[pyfunction]
fn widget_address(name: &str, kind: &str, axes: Vec<String>) -> String {
    sites::address(name, kind, &axes)
}
#[pyclass(module = "_ums_native", frozen)]
struct WidgetSites(Syntax);

type Initial = (Sites, HashSet<usize>, Names, Routes);
#[pymethods]
impl WidgetSites {
    #[new]
    fn new(tree: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(syntax(tree)?))
    }
    fn stamps(&self, fields: &Bound<'_, PyAny>, indexed: &Bound<'_, PyAny>) -> PyResult<Claims> {
        self.0
            .stamps(&names(fields)?, &names(indexed)?)
            .map_err(PyValueError::new_err)
    }
    fn observe(&self, obj: &Bound<'_, PyAny>) -> PyResult<Initial> {
        let obs = self.0.observe(&obj.getattr("guarded_widgets")?.extract()?);
        obj.getattr("observed_widgets")?
            .call_method1("update", (obs.fields,))?;
        Ok((obs.sites, obs.factories, obs.direct, obs.available))
    }
    fn preview(&self, obj: &Bound<'_, PyAny>, others: Vec<String>) -> PyResult<Names> {
        Ok(self
            .0
            .borrow(&mut state(obj)?, &others, &mut Claims::new(), true))
    }
    fn instrument(
        &self,
        source: &str,
        path: &str,
        facts: &Bound<'_, PyAny>,
        obj: &Bound<'_, PyAny>,
        others: Vec<String>,
        edits: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        let mut data = state(obj)?;
        let scalar = obj.getattr("scalar_widgets")?;
        let mut indexed = HashMap::new();
        let mut required = Names::new();
        for field in &data.scalars {
            let row = scalar.get_item(field)?;
            let body = row.get_item(1)?;
            if body.is_instance_of::<pyo3::types::PyDict>() {
                indexed.insert(field.clone(), names(&body)?);
            }
            required.extend(names(&row.get_item(2)?)?);
        }
        let mut claims = self
            .0
            .stamps(&data.scalars, &indexed.keys().cloned().collect())
            .map_err(PyValueError::new_err)?;
        let (cells, notes) = self
            .0
            .cells(&indexed, &data, &claims)
            .map_err(PyValueError::new_err)?;
        data.cells.extend(cells);
        self.0.borrow(&mut data, &others, &mut claims, false);
        for name in required {
            if self.0.borrowed_only.contains(&name) && !data.borrowed.contains(&name) {
                return Err(PyValueError::new_err(format!(
                    "Missing worker binding for reconstructed array {name}"
                )));
            }
        }
        let mut out = self.0.assign(
            &mut data,
            &others,
            Assignments {
                claims,
                sites: edits.get_item("sites")?.extract()?,
                ..Default::default()
            },
        );
        let panels = input(facts)?.bind(&self.0, &data, &mut out, &others);
        let added = std::mem::take(&mut out.added);
        let isolated = std::mem::take(&mut out.isolated);
        let counts = std::mem::take(&mut out.counts);
        let patch = Rewrite {
            edits: edits.get_item("insertions")?.extract()?,
            assignments: out,
            calls: edits.get_item("calls")?.extract()?,
            constructors: edits.get_item("constructors")?.extract()?,
            factories: edits.get_item("factories")?.extract()?,
            suffixes: edits.get_item("suffixes")?.extract()?,
            delayed: rows(facts, "delayedParents")?,
            scalars: data.scalars,
        };
        let (result, warnings) = patch
            .render(&self.0, source, path)
            .map_err(PyValueError::new_err)?;
        // Publish the ownership proof only after every source edit validated.
        publish(panels, facts, obj)?;
        obj.getattr("observed_cells")?
            .call_method1("update", (data.cells,))?;
        obj.getattr("warnings")?.call_method1("extend", (notes,))?;
        obj.getattr("warnings")?
            .call_method1("extend", (warnings,))?;
        obj.getattr("borrowed_controls")?
            .call_method1("update", (data.borrowed,))?;
        obj.getattr("control_locals")?
            .call_method1("update", (data.locals,))?;
        obj.getattr("branch_claims")?
            .call_method1("update", (counts,))?;
        obj.getattr("direct_claims")?
            .call_method1("update", (added,))?;
        for name in isolated {
            obj.getattr("observed_widgets")?.set_item(name, "Control")?;
        }
        Ok(result)
    }
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<WidgetSites>()?;
    module.add_function(wrap_pyfunction!(widget_address, module)?)?;
    Ok(())
}
