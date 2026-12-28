//! Extract order constraints once. The common pass serves Refresh, Save and
//! Restore, while the parent and sibling pass is exclusive to Prepare.
use super::{column, keys};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::HashMap;
use ums_galaxy::transfer::{
    order::{Bounds, Order},
    Names,
};

#[pyclass(module = "_ums_native", frozen)]
pub(super) struct FieldOrder {
    common: Vec<usize>,
    prepare: Vec<usize>,
    bounds: Bounds,
}

#[pymethods]
impl FieldOrder {
    #[new]
    fn new(layout: &Bound<'_, PyAny>, ui: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut plan = Order::default();
        for row in layout.getattr("rows")?.try_iter()? {
            let row = row?;
            plan.rows
                .push((row.get_item(0)?.extract()?, row.get_item(1)?.extract()?));
        }
        let names =
            |seq: Bound<PyAny>| -> PyResult<Names> { Ok(keys(&seq)?.into_iter().collect()) };
        plan.aliases = names(ui.getattr("aliases")?)?;
        plan.derived = names(layout.getattr("derived")?)?;
        let (common, _) = plan.indices(false).map_err(PyValueError::new_err)?;
        if !layout.getattr("expanded")?.is_truthy()? {
            return Ok(Self {
                common,
                prepare: vec![],
                bounds: Bounds::new(),
            });
        }
        let scripts = layout.getattr("scripts")?;
        let graph = ui.getattr("graph")?;
        let shared = ui.getattr("shared_recipes")?;
        if shared.is_truthy()? {
            plan.shared = keys(&shared)?;
            plan.attached = keys(&shared.getattr("attached")?)?;
        }
        for site in ui.getattr("sites")?.try_iter()? {
            plan.presets.push(column(&site?.get_item(3)?, 0)?);
        }
        let rebuild = ui.getattr("rebuild")?;
        for name in keys(&rebuild)? {
            let recipe = rebuild.get_item(&name)?;
            let parent = recipe.get_item(0)?.extract::<String>()?;
            if !parent.is_empty() {
                plan.families
                    .insert(name, (parent, recipe.get_item(1)?.get_item(2)?.extract()?));
            }
        }
        for group in scripts.getattr("delayed_siblings")?.try_iter()? {
            plan.delayed.push(keys(&group?)?);
        }
        plan.scalar = names(ui.getattr("scalar")?)?;
        if graph.getattr("edges")?.is_truthy()? {
            for edge in graph
                .call_method0("dependencies")?
                .call_method0("items")?
                .try_iter()?
            {
                plan.owners.push(edge?.extract()?);
            }
        }
        if scripts.getattr("panel_templates")?.is_truthy()? {
            let slots = ui.getattr("widget_slots")?;
            for key in keys(&slots)? {
                let slot = slots.get_item(&key)?;
                let ordinal = slot.getattr("ordinal")?.extract::<i64>()?;
                if ordinal >= 0 {
                    plan.panels.insert(
                        key,
                        (slot.getattr("panel")?.get_item(0)?.extract()?, ordinal),
                    );
                }
            }
        }
        let mut windows: HashMap<String, usize> = HashMap::new();
        let groups = graph.getattr("layout_groups")?;
        for host in keys(&groups)? {
            let parent = graph
                .getattr("edges")?
                .get_item(&host)?
                .getattr("expression")?
                .extract::<String>()?;
            let i = *windows.entry(parent).or_insert_with(|| {
                plan.groups.push(vec![]);
                plan.groups.len() - 1
            });
            plan.groups[i].extend(keys(&groups.get_item(&host)?)?);
            plan.groups[i].push(host);
        }
        let images = graph.getattr("image_sequences")?;
        for sequence in images.call_method0("values")?.try_iter()? {
            plan.images.push(keys(&sequence?)?);
        }
        let (prepare, bounds) = plan.indices(true).map_err(PyValueError::new_err)?;
        Ok(Self {
            common,
            prepare,
            bounds,
        })
    }

    fn indices(&self, prepare: bool) -> (Vec<usize>, Bounds) {
        if prepare {
            (self.prepare.clone(), self.bounds.clone())
        } else {
            (self.common.clone(), Bounds::new())
        }
    }
}
