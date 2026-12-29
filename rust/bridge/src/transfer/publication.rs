//! Project only the startup widget facts used by the publication pass.
//! Keep original keys and publish no include edits until all sources validate.
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::inventory::publication::{self, Anchor, Caption, Evidence, Group};

fn items<'py>(object: &Bound<'py, PyAny>, key: &str) -> PyResult<Vec<Bound<'py, PyAny>>> {
    object.call_method1("get", (key, ()))?.extract()
}
fn pos(row: &Bound<'_, PyAny>, index: usize) -> PyResult<usize> {
    row.get_item(index)?.extract()
}
fn word(row: &Bound<'_, PyAny>, index: usize) -> PyResult<String> {
    row.get_item(index)?.extract()
}
fn clears(row: &Bound<'_, PyAny>) -> PyResult<Vec<publication::Clear>> {
    row.try_iter()?
        .map(|pair| {
            let pair = pair?;
            Ok((pos(&pair, 0)?, word(&pair, 1)?))
        })
        .collect()
}

fn project(w: &Bound<'_, PyAny>) -> PyResult<Evidence> {
    let mut facts = Evidence::default();
    for row in items(w, "startupCaptions")? {
        let reset = if row.contains("reset")? {
            Some((
                row.get_item("parent")?.extract()?,
                row.get_item("reset")?.extract()?,
            ))
        } else {
            None
        };
        facts.captions.push(Caption {
            chain: row.get_item("chain")?.extract()?,
            ordinal: row.get_item("ordinal")?.str()?.to_string(),
            decl: row.get_item("decl")?.extract()?,
            stop: row.get_item("stop")?.extract()?,
            image: row.call_method1("get", ("image", false))?.is_truthy()?,
            reset,
            dependencies: row.call_method1("get", ("dependencies", ()))?.extract()?,
        });
    }
    for row in items(w, "startupAnchors")? {
        let repeated = if row.len()? > 4 {
            let spec = row.get_item(4)?;
            Some((pos(&spec, 0)?, pos(&spec, 1)?, word(&spec, 2)?))
        } else {
            None
        };
        facts.anchors.push(Anchor {
            chain: row.get_item(0)?.extract()?,
            local: word(&row, 1)?,
            decl: pos(&row, 2)?,
            positions: row.get_item(3)?.extract()?,
            repeated,
        });
    }
    for row in items(w, "literalCells")? {
        let mut spans = vec![];
        for span in row.get_item(3)?.try_iter()? {
            let span = span?;
            spans.push((pos(&span, 0)?, pos(&span, 1)?));
        }
        facts.cells.push((
            word(&row, 0)?,
            row.get_item(1)?.str()?.to_string(),
            pos(&row, 2)?,
            spans,
            clears(&row.get_item(4)?)?,
        ));
    }
    for row in items(w, "layoutGroups")? {
        let mut parts = vec![];
        for part in row.get_item("parts")?.try_iter()? {
            let p = part?;
            parts.push((
                word(&p, 0)?,
                word(&p, 1)?,
                pos(&p, 2)?,
                pos(&p, 3)?,
                pos(&p, 4)?,
            ));
        }
        facts.groups.push(Group {
            chain: row.get_item("chain")?.extract()?,
            decl: row.get_item("decl")?.extract()?,
            stop: row.get_item("stop")?.extract()?,
            parts,
        });
    }
    for row in items(w, "loopPublications")? {
        facts.columns.push((
            word(&row, 0)?,
            pos(&row, 1)?,
            pos(&row, 2)?,
            row.get_item(3)?.extract()?,
            clears(&row.get_item(4)?)?,
        ));
    }
    for row in items(w, "overwrittenClaims")? {
        facts
            .overwritten
            .push((word(&row, 0)?, pos(&row, 1)?, pos(&row, 2)?));
    }
    Ok(facts)
}

#[pyfunction]
pub(super) fn retain_controls(
    py: Python<'_>,
    files: &Bound<'_, PyDict>,
    main: String,
    index: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let mut sources = vec![main];
    let mut keys = vec![];
    for (key, value) in files.iter() {
        sources.push(value.extract()?);
        keys.push(key);
    }
    let mut replacements = vec![];
    for (path, text) in sources.iter().enumerate() {
        if !publication::relevant(text) {
            continue;
        }
        let tree = index.call1((text,))?;
        if tree.get_item("errors")?.is_truthy()? {
            continue;
        }
        let facts = project(&tree.get_item("widgets")?)?;
        if let Some(result) = py
            .allow_threads(|| publication::retain(&sources, path, &facts))
            .map_err(PyValueError::new_err)?
        {
            replacements.push((path, result));
        }
    }
    let mut main = sources.swap_remove(0);
    for (path, text) in replacements {
        if path == 0 {
            main = text;
        } else {
            files.set_item(&keys[path - 1], text)?;
        }
    }
    Ok(main)
}
