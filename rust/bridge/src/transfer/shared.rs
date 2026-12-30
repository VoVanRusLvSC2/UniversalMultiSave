//! Adapt one projection of a shared UI family at the Python boundary.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::shared::{self, Factory, Pass, Shared, Stock};

pub(super) fn projection(f: &Bound<'_, PyAny>, path: &str) -> PyResult<Shared> {
    if !f.is_truthy()? {
        return Ok(Shared::default());
    }
    let has = |attr: &str| f.getattr(attr)?.contains(path);
    let stock = if has("lists")? {
        Stock::List(f.getattr("lists")?.get_item(path)?.get_item(0)?.extract()?)
    } else if has("artwork")? {
        let kind = f.getattr("artwork")?.get_item(path)?.extract::<String>()?;
        Stock::Artwork {
            kind,
            derived: has("derived_art")?,
        }
    } else if has("seat_captions")? {
        Stock::Caption {
            active: has("active_captions")?,
        }
    } else if has("native_labels")? {
        Stock::Artwork {
            kind: "Label".into(),
            derived: false,
        }
    } else if has("edits")? {
        Stock::Edit
    } else if has("buttons")? {
        Stock::Button
    } else if has("checkboxes")? {
        Stock::CheckBox
    } else if has("labels")? {
        Stock::Label
    } else {
        Stock::None
    };
    let factory = if f.contains(path)? {
        let args = f.get_item(path)?;
        Some(Factory {
            dependency: args.get_item(1)?.extract()?,
            decorate: args.get_item(2)?.is_truthy()?,
            retired: f
                .getattr("retired")?
                .call_method1("get", (path,))?
                .extract()?,
            release: has("raw_buttons")? || has("broadcast_buttons")?,
        })
    } else {
        None
    };
    Ok(Shared {
        factory,
        stock,
        host: has("hosts")?,
        owner: has("owner_checks")?,
        window: has("windows")?,
    })
}

#[pyfunction]
fn shared_transfer(
    path: &str,
    kind: &str,
    width: Option<usize>,
    action: &str,
    track: bool,
    factories: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let pass = Pass::parse(action).map_err(PyValueError::new_err)?;
    projection(factories, path)?
        .emit(path, kind, width, pass, track)
        .map_err(PyValueError::new_err)
}
#[pyfunction]
fn shared_window(path: &str, width: usize) -> PyResult<String> {
    shared::window_validator(path, width).map_err(PyValueError::new_err)
}

use std::collections::{HashMap, HashSet};
use ums_galaxy::transfer::active_captions::{self, Edge, Evidence, Group, Window};
type Names = HashSet<String>;

#[pyfunction]
fn startup_dispatch(
    edges: Vec<Edge>,
    startup: Names,
    permanent: HashMap<String, String>,
    excluded: Names,
) -> Names {
    active_captions::dispatched(edges, startup, permanent, excluded)
}

use std::path::PathBuf;
use ums_galaxy::inventory::stock::Rule;
use ums_map::library::surfaces;
type PanelGraph = (Vec<Edge>, Names, HashMap<String, String>, Names);
#[pyfunction]
fn panel_surfaces(
    py: Python<'_>,
    panels: Vec<surfaces::Candidate>,
    graph: PanelGraph,
    routes: HashMap<String, Vec<Rule>>,
    folder: Option<PathBuf>,
    report: Vec<String>,
) -> Vec<surfaces::Change> {
    let (edges, startup, permanent, includes) = graph;
    let ev = surfaces::Evidence {
        panels,
        edges,
        startup,
        permanent,
        includes,
        routes,
    };
    py.allow_threads(move || ev.bind(folder.as_deref(), &report))
}

type ParentWindow = (String, usize, Vec<String>, Vec<String>, String);
type LabelPlan = (String, String, String);
type CaptionPlan = (String, String, String, Vec<LabelPlan>, Vec<String>);
#[pyfunction]
fn active_caption_plans(
    groups: Vec<Group>,
    windows: Vec<ParentWindow>,
    anchors: HashMap<String, String>,
    widths: HashMap<String, usize>,
    eligible: (Names, Names, bool, Names, Names),
) -> Vec<CaptionPlan> {
    let (startup, excluded, retained, claimed, pending) = eligible;
    let mut ev = Evidence {
        anchors,
        widths,
        startup,
        excluded,
        retained,
        claimed,
        pending,
        ..Default::default()
    };
    for (name, count, writes, escapes, builder) in windows {
        if ev
            .windows
            .insert(
                name.clone(),
                Window {
                    count,
                    writes,
                    escapes,
                    builder,
                },
            )
            .is_some()
        {
            ev.pending.remove(&name);
        }
    }
    groups
        .into_iter()
        .filter_map(|group| ev.split(group))
        .map(|family| {
            let labels = family
                .labels
                .into_iter()
                .map(|(path, r)| (path, r.body, r.guard))
                .collect();
            (
                family.parent,
                family.anchor,
                family.trimmed,
                labels,
                family.report,
            )
        })
        .collect()
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(panel_surfaces, module)?)?;
    module.add_function(wrap_pyfunction!(startup_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(active_caption_plans, module)?)?;
    module.add_function(wrap_pyfunction!(shared_transfer, module)?)?;
    module.add_function(wrap_pyfunction!(shared_window, module)?)?;
    Ok(())
}
