//! Convert field facts into the owned runtime module inventory.
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use ums_galaxy::transfer::{
    modules::{self, campaign, Helpers, World},
    user_fields::Field,
};

fn flags<'a, 'py>(options: Option<&'a Bound<'py, PyDict>>) -> PyResult<&'a Bound<'py, PyDict>> {
    options.ok_or_else(|| PyValueError::new_err("Missing module flags"))
}

#[pyfunction(signature=(rows, scripts, absent, user_rows, motion, families, **options))]
fn runtime_helpers(
    rows: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
    absent: &Bound<'_, PyAny>,
    user_rows: Vec<Field>,
    motion: Vec<u32>,
    families: &Bound<'_, PyAny>,
    options: Option<&Bound<'_, PyDict>>,
) -> PyResult<(Vec<String>, Vec<String>)> {
    let opts = flags(options)?.as_any();
    let flag = |name: &str| opts.get_item(name)?.is_truthy();
    let mut helpers = Helpers {
        boards: flag("checked_boards")?,
        private_windows: flag("private_windows")?,
        owned_positions: flag("factory_positions")?,
        stock_positions: flag("positioned")?,
        user: user_rows,
        motion,
        reconnect: flag("reconnect")?,
        ..Default::default()
    };
    for family in families.try_iter()? {
        let f = family?;
        helpers.families.push((
            f.get_item(0)?.extract()?,
            f.get_item(1)?.extract()?,
            f.get_item(2)?.extract()?,
        ));
    }
    if flag("expanded")? {
        let static_refs = scripts.getattr("static_refs")?;
        let literals = scripts.getattr("literal_handles")?;
        for row in rows.try_iter()? {
            let row = row?;
            let kind = row.get_item(1)?;
            helpers.timer_windows |= kind.eq("TimerWindow")?;
            if !helpers.sounds && kind.eq("sound")? {
                let key = row.get_item(0)?;
                helpers.sounds = !absent.contains(&key)?
                    && !static_refs.contains(&key)?
                    && !literals.contains(&key)?;
            }
        }
    }
    let out = helpers.emit();
    Ok((out.lines, out.report))
}

#[pyfunction(signature=(source, bindings, shapes, **options))]
fn runtime_world(
    source: &str,
    bindings: Vec<String>,
    shapes: Vec<String>,
    options: Option<&Bound<'_, PyDict>>,
) -> PyResult<(Vec<String>, Vec<String>, bool, bool)> {
    let opts = flags(options)?.as_any();
    let flag = |name: &str| opts.get_item(name)?.is_truthy();
    let world = World {
        actors: flag("visuals")?,
        actor_table: flag("table_visuals")?,
        camera: flag("camera")?,
        mask: flag("mask")?,
        isolated: flag("isolated")?,
        observed: flag("observed")?,
        external: flag("external")?,
        reset_labels: flag("reset_labels")?,
        cinema: flag("cinema")?,
        campaign: campaign::used(source).map_err(PyValueError::new_err)?,
    };
    let out = world.emit(bindings, shapes);
    Ok((out.lines, out.report, world.isolated_io(), world.campaign))
}

#[pyfunction]
fn motion_runtime(ids: Vec<u32>) -> String {
    modules::motion_runtime(&ids)
}

#[pyfunction]
fn ai_workers(runtime: &str, adapter: &str) -> PyResult<(String, String, usize)> {
    campaign::workers(runtime, adapter).map_err(PyValueError::new_err)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(runtime_helpers, module)?)?;
    module.add_function(wrap_pyfunction!(runtime_world, module)?)?;
    module.add_function(wrap_pyfunction!(motion_runtime, module)?)?;
    module.add_function(wrap_pyfunction!(ai_workers, module)?)?;
    Ok(())
}
