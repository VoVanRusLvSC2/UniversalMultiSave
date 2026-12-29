//! Translate Recovery shape tuples into proofs over the full include closure.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::{
    effects::Summary,
    inventory::readers::{self, Family},
    transfer::Names,
};

#[pyfunction]
fn region_readers(
    definitions: &Bound<'_, PyAny>,
    inherited: Names,
    query: &Bound<'_, PyAny>,
) -> PyResult<Names> {
    let mut names = vec![];
    let mut count = HashMap::<String, usize>::new();
    let mut candidates = vec![];
    for function in definitions.try_iter()? {
        let f = function?;
        let name = f.getattr("name")?.extract::<String>()?;
        *count.entry(name.clone()).or_default() += 1;
        if f.getattr("arguments")?.contains("region")? {
            candidates.push((name.clone(), f));
        }
        names.push(name);
    }
    let mut requests = HashMap::new();
    for (name, f) in candidates {
        if count[&name] != 1 {
            continue;
        }
        let text = |attr: &str| f.getattr(attr)?.extract::<String>();
        let src = format!(
            "{} {name}({}){{\n{}\n}}",
            text("kind")?,
            text("arguments")?,
            text("body")?
        );
        requests.extend(
            query
                .call1((src,))?
                .extract::<HashMap<String, Vec<String>>>()?,
        );
    }
    Ok(readers::readers(inherited, &names, requests))
}

#[pyfunction]
fn forwarded_shapes(
    tree: &Bound<'_, PyAny>,
    shared: Names,
    known: Names,
) -> PyResult<Vec<readers::Forwarded>> {
    let rows = |key: &str| tree.call_method1("get", (key, Vec::<String>::new()));
    let mut shapes = vec![];
    for entry in rows("privateShapes")?.try_iter()? {
        let item = entry?;
        shapes.push((
            item.get_item(0)?.extract()?,
            item.get_item(1)?.extract()?,
            item.get_item(2)?.extract()?,
        ));
    }
    let anchors = rows("startupRegions")?
        .try_iter()?
        .map(|item| item?.get_item(0)?.extract())
        .collect::<PyResult<_>>()?;
    let mut arguments = vec![];
    for entry in rows("shapeArguments")?.try_iter()? {
        let item = entry?;
        arguments.push((
            item.get_item(0)?.extract()?,
            item.get_item(1)?.extract()?,
            item.get_item(2)?.extract()?,
            item.get_item(3)?.extract()?,
        ));
    }
    Ok(readers::forwarded(
        shapes, &anchors, arguments, &shared, &known,
    ))
}

#[pyfunction]
fn closed_shapes(
    rows: &Bound<'_, PyAny>,
    functions: Vec<Summary>,
    blocked: Names,
    catalog: &str,
    proven: Names,
) -> PyResult<Vec<(String, Vec<String>)>> {
    let records: serde_json::Value =
        serde_json::from_str(catalog).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let known = records
        .as_object()
        .ok_or_else(|| PyValueError::new_err("missing SDK declarations"))?
        .iter()
        .filter(|(_, r)| r["sdk"].as_array().is_some_and(|sig| !sig.is_empty()))
        .map(|(key, _)| key.clone())
        .collect();
    let mut families: Vec<Family> = vec![];
    for row in rows.try_iter()? {
        let item = row?;
        families.push((
            item.get_item(0)?.extract()?,
            item.get_item(1)?.extract()?,
            item.get_item(2)?.extract()?,
            item.get_item(3)?.extract()?,
        ));
    }
    Ok(readers::closed(
        families, functions, blocked, &known, &proven,
    ))
}

#[pyfunction]
fn region_scope(names: Vec<String>) -> bool {
    readers::whole_map(&names)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("STOCK_REGION_READERS", readers::STOCK.to_vec())?;
    module.add("NATIVE_REGION_READERS", readers::DIRECT.to_vec())?;
    module.add_function(wrap_pyfunction!(region_readers, module)?)?;
    module.add_function(wrap_pyfunction!(closed_shapes, module)?)?;
    module.add_function(wrap_pyfunction!(forwarded_shapes, module)?)?;
    module.add_function(wrap_pyfunction!(region_scope, module)?)?;
    Ok(())
}
