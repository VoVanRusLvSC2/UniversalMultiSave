//! Read-only projection of an allocation registry for pending host passes.
mod audit;
use super::live_owners::{names, triples};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::transfer::{
    registry::layout::{self, Anchor, Broadcast, Window},
    registry::{Evidence, Inventory, Objects, Registry},
    Names, Routes,
};

fn windows(rows: &Bound<'_, PyAny>) -> PyResult<Vec<Window>> {
    rows.try_iter()?
        .map(|row| {
            let row = row?;
            Ok(Window {
                name: row.get_item(0)?.extract()?,
                count: row.get_item(1)?.extract()?,
                writes: row.get_item(2)?.extract()?,
                children: row.get_item(3)?.is_truthy()?,
                escaped: row.get_item(4)?.is_truthy()?,
            })
        })
        .collect()
}
fn sites(rows: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String, usize)>> {
    rows.try_iter()?
        .map(|row| {
            let row = row?;
            Ok((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
            ))
        })
        .collect()
}

#[pyfunction]
fn isolated_windows(
    facts: &Bound<'_, PyAny>,
    outside: &str,
    equivalent: HashMap<String, usize>,
) -> PyResult<Vec<(String, String)>> {
    let rows = |key: &str| facts.call_method1("get", (key, Vec::<String>::new()));
    let mut origins = sites(&rows("registrations")?)?;
    origins.extend(sites(&rows("directWidgets")?)?);
    Ok(layout::isolated_windows(
        &windows(&rows("windowEffects")?)?,
        &origins,
        outside,
        &names(&rows("shadows")?)?,
        &names(&rows("invalidWrites")?)?,
        &equivalent,
    ))
}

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
pub(super) struct WidgetRegistry(pub(super) Registry);

#[pymethods]
impl WidgetRegistry {
    #[new]
    pub(super) fn new(facts: &Bound<'_, PyAny>, extras: &Bound<'_, PyAny>) -> PyResult<Self> {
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
        data.registrations = sites(&rows("registrations")?)?;
        data.layout.windows = windows(&rows("windowEffects")?)?;
        for item in rows("broadcasts")?.try_iter()? {
            let row = item?;
            data.layout.broadcasts.push(Broadcast {
                name: row.get_item("name")?.extract()?,
                kind: row.get_item("kind")?.extract()?,
                chain: row.get_item("chain")?.extract()?,
            });
        }
        for item in rows("linkedControls")?.try_iter()? {
            let row = item?;
            let links = row.get_item(3)?;
            data.layout.anchors.push(Anchor {
                site: row.get_item(0)?.extract()?,
                kind: row.get_item(1)?.extract()?,
                borrowers: links.get_item(0)?.extract()?,
                copied: links.get_item(1)?.is_truthy()?,
            });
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
    fn anchor_types(
        &self,
        projected: Routes,
        raw: Routes,
        supported: &Bound<'_, PyAny>,
    ) -> PyResult<HashMap<String, Names>> {
        Ok(self.0.anchor_types(&projected, &raw, &names(supported)?))
    }
    fn broadcast_owner(
        &self,
        name: &str,
        owner: &str,
        kind: &str,
        startup: &Bound<'_, PyAny>,
        excluded: &Bound<'_, PyAny>,
        derived: bool,
    ) -> PyResult<bool> {
        Ok(self.0.broadcast_owner(
            name,
            owner,
            kind,
            &names(startup)?,
            &names(excluded)?,
            derived,
        ))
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
    module.add_function(wrap_pyfunction!(isolated_windows, module)?)?;
    audit::register(module)?;
    module.add_class::<ObjectEvidence>()?;
    module.add_class::<WidgetRegistry>()
}
