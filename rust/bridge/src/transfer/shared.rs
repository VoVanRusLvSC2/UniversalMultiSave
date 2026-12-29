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
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(shared_transfer, module)?)?;
    module.add_function(wrap_pyfunction!(shared_window, module)?)?;
    Ok(())
}
