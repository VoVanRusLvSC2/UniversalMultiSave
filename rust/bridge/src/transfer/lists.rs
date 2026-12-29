//! Decode Recovery list records at the host boundary. Keep the serialized
//! journal in Rust so no Python dictionary can silently replace a writer.
use super::subscriptions::rows;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use serde_json::{json, Value};
use ums_galaxy::transfer::{
    builder::bind::List,
    registry::{lists::Recipe, subscriptions::Rows},
};

fn label(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    if value.is_none() {
        return Ok(Value::Null);
    }
    if let Ok(dict) = value.downcast::<PyDict>() {
        let mut map = serde_json::Map::new();
        for (k, v) in dict.iter() {
            map.insert(k.extract()?, json!(v.extract::<String>()?));
        }
        return Ok(Value::Object(map));
    }
    Ok(json!(value.extract::<String>()?))
}

fn read(row: &Bound<'_, PyAny>) -> PyResult<Recipe> {
    let len = row.len()?;
    if !(5..=8).contains(&len) {
        return Err(PyValueError::new_err("Invalid list recipe width"));
    }
    let mut writers = vec![];
    if len == 8 {
        for entry in row.get_item(7)?.try_iter()? {
            let item = entry?;
            if item.len()? != 2 {
                return Err(PyValueError::new_err("Invalid list writer"));
            }
            writers.push((item.get_item(0)?.extract()?, label(&item.get_item(1)?)?));
        }
    }
    Ok(Recipe {
        labels: row.get_item(3)?.extract()?,
        selected: row.get_item(4)?.extract()?,
        publication: if len > 5 {
            row.get_item(5)?.extract()?
        } else {
            0
        },
        layout: if len > 6 {
            row.get_item(6)?.extract()?
        } else {
            vec![]
        },
        writers,
    })
}

pub(super) fn journal(row: &Bound<'_, PyAny>) -> PyResult<Rows> {
    read(row)?.journal().map_err(PyValueError::new_err)
}

pub(super) fn builders(facts: &Bound<'_, PyAny>) -> PyResult<Vec<List>> {
    rows(facts, "registeredLists")?
        .try_iter()?
        .map(|row| {
            let row = row?;
            let source = read(&row)?;
            let data = source.journal().map_err(PyValueError::new_err)?;
            Ok((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
                source.labels,
                data.selected,
                data.publication,
                data.layout,
                data.writers,
            ))
        })
        .collect()
}
