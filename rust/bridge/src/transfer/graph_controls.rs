//! Adapt the Recovery ownership table and the active graph. Return typed
//! changes for the caller's trial graph as well as for the final graph.
use super::{live_owners::names, subscriptions::rows, values::strings};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::collections::{HashMap, HashSet};
use ums_galaxy::transfer::{
    projection::{self, Effects, Graph, Sites},
    Names, Routes,
};

pub(super) fn read_effects(row: &Bound<'_, PyAny>, start: usize) -> PyResult<Effects> {
    Ok(Effects {
        makers: strings(&row.get_item(start)?)?,
        writes: strings(&row.get_item(start + 1)?)?,
        events: strings(&row.get_item(start + 2)?)?,
        escapes: strings(&row.get_item(start + 3)?)?,
        baseline: names(&row.get_item(start + 4)?)?,
    })
}
fn effects(row: &Bound<'_, PyAny>) -> PyResult<(String, Effects)> {
    Ok((row.get_item(0)?.extract()?, read_effects(row, 1)?))
}
fn locations(rows: &Bound<'_, PyAny>) -> PyResult<Vec<(usize, String)>> {
    rows.try_iter()?
        .map(|r| {
            let r = r?;
            Ok((r.get_item(0)?.extract()?, r.get_item(1)?.extract()?))
        })
        .collect()
}
fn selection_sites(facts: &Bound<'_, PyAny>) -> PyResult<Sites> {
    let mut result = Sites::default();
    for r in rows(facts, "widgetOwners")?.try_iter()? {
        result.owners.push(r?.get_item(0)?.extract()?);
    }
    for r in rows(facts, "selectionEffects")?.try_iter()? {
        let r = r?;
        result
            .selections
            .push((strings(&r.get_item(0)?)?, effects(&r.get_item(1)?)?));
    }
    Ok(result)
}
fn sites(facts: &Bound<'_, PyAny>) -> PyResult<Sites> {
    let mut result = Sites {
        named: locations(&rows(facts, "namedAnchors")?)?,
        relative: locations(&rows(facts, "relativeControls")?)?,
        checked: strings(&rows(facts, "checkedListeners")?)?,
        ..selection_sites(facts)?
    };
    for r in rows(facts, "controlEffects")?.try_iter()? {
        result.effects.push(effects(&r?)?);
    }
    Ok(result)
}
fn aliases(values: &Bound<'_, PyDict>) -> PyResult<Vec<(String, String)>> {
    values
        .iter()
        .map(|(key, value)| Ok((key.extract()?, value.extract()?)))
        .collect()
}
type SelectionBindings = HashMap<String, (Vec<String>, usize)>;
#[pyfunction]
fn selection_bindings(
    facts: &Bound<'_, PyAny>,
    sources: &Bound<'_, PyDict>,
    includes: &Bound<'_, PyAny>,
) -> PyResult<SelectionBindings> {
    let sites = selection_sites(facts)?;
    let graph = Graph {
        includes: names(includes)?,
        aliases: aliases(sources)?,
        ..Graph::default()
    };
    Ok(projection::selection_uses(&sites, &graph)
        .into_iter()
        .map(|(name, data)| (name.to_owned(), data))
        .collect())
}
fn graph(g: &Bound<'_, PyAny>) -> PyResult<Graph> {
    let mut result = Graph {
        aliases: aliases(g.getattr("selection_sources")?.downcast::<PyDict>()?)?,
        fixed: g.getattr("fixed_meters")?.extract()?,
        capacities: g.getattr("capacities")?.extract()?,
        delayed: g.getattr("delayed_clicks")?.extract()?,
        ..Graph::default()
    };
    for (path, edge) in g.getattr("edges")?.downcast::<PyDict>()?.iter() {
        result.edges.push((
            path.extract()?,
            edge.getattr("declaration")?.extract()?,
            edge.getattr("expression")?.extract()?,
        ));
    }
    for (path, items) in g.getattr("anchors")?.downcast::<PyDict>()?.iter() {
        result.anchors.insert(path.extract()?, names(&items)?);
    }
    Ok(result)
}
type ResultSet = (
    Vec<(usize, String)>,
    Vec<String>,
    HashMap<String, u32>,
    HashMap<String, (String, String)>,
    HashMap<String, (String, usize)>,
    Names,
);
#[pyfunction]
fn project_controls(
    facts: &Bound<'_, PyAny>,
    report: Vec<String>,
    state: &Bound<'_, PyAny>,
    native: Routes,
    displaced: &Bound<'_, PyAny>,
    includes: &Bound<'_, PyAny>,
    panels: Routes,
) -> PyResult<ResultSet> {
    let sites = sites(facts)?;
    let mut graph = graph(state)?;
    graph.native = native;
    graph.displaced = names(displaced)?;
    graph.includes = names(includes)?;
    graph.panels = panels;
    let patch = facts
        .py()
        .allow_threads(|| projection::plan(&sites, &graph, &report))
        .map_err(PyValueError::new_err)?;
    Ok((
        patch.replace,
        patch.append,
        patch.samples,
        patch.panels,
        patch.named,
        patch.profiles,
    ))
}
#[pyfunction]
fn verified_routes(report: Vec<String>, projected_only: bool) -> HashSet<(String, String)> {
    projection::routes(&report, projected_only)
}
#[pyfunction]
fn unresolved_uses(
    delayed: HashMap<String, Vec<String>>,
    path: &str,
    reasons: Vec<String>,
) -> Vec<String> {
    projection::unresolved(&delayed, path, &reasons)
}

// Preserve the original effect rows in the host for the mixed-kind verifier.
// Read the five common columns into the same representation as graph planning.
type ChildProof = (String, Option<String>, u32, bool, bool, bool, bool);
type ChildEdit = (
    usize,
    String,
    String,
    &'static str,
    &'static str,
    Option<ChildProof>,
);
#[pyfunction]
fn builder_controls(
    report: Vec<String>,
    g: &Bound<'_, PyAny>,
    uses: &Bound<'_, PyDict>,
    kinds: &Bound<'_, PyDict>,
    data: &Bound<'_, PyDict>,
) -> PyResult<Vec<ChildEdit>> {
    use ums_galaxy::transfer::builder::{self, Decision, Evidence};
    let read = |field: &str| {
        data.get_item(field)?
            .ok_or_else(|| PyValueError::new_err(format!("Missing builder input: {field}")))
    };
    let mut facts = Evidence {
        projected: read("projected")?.extract()?,
        raw: read("raw")?.extract()?,
        children: read("children")?.extract()?,
        external: names(&read("external")?)?,
        guarded: names(&read("guarded")?)?,
        staged: names(&read("staged")?)?,
        excluded: names(&read("excluded")?)?,
        branches: names(&read("branches")?)?,
        lists: read("lists")?.extract()?,
        retained: read("retained")?.extract()?,
        hosts: read("hosts")?.extract()?,
        grids: read("grids")?.extract()?,
        delayed: g.getattr("delayed_clicks")?.extract()?,
        anchored: names(&g.getattr("builder_anchors")?)?,
        ..Evidence::default()
    };
    for (key, row) in uses.iter() {
        facts.effects.insert(key.extract()?, read_effects(&row, 0)?);
    }
    for (key, set) in kinds.iter() {
        facts.kinds.insert(key.extract()?, names(&set)?);
    }
    for (key, row) in g.getattr("built")?.downcast::<PyDict>()?.iter() {
        facts.built.insert(
            key.extract()?,
            (row.get_item(1)?.extract()?, row.get_item(2)?.extract()?),
        );
    }
    let edits = g
        .py()
        .allow_threads(move || builder::plan(facts, &report))
        .map_err(PyValueError::new_err)?;
    Ok(edits
        .into_iter()
        .map(|edit| {
            let (action, proof) = match edit.decision {
                Decision::Guarded => ("guard", None),
                Decision::Mixed => ("mixed", None),
                Decision::Stock(p) => (
                    "stock",
                    Some((
                        p.native,
                        p.anchor,
                        p.sample,
                        p.inherited,
                        p.checkbox,
                        p.archived,
                        p.journal,
                    )),
                ),
            };
            (
                edit.index,
                edit.path,
                edit.parent,
                if edit.projected { "Raw48" } else { "Child" },
                action,
                proof,
            )
        })
        .collect())
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(builder_controls, module)?)?;
    module.add_function(wrap_pyfunction!(selection_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(project_controls, module)?)?;
    module.add_function(wrap_pyfunction!(verified_routes, module)?)?;
    module.add_function(wrap_pyfunction!(unresolved_uses, module)?)?;
    Ok(())
}
