//! Translate Recovery's variable-length candidate tuples at the legacy host boundary.
use super::{dialogs::owners, live_owners::names};
use pyo3::{prelude::*, types::PyDict};
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    builder_surfaces::{Candidate, Graph, Origin, Output},
    startup::Pending,
    Names, Routes,
};

type Inputs = (Pending, Pending, Names, bool);
type ResultRows = (
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    Vec<(usize, String)>,
);
fn collect(
    rows: &Bound<'_, PyDict>,
    startup: bool,
    sites: &mut BTreeMap<String, Candidate>,
) -> PyResult<()> {
    for (name, row) in rows.iter() {
        let callback = row.get_item(0)?.extract()?;
        let members = row.get_item(2)?.extract()?;
        let origin = match (startup, row.len()?) {
            (true, 3 | 5) => Origin::Startup {
                trigger: row.get_item(1)?.extract()?,
                scroll: if row.len()? == 5 {
                    Some((row.get_item(3)?.extract()?, row.get_item(4)?.extract()?))
                } else {
                    None
                },
            },
            (false, 3 | 4) => {
                let presence = row.len()? == 4;
                if presence && !row.get_item(3)?.eq("presence")? {
                    continue;
                }
                Origin::Retained {
                    count: row.get_item(1)?.extract()?,
                    presence,
                }
            }
            _ => continue,
        };
        sites.insert(
            name.extract()?,
            Candidate {
                callback,
                members,
                origin,
            },
        );
    }
    Ok(())
}
#[pyfunction]
fn builder_surfaces(
    graph: &Bound<'_, PyAny>,
    builders: &Bound<'_, PyAny>,
    inputs: Inputs,
    fields: Vec<String>,
    isolated: bool,
    claims: Option<&Bound<'_, PyDict>>,
) -> PyResult<ResultRows> {
    let (pending, hidden, mut reserved, window_graph) = inputs;
    for key in ["windows", "fixed_windows", "private_windows"] {
        reserved.extend(names(&graph.getattr(key)?)?);
    }
    let mut data = Graph {
        surfaces: names(&graph.getattr("builder_surfaces")?)?,
        builders: names(builders)?,
        reserved,
        pending,
        isolated: hidden,
        ..Graph::default()
    };
    let mut out = Output {
        window_graph,
        ..Output::default()
    };
    if let Some(claims) = claims {
        let get = |key: &str| {
            claims
                .get_item(key)?
                .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(key.to_string()))
        };
        let mut sites = BTreeMap::new();
        collect(get("retained")?.downcast()?, false, &mut sites)?;
        collect(get("candidates")?.downcast()?, true, &mut sites)?;
        data.private = names(&get("private")?)?;
        data.imports = names(&get("includes")?)?;
        data.controls = owners(get("children")?.downcast()?)?;
        data.triggers = get("triggers")?.extract::<Routes>()?;
        for (child, row) in graph.getattr("built")?.downcast::<PyDict>()?.iter() {
            if row.len()? == 3 && row.get_item(2)?.eq("Child")? {
                data.children
                    .insert(child.extract()?, row.get_item(1)?.extract()?);
            }
        }
        for (child, row) in graph.getattr("scroll_labels")?.downcast::<PyDict>()?.iter() {
            if row.len()? >= 2 {
                data.scroll.insert(
                    child.extract()?,
                    (row.get_item(0)?.extract()?, row.get_item(1)?.extract()?),
                );
            }
        }
        data.certify(&sites, &get("report")?.extract::<Vec<String>>()?, &mut out);
    } else {
        data.bind(&fields, isolated, &mut out);
    }
    Ok((
        out.surfaces,
        out.families,
        out.code,
        out.notes,
        out.checks,
        out.edits,
    ))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(builder_surfaces, module)?)?;
    Ok(())
}
