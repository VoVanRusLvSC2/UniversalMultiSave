use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::presentation::{gui, journal, replay, rewrite, Pass};

#[pyfunction]
fn placed_actions(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Placed).map_err(PyValueError::new_err)
}

#[pyfunction]
fn unit_animations(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Animation).map_err(PyValueError::new_err)
}

#[pyfunction]
fn index_table_names(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Table).map_err(PyValueError::new_err)
}

#[pyfunction]
fn presentation_actions(source: &str) -> PyResult<String> {
    rewrite(source, Pass::Observed).map_err(PyValueError::new_err)
}

type Pairs = Vec<(String, String)>;
type JournalOutput = (String, Pairs, Pairs, Vec<String>);

fn check<'a>(closed: &'a Bound<'_, PyAny>) -> impl FnMut(&str) -> Result<bool, String> + 'a {
    move |body| {
        closed
            .call1((body,))
            .and_then(|v| v.is_truthy())
            .map_err(|e| e.to_string())
    }
}

#[pyfunction]
fn presentation_token(
    name: &str,
    values: Vec<String>,
    closed: &Bound<'_, PyAny>,
) -> PyResult<Option<String>> {
    let args: Vec<_> = values.iter().map(String::as_str).collect();
    replay::token(name, &args, &mut check(closed)).map_err(PyValueError::new_err)
}

#[pyfunction]
fn observe_actions(
    body: &str,
    sites: Vec<journal::Statement>,
    vision: bool,
    doodads: Vec<i32>,
    closed: &Bound<'_, PyAny>,
) -> PyResult<JournalOutput> {
    let ids = doodads.into_iter().filter(|i| *i > 0).collect();
    let (result, journal) = journal::observe(body, &sites, vision, &ids, check(closed))
        .map_err(PyValueError::new_err)?;
    Ok((result, journal.recipes, journal.actors, journal.counts))
}

type Span = (usize, usize);
type Entry = (String, usize, Span, usize, Span, usize, bool, bool);
type Scopes = HashMap<String, (Vec<String>, Vec<Entry>)>;

#[pyfunction]
fn presentation_entries(code: &str) -> PyResult<(String, Scopes)> {
    let groups = gui::inspect(code).map_err(PyValueError::new_err)?;
    let scopes = groups
        .into_iter()
        .map(|(id, group)| {
            let entries = group
                .entries
                .into_iter()
                .map(|h| {
                    (
                        h.name,
                        h.ordinal,
                        h.locals,
                        h.marker,
                        h.actions,
                        h.bookmarks,
                        h.pause,
                        h.visual,
                    )
                })
                .collect();
            (id, (group.names, entries))
        })
        .collect();
    Ok((gui::guard(), scopes))
}

#[pyfunction]
fn repaint_actions(actors: Vec<String>, commands: Pairs) -> String {
    gui::replay(actors, commands)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(presentation_entries, module)?)?;
    module.add_function(wrap_pyfunction!(repaint_actions, module)?)?;
    module.add_function(wrap_pyfunction!(presentation_token, module)?)?;
    module.add_function(wrap_pyfunction!(observe_actions, module)?)?;
    module.add_function(wrap_pyfunction!(unit_animations, module)?)?;
    module.add_function(wrap_pyfunction!(index_table_names, module)?)?;
    module.add_function(wrap_pyfunction!(placed_actions, module)?)?;
    module.add_function(wrap_pyfunction!(presentation_actions, module)?)?;
    Ok(())
}
