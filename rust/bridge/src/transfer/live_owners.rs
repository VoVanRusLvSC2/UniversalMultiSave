//! Extract only the widget evidence used by the owner pass. Recovery arrays
//! can arrive as either lists or tuples after the staged binding passes.
use super::selections::axes;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBool, PyDict, PyInt},
};
use ums_galaxy::transfer::{
    live_owners::{Dimensions, Evidence, Selector},
    Names,
};

fn selectors(seq: &Bound<'_, PyAny>) -> PyResult<Option<Vec<Selector>>> {
    if seq.is_none() {
        return Ok(None);
    }
    let mut result = vec![];
    for item in seq.try_iter()? {
        let item = item?;
        if item.is_instance_of::<PyInt>() && !item.is_instance_of::<PyBool>() {
            let Ok(i) = item.extract::<usize>() else {
                return Ok(None);
            };
            result.push(Selector::Axis(i));
        } else if let Ok(key) = item.extract::<String>() {
            result.push(Selector::Literal(key));
        } else {
            return Ok(None);
        }
    }
    Ok(Some(result))
}

pub(super) fn names(input: &Bound<'_, PyAny>) -> PyResult<Names> {
    input.try_iter()?.map(|s| s?.extract::<String>()).collect()
}

pub(super) fn triples(input: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String, String)>> {
    input
        .try_iter()?
        .map(|v| {
            let row = v?;
            Ok((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
            ))
        })
        .collect()
}

#[pyfunction]
fn live_parents(
    tree: &Bound<'_, PyDict>,
    fields: Vec<(String, String, String)>,
    dimensions: &Bound<'_, PyAny>,
    includes: &Bound<'_, PyAny>,
) -> PyResult<Vec<(String, String)>> {
    let source = tree.as_any();
    let w = source.get_item("widgets")?;
    let rows = |key: &str| w.call_method1("get", (key, Vec::<String>::new()));
    let mut facts = Evidence {
        sites: triples(&rows("widgetOwners")?)?,
        windows: triples(&rows("liveWindows")?)?,
        external: names(includes)?,
        whole: names(&source.call_method1("get", ("wholeRecords", Vec::<String>::new()))?)?,
        invalid: names(&rows("invalidWrites")?)?,
        bad_windows: names(&rows("badLiveWindows")?)?,
        excluded: names(&rows("destroyed")?)?,
        ..Default::default()
    };
    for row in source.get_item("state")?.get_item("globals")?.try_iter()? {
        let row = row?;
        facts
            .globals
            .insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
    }
    for (key, mapping) in [
        ("dialogAliases", &mut facts.aliases),
        ("dialogSlots", &mut facts.dialogs),
    ] {
        for row in rows(key)?.try_iter()? {
            let row = row?;
            mapping.insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
        }
    }
    if !facts.dialogs.is_empty() {
        for (key, entries) in [
            ("registrations", &mut facts.registered),
            ("literalSlots", &mut facts.cells),
        ] {
            for row in rows(key)?.try_iter()? {
                let row = row?;
                entries.push((
                    row.get_item(0)?.extract()?,
                    row.get_item(1)?.extract()?,
                    row.get_item(2)?.extract()?,
                ));
            }
        }
    }
    for row in rows("callerOwners")?.try_iter()? {
        let row = row?;
        facts.callers.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
        ));
    }
    for row in rows("parameterOwners")?.try_iter()? {
        let row = row?;
        facts.parameters.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            selectors(&row.get_item(2)?)?.unwrap_or_default(),
            row.get_item(3)?.extract()?,
        ));
    }
    for row in rows("ownerIndices")?.try_iter()? {
        let row = row?;
        facts.indices.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            selectors(&row.get_item(2)?)?,
        ));
    }
    let mut bounds = Dimensions::new();
    for (path, _, _) in &fields {
        if dimensions.contains(path)? {
            bounds.insert(path.clone(), axes(&dimensions.get_item(path)?)?);
        }
    }
    facts.resolve(fields, bounds).map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(live_parents, module)?)?;
    Ok(())
}
