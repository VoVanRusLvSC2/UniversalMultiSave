//! Project the Recovery ownership table once per constructor pass.
use super::selections::axes;
use pyo3::prelude::*;
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    linked::{Constraints, Edge, Fixed, Graph},
    Names, Routes,
};

#[pyclass(frozen, module = "_ums_native")]
struct LinkedControls(Graph);

fn pair(row: &Bound<'_, PyAny>) -> PyResult<Edge> {
    Ok((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?))
}
fn edges(facts: &Bound<'_, PyAny>, key: &str) -> PyResult<Vec<Edge>> {
    if !facts.contains(key)? {
        return Ok(vec![]);
    }
    facts
        .get_item(key)?
        .try_iter()?
        .map(|record| pair(&record?))
        .collect()
}

#[pymethods]
impl LinkedControls {
    #[new]
    fn new(
        facts: &Bound<'_, PyAny>,
        owners: Routes,
        paths: Routes,
        dims: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let mut graph = Graph {
            owners,
            paths,
            ..Default::default()
        };
        if facts.contains("widgetOwners")? {
            for site in facts.get_item("widgetOwners")?.try_iter()? {
                let site = site?;
                graph
                    .sites
                    .push((site.get_item(0)?.extract()?, site.get_item(1)?.extract()?));
            }
        }
        if facts.contains("linkedControls")? {
            for link in facts.get_item("linkedControls")?.try_iter()? {
                let link = link?;
                let (index, kind) = pair(&link)?;
                let selectors = link.get_item(2)?.extract()?;
                let uses = link.get_item(3)?;
                graph.links.push((
                    index,
                    kind,
                    selectors,
                    (uses.get_item(0)?.extract()?, uses.get_item(1)?.extract()?),
                ));
            }
        }
        for item in dims.call_method0("items")?.try_iter()? {
            let item = item?;
            graph
                .dimensions
                .insert(item.get_item(0)?.extract()?, axes(&item.get_item(1)?)?);
        }
        Ok(Self(graph))
    }
    fn fixed(&self, eligible: Names, edges: &Bound<'_, PyAny>) -> PyResult<Fixed> {
        let mut links = vec![];
        for item in edges.try_iter()? {
            let item = item?;
            let (index, name) = pair(&item)?;
            links.push((index, name, item.get_item(2)?.extract()?));
        }
        Ok(self.0.fixed(&eligible, links))
    }
    fn resolve(
        &self,
        facts: &Bound<'_, PyAny>,
        raw: Routes,
        selected: Routes,
        builders: Names,
        fixed: Fixed,
    ) -> PyResult<BTreeMap<String, String>> {
        let rules = Constraints {
            selected,
            builders,
            fixed,
            anchors: edges(facts, "relativeControls")?,
            named: edges(facts, "namedAnchors")?.into_iter().collect(),
        };
        Ok(self.0.resolve(&rules, raw).into_iter().collect())
    }
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<LinkedControls>()
}
