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

use ums_galaxy::transfer::builder::{
    bind::{Placement, Scope, Source},
    Evidence,
};

#[pyfunction]
fn builder_guards(report: Vec<String>, raw: Routes) -> PyResult<Option<Names>> {
    Ok(Scope::from_rows(&report)
        .map_err(PyValueError::new_err)?
        .cursor_guards(&raw))
}

fn positions(facts: &Bound<'_, PyAny>, key: &str) -> PyResult<Vec<Placement>> {
    rows(facts, key)?
        .try_iter()?
        .map(|r| {
            let [p, a, x, y]: [String; 4] = strings(&r?)?
                .try_into()
                .map_err(|_| PyValueError::new_err(format!("Invalid {key} row")))?;
            Ok((p, a, x, y))
        })
        .collect()
}

type BuilderUpdate = (
    Vec<(usize, String)>,
    Vec<String>,
    HashMap<String, (String, String, String)>,
    Routes,
    Routes,
    Names,
    HashMap<String, u32>,
    HashMap<String, usize>,
    Names,
    Names,
);

#[pyfunction]
fn builder_controls(
    report: Vec<String>,
    g: &Bound<'_, PyAny>,
    widgets: &Bound<'_, PyAny>,
    data: &Bound<'_, PyDict>,
) -> PyResult<BuilderUpdate> {
    let read = |field: &str| {
        data.get_item(field)?
            .ok_or_else(|| PyValueError::new_err(format!("Missing builder input: {field}")))
    };
    let mut evidence = Evidence {
        active_images: names(&rows(widgets, "activeImages")?)?,
        raw: read("raw")?.extract()?,
        children: read("children")?.extract()?,
        external: names(&read("external")?)?,
        excluded: names(&read("excluded")?)?,
        retained: read("retained")?.extract()?,
        delayed: g.getattr("delayed_clicks")?.extract()?,
        anchored: names(&g.getattr("builder_anchors")?)?,
        ..Default::default()
    };
    for row in rows(widgets, "placementHosts")?.try_iter()? {
        let r = row?;
        let key: String = r.get_item(0)?.extract()?;
        evidence
            .hosts
            .entry(key)
            .or_default()
            .extend(strings(&r.get_item(1)?)?);
    }
    for (key, row) in g.getattr("built")?.downcast::<PyDict>()?.iter() {
        evidence.built.insert(
            key.extract()?,
            (row.get_item(1)?.extract()?, row.get_item(2)?.extract()?),
        );
    }
    let mut grid_links = Vec::new();
    for row in rows(widgets, "gridAnchors")?.try_iter()? {
        let r = row?;
        grid_links.push((r.get_item(0)?.extract()?, r.get_item(1)?.extract()?));
    }
    let source = Source {
        evidence,
        sites: sites(widgets)?,
        fields: read("fields")?.extract()?,
        grid_links,
        aliases: aliases(g.getattr("selection_sources")?.downcast::<PyDict>()?)?,
        scroll: read("scroll")?.extract()?,
        stages: super::selectors::stages(widgets)?,
        edges: read("edges")?.extract()?,
        triggers: read("triggers")?.extract()?,
        layouts: positions(widgets, "stagedPositions")?,
        priors: positions(widgets, "priorPositions")?,
        lists: super::lists::builders(widgets)?,
        mixed: super::cells::evidence(widgets)?,
    };
    let registry =
        super::registry::WidgetRegistry::new(widgets, &pyo3::types::PyTuple::empty(g.py()))?.0;
    let out = g
        .py()
        .allow_threads(move || source.compile(&registry, &report))
        .map_err(PyValueError::new_err)?;
    Ok((
        out.edits,
        out.records,
        out.built,
        out.grids,
        out.anchors,
        out.inherited,
        out.samples,
        out.lists,
        out.scroll,
        out.absolute,
    ))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(builder_guards, module)?)?;
    module.add_function(wrap_pyfunction!(builder_controls, module)?)?;
    module.add_function(wrap_pyfunction!(selection_bindings, module)?)?;
    module.add_function(wrap_pyfunction!(project_controls, module)?)?;
    module.add_function(wrap_pyfunction!(verified_routes, module)?)?;
    module.add_function(wrap_pyfunction!(unresolved_uses, module)?)?;
    Ok(())
}
