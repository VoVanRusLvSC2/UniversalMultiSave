//! Merge AST registrations with generated observers. The original operands
//! in a placed listener must survive the round trip, including expression
//! spans used when the map script is rewritten.
use super::{domains::SourceFields, names};
use pyo3::{prelude::*, types::PyDict};
use ums_galaxy::{
    inventory::startup::{Clocks, Source},
    transfer::Names,
};

fn shared<'py>(scripts: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let result = PyDict::new(scripts.py());
    for batch in scripts.getattr("region_batches")?.try_iter()? {
        result.call_method1("update", (batch?.get_item(2)?,))?;
    }
    for source in ["union_events", "local_events"] {
        for row in scripts
            .getattr(source)?
            .call_method0("values")?
            .try_iter()?
        {
            let row = row?;
            result.set_item(row.get_item(0)?, row.get_item(1)?)?;
        }
    }
    Ok(result)
}

fn observers<'py>(
    scripts: &Bound<'py, PyAny>,
    batches: &Bound<'py, PyDict>,
    listeners: &Bound<'py, PyDict>,
) -> PyResult<()> {
    listeners.call_method1("update", (scripts.getattr("external_triggers")?,))?;
    // Later observers override earlier origins, just as in Recovery's
    // rewrite order. Do not iterate over a hash map of source families.
    for (rows, kind) in [
        (scripts.getattr("named_inputs")?, Source::Named),
        (scripts.getattr("unit_inputs")?, Source::Unit),
        (scripts.getattr("key_inputs")?, Source::Key),
        (batches.as_any().clone(), Source::Shared),
        (scripts.getattr("circle_events")?, Source::Circle),
    ] {
        for name in rows.try_iter()? {
            let name = name?;
            let row = rows.get_item(&name)?;
            let callback = if matches!(kind, Source::Shared) {
                row.clone()
            } else {
                row.get_item(1)?
            };
            let count = if matches!(kind, Source::Named) {
                row.get_item(2)?.extract()?
            } else {
                1
            };
            listeners.set_item(name, (callback, kind.events(count)))?;
        }
    }
    Ok(())
}

type StartupBindings<'py> = (Names, Bound<'py, PyDict>, Vec<String>);

#[pyfunction]
fn startup_bindings<'py>(
    inputs: &SourceFields,
    scripts: &Bound<'py, PyAny>,
    expanded: bool,
    persistent: &Bound<'py, PyDict>,
    filters: std::collections::HashMap<String, Vec<String>>,
    started: Names,
    retired: Names,
) -> PyResult<StartupBindings<'py>> {
    let batches = shared(scripts)?;
    let mut clocks = Clocks {
        started,
        ..Default::default()
    };
    if expanded {
        observers(scripts, &batches, persistent)?;
        let mut workers = vec![];
        for item in scripts
            .getattr("library_loops")?
            .call_method0("values")?
            .try_iter()?
        {
            let item = item?;
            let owner = item.getattr("owner")?;
            if owner.is_truthy()? {
                workers.push((owner.str()?.extract()?, names(&item, "clocks")?));
            }
        }
        clocks.collect(
            &inputs.domains.timers,
            &names(scripts, "external_clocks")?,
            workers,
        );
    }
    let rejected = clocks.finalize(&names(scripts, "include_names")?, &retired, filters);
    for name in rejected {
        if persistent.contains(&name)? {
            persistent.del_item(name)?;
        }
    }
    Ok((clocks.started, batches, clocks.reads))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(startup_bindings, module)?)?;
    Ok(())
}
