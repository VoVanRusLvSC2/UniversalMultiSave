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

/// Keep large Galaxy bodies native between compilation and assembly. Export
/// only the owner/name pairs needed to route nested calls in the meantime.
#[pyclass(module = "_ums_native")]
pub(crate) struct Bodies(Option<(Vec<Row>, Vec<Row>)>);
pub(crate) type Compiled = (Bodies, Receipts);
impl Bodies {
    fn rows(&self) -> PyResult<&(Vec<Row>, Vec<Row>)> {
        self.0
            .as_ref()
            .ok_or_else(|| PyValueError::new_err("Frame bodies already consumed"))
    }
}
#[pymethods]
impl Bodies {
    fn handles(&self) -> PyResult<Vec<(u32, String)>> {
        Ok(self.rows()?.0.iter().map(|r| (r.0, r.1.clone())).collect())
    }
    fn children(&self) -> PyResult<Vec<(String, u32)>> {
        Ok(self.rows()?.1.iter().map(|r| (r.1.clone(), r.0)).collect())
    }
    pub(crate) fn take(&mut self) -> PyResult<(Vec<Row>, Vec<Row>)> {
        self.0
            .take()
            .ok_or_else(|| PyValueError::new_err("Frame bodies already consumed"))
    }
}
pub(crate) fn compiled(workers: Vec<Worker>, allow: bool) -> PyResult<Compiled> {
    let (main, children, receipts) = export(workers, allow)?;
    Ok((Bodies(Some((main, children))), receipts))
}
