//! Expose the native family without flattening every receipt into Python.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::{
    frames::{
        control_slots::{Cell, Explicit, Steps},
        handoff::stage::Case,
        publish::Screen,
    },
    liveness::locals::Pair,
};
use ums_map::gui::{
    dispatch::Worker,
    receipts::{Destinations, Family, Receipt, Row},
};

#[pyclass(frozen, module = "_ums_native")]
pub(crate) struct Receipts(pub(crate) Vec<Receipt>);
pub(crate) type Output = (Vec<Row>, Vec<Row>, Receipts);
type Stage = (
    u32,
    String,
    Destinations,
    Option<String>,
    Vec<Pair>,
    Vec<Case>,
);
type Slots = (
    u32,
    Explicit,
    Vec<Cell>,
    Steps,
    Option<Screen>,
    Option<Pair>,
);

#[pymethods]
impl Receipts {
    fn staging(&self) -> Vec<Stage> {
        self.0
            .iter()
            .map(|r| {
                (
                    r.owner,
                    r.handle.clone(),
                    r.targets.clone(),
                    r.profile.clone(),
                    r.fields.clone(),
                    r.cases.clone(),
                )
            })
            .collect()
    }
    // Individual worker users may request this compatibility projection.
    // The full dispatcher receives the typed receipts directly.
    fn slots(&self) -> Vec<Slots> {
        self.0
            .iter()
            .map(|r| {
                (
                    r.owner,
                    r.explicit.clone(),
                    r.inferred.clone(),
                    r.steps.clone(),
                    r.screen.clone(),
                    r.overlay.clone(),
                )
            })
            .collect()
    }
}

pub(crate) fn export(workers: Vec<Worker>, allow: bool) -> PyResult<Output> {
    let out = Family::collect(workers, allow).map_err(PyValueError::new_err)?;
    Ok((out.primary, out.recursive, Receipts(out.receipts)))
}
