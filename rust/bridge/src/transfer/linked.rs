//! Project the Recovery ownership table once per constructor pass.
use super::{live_owners::names, selections::axes};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    linked::{Constraints, Edge, Fixed, Graph},
    writers::{Claim, Effects, Writers},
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
    fn writers(
        &self,
        facts: &Bound<'_, PyAny>,
        builders: Names,
        stock: Names,
        fixed: Fixed,
        wait_sites: &Bound<'_, PyAny>,
    ) -> PyResult<Vec<Claim>> {
        let mut plan = Writers {
            builders,
            stock,
            fixed,
            anchors: edges(facts, "relativeControls")?,
            ..Default::default()
        };
        let rows = |key: &str| facts.call_method1("get", (key, Vec::<String>::new()));
        for (key, sites) in [
            ("replacedControls", &mut plan.replacements),
            ("seatMeters", &mut plan.seat_meters),
        ] {
            for site in rows(key)?.try_iter()? {
                sites.insert(site?.extract()?);
            }
        }
        for pair in rows("exclusiveSeats")?.try_iter()? {
            let pair = pair?;
            if pair.len()? != 2 {
                continue;
            }
            let i: usize = pair.get_item(0)?.extract()?;
            let j: usize = pair.get_item(1)?.extract()?;
            plan.seat_pairs.insert((i.min(j), i.max(j)));
        }
        for item in rows("controlEffects")?.try_iter()? {
            let item = item?;
            let name: String = item.get_item(0)?.extract()?;
            if !self.0.paths.contains_key(&name) {
                continue;
            }
            plan.effects.entry(name).or_default().push(Effects {
                makers: item.get_item(1)?.extract()?,
                writes: names(&item.get_item(2)?)?,
                events: item.get_item(3)?.is_truthy()?,
                escaped: item.get_item(4)?.is_truthy()?,
                baseline: names(&item.get_item(5)?)?,
            });
        }
        let mut add = |row: &Bound<'_, PyAny>| -> PyResult<()> {
            let indices: Option<Vec<String>> = row.get_item(2)?.extract()?;
            plan.rows.push((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                indices.unwrap_or_default(),
            ));
            Ok(())
        };
        for row in rows("rawControls")?.try_iter()? {
            add(&row?)?;
        }
        for borrowed in rows("waitBorrows")?.try_iter()? {
            let borrowed = borrowed?;
            let row = borrowed.get_item(0)?;
            let id: usize = row.get_item(0)?.extract()?;
            let Some((field, _)) = self.0.sites.get(id) else {
                continue;
            };
            if !wait_sites.contains(field)? {
                continue;
            }
            let mut callers: Vec<String> = borrowed.get_item(1)?.extract()?;
            let mut found: Vec<String> = wait_sites.get_item(field)?.extract()?;
            callers.sort_unstable();
            found.sort_unstable();
            if !callers.is_empty() && found == callers {
                add(&row)?;
            }
        }
        plan.classify(&self.0).map_err(PyValueError::new_err)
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
