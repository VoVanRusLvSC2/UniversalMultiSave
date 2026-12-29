use super::live_owners::names;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    profiles::{self, Meter},
    Names,
};

#[pyfunction]
fn control_operations(
    kind: &str,
    makers: Vec<String>,
    baseline: &Bound<'_, PyAny>,
) -> PyResult<Names> {
    Ok(profiles::covered(kind, &makers, &names(baseline)?))
}
#[pyfunction(signature=(kind,makers,writes,operations))]
fn sample_bits(
    kind: &str,
    makers: Vec<String>,
    writes: &Bound<'_, PyAny>,
    operations: Option<&Bound<'_, PyAny>>,
) -> PyResult<u32> {
    let known = operations.map(names).transpose()?;
    Ok(profiles::samples(
        kind,
        &makers,
        &names(writes)?,
        known.as_ref(),
    ))
}

#[pyfunction]
fn meter_contract(
    profile: &str,
    makers: Vec<String>,
    writes: &Bound<'_, PyAny>,
    events: bool,
    escaped: bool,
    baseline: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let contract = match profile {
        "seat" => Meter::Seat,
        "projected" => Meter::Projected,
        "retained" => Meter::Retained,
        "fixed" => Meter::Fixed,
        _ => {
            return Err(PyValueError::new_err(format!(
                "Unknown meter profile {profile}"
            )))
        }
    };
    Ok(contract.accepts(&makers, &names(writes)?, events, escaped, &names(baseline)?))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(control_operations, module)?)?;
    module.add_function(wrap_pyfunction!(sample_bits, module)?)?;
    module.add_function(wrap_pyfunction!(meter_contract, module)?)?;
    for (name, values) in [
        ("METER_ART", profiles::meter_art()),
        ("METER_RANGE", &*profiles::RANGE),
        ("METER_SETUP", &*profiles::SETUP),
        ("METER_ALLOWED", &*profiles::ALLOWED),
    ] {
        module.add(name, values.clone())?;
    }
    Ok(())
}
