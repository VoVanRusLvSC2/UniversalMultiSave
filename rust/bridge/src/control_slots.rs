//! Adapt Recovery's cached source projections without serializing whole ASTs.

use pyo3::prelude::*;
use ums_galaxy::frames::control_slots::Registry;

#[pyclass(frozen)]
pub(crate) struct FrameControls(pub(crate) Registry);

#[pymethods]
impl FrameControls {
    #[staticmethod]
    fn collect(sources: Vec<String>, index: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut registry = Registry::default();
        if !sources.iter().any(|text| text.contains("DialogControl")) {
            return Ok(Self(registry));
        }
        for source in sources {
            let tree = index.call1((source,))?;
            if tree.get_item("errors")?.is_truthy()? {
                return Ok(Self(Registry::default()));
            }
            for f in tree.get_item("functions")?.try_iter()? {
                let name: String = f?.get_item(2)?.extract()?;
                if name.contains("Dialog") {
                    registry.shadowed.insert(name);
                }
            }
            if !tree.contains("widgets")? {
                continue;
            }
            let facts = tree.get_item("widgets")?;
            if facts.contains("invalidWrites")? {
                registry.reject(facts.get_item("invalidWrites")?.extract()?);
            }
            for source in ["registrations", "directWidgets"] {
                if !facts.contains(source)? {
                    continue;
                }
                for row in facts.get_item(source)?.try_iter()? {
                    let row = row?;
                    registry.record(
                        row.get_item(0)?.extract()?,
                        &row.get_item(1)?.extract::<String>()?,
                    );
                }
            }
        }
        Ok(Self(registry))
    }

    #[getter]
    fn controls(&self) -> Vec<String> {
        self.0.controls().cloned().collect()
    }
}
