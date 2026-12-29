//! Decode Recovery records once per editable include. Keep authored panel
//! arguments in the host until their full ownership proof succeeds.
use super::live_owners::names;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyList, PyTuple},
};
use std::collections::{HashMap, HashSet};
use ums_galaxy::{
    inventory::widget_sites::{
        self as sites, diagnostics, panels, projection, rewrite::Rewrite, slots, Assignments,
        Claims, Sites, State, Syntax,
    },
    transfer::{Names, Routes},
};

pub(super) fn records<'py>(data: &Bound<'py, PyAny>, key: &str) -> PyResult<Bound<'py, PyAny>> {
    data.call_method1("get", (key, PyTuple::empty(data.py())))
}
pub(super) fn rows<T: for<'a> FromPyObject<'a>>(
    data: &Bound<'_, PyAny>,
    key: &str,
) -> PyResult<Vec<T>> {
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
pub(super) fn syntax(tree: &Bound<'_, PyAny>) -> PyResult<Syntax> {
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
fn helper_diagnostics(
    path: &str,
    source: &str,
    facts: &Bound<'_, PyAny>,
    captured: HashSet<sites::Publication>,
) -> PyResult<String> {
    diagnostics::Diagnostics {
        anonymous: rows(facts, "unboundChildren")?,
        helpers: rows(facts, "helperControls")?,
        placements: rows(facts, "placements")?,
    }
    .render(path, source, &captured)
    .map_err(PyValueError::new_err)
}
#[pyfunction]
fn suspended_dialogs(
    tree: &Bound<'_, PyAny>,
    source: &str,
    filename: &str,
) -> PyResult<Vec<String>> {
    if tree.get_item("errors")?.is_truthy()? {
        return Ok(vec![]);
    }
    let facts = tree.call_method1("get", ("widgets",))?;
    if facts.is_none() || !records(&facts, "localRetirements")?.is_truthy()? {
        return Ok(vec![]);
    }
    let mut audit = diagnostics::Suspended {
        owners: rows(&facts, "widgetOwners")?,
        aliases: rows::<(usize, String)>(&facts, "dialogAliases")?
            .into_iter()
            .collect(),
        retirements: rows(&facts, "widgetRetirements")?,
        locals: rows(&facts, "localRetirements")?,
        ..Default::default()
    };
    let functions = tree.get_item("functions")?;
    for call in tree.get_item("calls")?.try_iter()? {
        let call = call?;
        if call.get_item(3)?.eq("Wait")? {
            let index = call.get_item(2)?.extract::<i64>()?;
            if index >= 0 && (index as usize) < functions.len()? {
                let name = functions.get_item(index)?.get_item(2)?.extract()?;
                audit
                    .waits
                    .entry(name)
                    .or_default()
                    .push(call.get_item(0)?.extract()?);
            }
        }
    }
    audit
        .render(source, filename)
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn delayed_siblings(
    tree: &Bound<'_, PyAny>,
    delayed: &Bound<'_, PyDict>,
    fields: &Bound<'_, PyAny>,
) -> PyResult<Vec<Vec<String>>> {
    let mut targets = HashMap::new();
    for (name, row) in delayed.iter() {
        if fields.contains(&name)? {
            let owner = row.get_item(0)?.extract::<String>()?;
            for target in names(&row.get_item(1)?)? {
                targets.insert(target, owner.clone());
            }
        }
    }
    if targets.is_empty() {
        return Ok(vec![]);
    }
    Ok(diagnostics::siblings(
        rows(tree, "functions")?,
        rows(&tree.get_item("widgets")?, "delayedChildren")?,
        &targets,
    ))
}
fn anonymous_plans(facts: &Bound<'_, PyAny>) -> PyResult<slots::Candidates> {
    let mut candidates = slots::Candidates {
        recipes: rows(facts, "recipes")?,
        unbound: rows::<diagnostics::Site>(facts, "unboundChildren")?
            .into_iter()
            .map(|r| r.0)
            .collect(),
        ..Default::default()
    };
    for row in records(facts, "anonymousPlans")?.try_iter()? {
        let row = row?;
        let mut sites = vec![];
        for child in row.get_item(4)?.try_iter()? {
            let child = child?;
            let proof = if child.len()? > 6 && child.get_item(6)?.is_instance_of::<PyList>() {
                Some(child.get_item(6)?.extract()?)
            } else {
                None
            };
            sites.push(slots::Child {
                creator: child.get_item(0)?.extract()?,
                args: child.get_item(1)?.extract()?,
                start: child.get_item(2)?.extract()?,
                end: child.get_item(3)?.extract()?,
                stop: child.get_item(4)?.extract()?,
                mode: child.get_item(5)?.extract()?,
                proof,
            });
        }
        let mut transfers = vec![];
        for pair in row.get_item(5)?.try_iter()? {
            let pair = pair?;
            transfers.push((pair.get_item(0)?.extract()?, pair.get_item(1)?.extract()?));
        }
        candidates.families.push(slots::Family {
            owner: row.get_item(0)?.extract()?,
            index: row.get_item(1)?.extract()?,
            decl: row.get_item(2)?.extract()?,
            size: row.get_item(3)?.extract()?,
            sites,
            transfers,
            private: row.get_item(6)?.extract()?,
        });
    }
    Ok(candidates)
}

type FamilyProjection<'py> = (Bound<'py, PyDict>, Bound<'py, PyList>, bool);

#[pyfunction]
fn indexed_families<'py>(
    fields: &Bound<'py, PyList>,
    observed: Names,
    obj: &Bound<'py, PyAny>,
    report: &Bound<'py, PyList>,
) -> PyResult<FamilyProjection<'py>> {
    let py = obj.py();
    let rebuild = PyDict::new(py);
    let manifest = PyList::empty(py);
    let source = obj.getattr("widget_recipes")?.downcast_into::<PyDict>()?;
    if source.is_empty() {
        return Ok((rebuild, manifest, false));
    }
    let mut recipes = vec![];
    for (key, value) in source.iter() {
        let ctor = value.get_item(1)?;
        recipes.push(projection::Recipe {
            key: key.extract()?,
            parent: value.get_item(0)?.extract()?,
            creator: ctor.get_item(0)?.extract()?,
            args: ctor.get_item(1)?.extract()?,
            offset: ctor.get_item(2)?.extract()?,
        });
    }
    // Intern equal layouts. Legacy verification uses integer extents and
    // real plans use named axes. Keep their exact equality semantics.
    let mut layouts: Vec<Bound<'py, PyAny>> = vec![];
    let mut selected = vec![];
    for row in fields.iter() {
        let path: String = row.get_item(0)?.extract()?;
        if !observed.contains(&path) {
            continue;
        }
        let axes = row.get_item(2)?;
        let mut layout = 0;
        while layout < layouts.len() && !layouts[layout].eq(&axes)? {
            layout += 1;
        }
        if layout == layouts.len() {
            layouts.push(axes);
        }
        selected.push(projection::Field {
            path,
            kind: row.get_item(1)?.extract()?,
            layout,
        });
    }
    let compiled = projection::Projection::build(
        &selected,
        &recipes,
        &obj.getattr("anonymous_widgets")?.extract()?,
    );
    for note in compiled.diagnostics {
        report.append(note)?;
    }
    for binding in &compiled.bindings {
        let r = &recipes[binding.recipe];
        rebuild.set_item(
            &binding.path,
            (
                &binding.parent,
                (&r.creator, PyTuple::new(py, &r.args)?, r.offset),
            ),
        )?;
    }
    for i in compiled.order {
        let binding = &compiled.bindings[i];
        let r = &recipes[binding.recipe];
        manifest.append((
            &binding.path,
            &binding.parent,
            &r.creator,
            PyTuple::new(py, &r.args)?,
        ))?;
    }
    Ok((rebuild, manifest, compiled.artwork))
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
    fn observe(&self, obj: &Bound<'_, PyAny>) -> PyResult<Initial> {
        let obs = self.0.observe(&obj.getattr("guarded_widgets")?.extract()?);
        obj.getattr("observed_widgets")?
            .call_method1("update", (obs.fields,))?;
        Ok((obs.sites, obs.factories, obs.direct, obs.available))
    }
    fn slots(
        &self,
        facts: &Bound<'_, PyAny>,
        obj: &Bound<'_, PyAny>,
        source: &str,
        others: Vec<String>,
        direct: Names,
    ) -> PyResult<(Sites, Sites)> {
        let observed = obj.getattr("observed_widgets")?;
        let plan = anonymous_plans(facts)?
            .plan(&self.0, source, &others, &direct, &names(&observed)?)
            .map_err(PyValueError::new_err)?;
        let recipes = PyDict::new(obj.py());
        for (field, parent, args, _, end, factory) in plan.recipes {
            recipes.set_item(
                field,
                (parent, (factory, PyTuple::new(obj.py(), args)?, end)),
            )?;
        }
        obj.setattr("widget_recipes", recipes)?;
        for (field, _) in &plan.anonymous {
            observed.set_item(field, "Control")?;
        }
        obj.getattr("anonymous_widgets")?
            .call_method1("update", (plan.anonymous,))?;
        obj.getattr("private_images")?
            .call_method1("update", (plan.images,))?;
        obj.getattr("registered_effects")?
            .call_method1("update", (plan.effects,))?;
        let locals = obj.getattr("control_locals")?;
        for (callback, local) in plan.transfers {
            locals
                .call_method1(
                    "setdefault",
                    (callback, pyo3::types::PySet::empty(obj.py())?),
                )?
                .call_method1("add", (local,))?;
        }
        Ok((plan.edits, plan.suffixes))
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
        for name in isolated.into_values() {
            obj.getattr("observed_widgets")?.set_item(name, "Control")?;
        }
        Ok(result)
    }
}
#[pyfunction]
fn pending_slots(
    source: &str,
    facts: &Bound<'_, PyAny>,
    report: Vec<String>,
) -> PyResult<Vec<String>> {
    diagnostics::pending_slots(source, rows(facts, "pendingControlSlots")?, &report)
        .map_err(PyValueError::new_err)
}

type Handles = (
    HashMap<String, (String, String)>,
    Names,
    HashMap<String, Vec<String>>,
    Routes,
);

#[pyfunction]
fn dormant_handles(
    tree: &Bound<'_, PyAny>,
    includes: Names,
    others: Vec<String>,
) -> PyResult<Handles> {
    let facts = tree.get_item("widgets")?;
    let mut globals = Names::new();
    for row in tree.get_item("state")?.get_item("globals")?.try_iter()? {
        let row = row?;
        if row.get_item(1)?.eq("trigger")? {
            globals.insert(row.get_item(0)?.extract()?);
        }
    }
    let input = sites::lifetime::Candidates {
        dormant: rows(&facts, "dormant")?,
        unused: names(&records(&facts, "unusedActions")?)?,
        globals,
        readers: rows(&facts, "sentinelReads")?,
        vacant: rows(&facts, "vacant")?,
    };
    let out = input.classify(&includes, &others);
    Ok((out.dormant, out.unused, out.readers, out.vacant))
}
#[pyfunction]
fn private_vacant(facts: &Bound<'_, PyAny>, others: Vec<String>) -> PyResult<Routes> {
    Ok(sites::lifetime::private_vacant(
        rows(facts, "vacant")?,
        &others,
    ))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(dormant_handles, module)?)?;
    module.add_function(wrap_pyfunction!(pending_slots, module)?)?;
    module.add_function(wrap_pyfunction!(private_vacant, module)?)?;
    module.add_class::<WidgetSites>()?;
    module.add_function(wrap_pyfunction!(indexed_families, module)?)?;
    module.add_function(wrap_pyfunction!(delayed_siblings, module)?)?;
    module.add_function(wrap_pyfunction!(suspended_dialogs, module)?)?;
    module.add_function(wrap_pyfunction!(helper_diagnostics, module)?)?;

    Ok(())
}
