//! Adapt Recovery's heterogeneous records once per source. Only report
//! generation needs the diagnostic annotations and unclaimed cursor reads.
use super::{names, WidgetRegistry};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::registry::audit::{unique_indices, Audit};

#[pyfunction]
fn unique_effects(rows: &Bound<'_, PyAny>) -> PyResult<Vec<usize>> {
    let keys = rows
        .try_iter()?
        .map(|row| row?.get_item(0)?.extract())
        .collect::<PyResult<_>>()?;
    Ok(unique_indices(keys))
}

#[pyclass(frozen, module = "_ums_native")]
struct WidgetAudit(Audit);

#[pymethods]
impl WidgetAudit {
    #[new]
    #[pyo3(signature=(facts, payload, source=None))]
    fn new(facts: &Bound<'_, PyAny>, payload: &str, source: Option<&str>) -> PyResult<Self> {
        let mut audit = Audit::new(payload, source).map_err(PyValueError::new_err)?;
        for route in [
            "linkedControls",
            "registeredLists",
            "registeredEdits",
            "dispatchControls",
            "flowControls",
        ] {
            for row in facts
                .call_method1("get", (route, Vec::<String>::new()))?
                .try_iter()?
            {
                let first = row?.get_item(0)?;
                let site = if matches!(route, "dispatchControls" | "flowControls") {
                    first.get_item(0)?
                } else {
                    first
                };
                audit.candidate(site.extract()?, route);
            }
        }
        Ok(Self(audit))
    }

    fn private_names(
        &self,
        registry: &WidgetRegistry,
        roots: &Bound<'_, PyAny>,
    ) -> PyResult<Vec<(String, String)>> {
        Ok(self
            .0
            .private_names(&registry.0, &names(roots)?)
            .into_iter()
            .collect())
    }

    fn describe(&self, registry: &WidgetRegistry, kind: &str, name: &str) -> String {
        self.0.describe(&registry.0, kind, name).to_string()
    }
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(unique_effects, module)?)?;
    module.add_class::<WidgetAudit>()
}
