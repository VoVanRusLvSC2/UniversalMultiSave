//! Marshal immutable source rows, never mutate host files until all edits validate.
use crate::{effects::Effects, queries::analysis::RecoveryAnalysis};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::path::PathBuf;
use ums_galaxy::{frames::scroll::Claims, inventory::publication};
use ums_recovery::analysis::{
    library_observers::Sources,
    publication::{evidence, Changes},
};

type InputRows = (Sources, Sources, Claims, String, Changes);

#[pyfunction]
pub(super) fn scenario_inputs(
    py: Python<'_>,
    ast: &RecoveryAnalysis,
    effects: &Effects,
    folder: PathBuf,
    xml: &str,
    source: &str,
) -> PyResult<InputRows> {
    ast.with(py, move |a| {
        let p = ums_map::gui::inputs::collect(a, &effects.0, &folder, xml, source)?;
        Ok((p.external, p.locals, p.labels, p.published, p.changes))
    })
}

#[pyfunction]
pub(super) fn retain_controls(
    py: Python<'_>,
    files: &Bound<'_, PyDict>,
    main: String,
    parser: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let mut sources = vec![main];
    let mut keys = vec![];
    for (key, value) in files.iter() {
        sources.push(value.extract()?);
        keys.push(key);
    }
    let changes = if let Ok(ast) = parser.extract::<PyRef<'_, RecoveryAnalysis>>() {
        ast.with(py, |a| a.retained_controls(&sources))?
    } else {
        // Explicit evidence injection for tools checking stale source offsets.
        let dumps = py.import("json")?.getattr("dumps")?;
        let mut edits = vec![];
        for (i, text) in sources.iter().enumerate() {
            if !publication::relevant(text) {
                continue;
            }
            let tree = parser.call1((text,))?;
            if tree.get_item("errors")?.is_truthy()? {
                continue;
            }
            let json: String = dumps.call1((tree.get_item("widgets")?,))?.extract()?;
            let value =
                serde_json::from_str(&json).map_err(|e| PyValueError::new_err(e.to_string()))?;
            let facts = evidence(&value).map_err(|e| PyValueError::new_err(format!("{e:?}")))?;
            if let Some(output) =
                publication::retain(&sources, i, &facts).map_err(PyValueError::new_err)?
            {
                edits.push((i, output));
            }
        }
        edits
    };
    let mut main = sources.swap_remove(0);
    for (i, text) in changes {
        if i == 0 {
            main = text
        } else {
            files.set_item(&keys[i - 1], text)?
        }
    }
    Ok(main)
}
