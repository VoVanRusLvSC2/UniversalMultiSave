//! Read-only projection of an allocation registry for pending host passes.
use super::live_owners::{names, triples};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::transfer::{
    registry::{Evidence, Inventory, Objects, Registry},
    Names,
};

#[pyclass(frozen, module = "_ums_native")]
struct ObjectEvidence(Evidence);
#[pymethods]
impl ObjectEvidence {
    #[new]
    fn new() -> Self {
        Self(Evidence::default())
    }
    #[getter]
    fn sites(&self) -> BTreeMap<usize, String> {
        self.0.sites.clone()
    }
    #[getter]
    fn native(&self) -> BTreeMap<usize, Names> {
        self.0.native.clone()
    }
    #[getter]
    fn repeated_site(&self) -> bool {
        self.0.repeated
    }
    #[getter]
    fn registrations(&self) -> Vec<usize> {
        self.0.registrations.clone()
    }
    #[getter]
    fn anchors(&self) -> Names {
        self.0.anchors.clone()
    }
    #[getter]
    fn unknown_write(&self) -> bool {
        self.0.unknown_write
    }
    #[getter]
    fn destroyed(&self) -> bool {
        self.0.destroyed
    }
    #[getter]
    fn kinds(&self) -> Names {
        self.0.kinds()
    }
    fn allocation_gap(&self) -> &'static str {
        self.0.gap(true)
    }
    fn type_gap(&self) -> &'static str {
        self.0.gap(false)
    }
    fn sequence(&self, parent: &str, indices: Vec<usize>, native: &str) -> bool {
        self.0.sequence(parent, &indices, native)
    }
}

fn table<'py>(py: Python<'py>, objects: &Objects) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    let mut entries: Vec<_> = objects.iter().collect();
    entries.sort_by_key(|(_, obj)| obj.sites.keys().next().copied().unwrap_or(usize::MAX));
    for (name, value) in entries {
        dict.set_item(name, ObjectEvidence(value.clone()))?;
    }
    Ok(dict)
}

#[pyclass(frozen, module = "_ums_native")]
struct WidgetRegistry(Registry);

#[pymethods]
impl WidgetRegistry {
    #[new]
    fn new(facts: &Bound<'_, PyAny>, extras: &Bound<'_, PyAny>) -> PyResult<Self> {
        let rows = |key: &str| facts.call_method1("get", (key, Vec::<String>::new()));
        let mut data = Inventory {
            sites: triples(&rows("widgetOwners")?)?,
            writes: names(&rows("invalidWrites")?)?,
            destroyed: names(&rows("destroyed")?)?,
            ..Default::default()
        };
        for list in [&rows("rawControls")?, extras] {
            for row in list.try_iter()? {
                let row = row?;
                data.native
                    .push((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?));
            }
        }
        for row in rows("relativeControls")?.try_iter()? {
            let row = row?;
            data.anchors
                .push((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?));
        }
        for row in rows("registrations")?.try_iter()? {
            let row = row?;
            data.registrations.push((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
            ));
        }
        for row in rows("unboundChildren")?.try_iter()? {
            let row = row?;
            data.unbound
                .push((row.get_item(0)?.extract()?, row.get_item(2)?.extract()?));
        }
        for row in rows("widgetRetirements")?.try_iter()? {
            let row = row?;
            data.retirements
                .push((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?));
        }
        Ok(Self(data.compile().map_err(PyValueError::new_err)?))
    }
    fn controls<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        table(py, &self.0.controls)
    }
    fn dialogs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        table(py, &self.0.dialogs)
    }
    fn private(
        &self,
        key: &str,
        members: Vec<String>,
        claimed: HashSet<usize>,
        publications: HashMap<String, usize>,
    ) -> bool {
        self.0.private(key, members, &claimed, &publications)
    }
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<ObjectEvidence>()?;
    module.add_class::<WidgetRegistry>()
}
