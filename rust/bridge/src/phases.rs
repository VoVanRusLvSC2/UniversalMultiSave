//! Project resolved field and widget plans onto the native phase barriers.
mod order;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{names as locals, phases::Setup, Names, Phase, Routes};

#[pyclass(frozen, module = "_ums_native")]
struct TransferSetup(Setup);

fn keys(seq: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    seq.try_iter()?
        .map(|entry| entry?.extract::<String>())
        .collect()
}
fn column(seq: &Bound<'_, PyAny>, index: i32) -> PyResult<Vec<String>> {
    seq.try_iter()?
        .map(|entry| entry?.get_item(index)?.extract::<String>())
        .collect()
}
type Prefix = (Vec<String>, usize, Routes);
#[pymethods]
impl TransferSetup {
    #[new]
    fn new(
        layout: &Bound<'_, PyAny>,
        ui: &Bound<'_, PyAny>,
        world: &Bound<'_, PyAny>,
        events: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let graph = ui.getattr("graph")?;
        let recipes = ui.getattr("shared_recipes")?;
        let retired = if recipes.is_truthy()? {
            Some(
                recipes
                    .getattr("retired")?
                    .call_method0("items")?
                    .try_iter()?
                    .map(|row| row?.extract::<(String, String)>())
                    .collect::<PyResult<_>>()?,
            )
        } else {
            None
        };
        let mut siblings = vec![];
        let scalar = ui.getattr("scalar")?;
        for (i, group) in layout
            .getattr("scripts")?
            .getattr("delayed_siblings")?
            .try_iter()?
            .enumerate()
        {
            let paths = keys(&group?)?;
            let mut covered = true;
            for path in &paths {
                if !scalar.contains(path)? {
                    covered = false;
                    break;
                }
            }
            if covered {
                siblings.push((i, paths));
            }
        }
        let mut axes = 0;
        let mut sound_link = false;
        for row in layout.getattr("rows")?.try_iter()? {
            let row = row?;
            axes = axes.max(row.get_item(2)?.len()?);
            sound_link |= row.get_item(1)?.eq("soundlink")?;
        }
        let mut slots = 0;
        for alias in ui.getattr("aliases")?.call_method0("values")?.try_iter()? {
            slots = slots.max(alias?.getattr("dimensions")?.len()?);
        }
        Ok(Self(Setup {
            revision: layout
                .getattr("revision")?
                .extract::<Option<String>>()?
                .unwrap_or_default(),
            schema: layout.getattr("schema")?.extract()?,
            axes,
            slots,
            sound_link,
            retired,
            siblings,
            color_runs: layout.getattr("color_runs")?.is_truthy()?,
            sparse: layout.getattr("sparse")?.is_truthy()?,
            index_controls: layout.getattr("index_controls")?.is_truthy()?,
            branches: graph.getattr("branch_runs")?.is_truthy()?,
            shells: keys(&graph.getattr("panel_shells")?)?,
            family_history: graph.getattr("family_history")?.is_truthy()?,
            art_order: graph.getattr("art_history")?.len()? > 1,
            isolated_io: ui.getattr("isolated_io")?.is_truthy()?,
            hosts: column(&ui.getattr("hosts")?, -1)?,
            startup_arrays: ui.getattr("startup_arrays")?.is_truthy()?,
            tables: column(&events.getattr("tables")?, 0)?,
            motion: world.getattr("motion")?.is_truthy()?,
            visuals: world.getattr("visuals")?.is_truthy()?,
            table_visuals: world.getattr("table_visuals")?.is_truthy()?,
            boards: world.getattr("track_boards")?.is_truthy()?,
            cinema: world.getattr("cinema")?.is_truthy()?,
            ai: world.getattr("ai")?.is_truthy()?,
        }))
    }
    fn header(&self, action: &str) -> PyResult<Prefix> {
        let phase = Phase::parse(action).map_err(PyValueError::new_err)?;
        let header = self.0.header(phase).map_err(PyValueError::new_err)?;
        Ok((header.lines, header.links, header.repairs))
    }
    fn prepare(&self, stock: Vec<String>, shared: bool, labels: Routes) -> PyResult<String> {
        self.0
            .prepare(&stock, shared, &labels)
            .map_err(PyValueError::new_err)
    }
    fn validation(
        &self,
        checks: Vec<String>,
        labels: Routes,
        shared: bool,
        references: bool,
        vision: bool,
    ) -> PyResult<Vec<String>> {
        self.0
            .validation(checks, &labels, shared, references, vision)
            .map_err(PyValueError::new_err)
    }
    fn footer(&self, action: &str) -> PyResult<Vec<String>> {
        let phase = Phase::parse(action).map_err(PyValueError::new_err)?;
        Ok(self.0.footer(phase))
    }
}
#[pyfunction]
fn field_labels(roots: &Bound<'_, PyAny>, code: &str) -> PyResult<Routes> {
    let roots: Names = keys(roots)?.into_iter().collect();
    locals::labels(&roots, code).map_err(PyValueError::new_err)
}
#[pyfunction]
fn rename_fields(lines: Vec<String>, labels: Routes) -> PyResult<Vec<String>> {
    lines
        .into_iter()
        .map(|line| locals::rename(&line, &labels).map_err(PyValueError::new_err))
        .collect()
}
#[pyfunction]
fn prune_fields(mut lines: Vec<String>) -> PyResult<Vec<String>> {
    ums_galaxy::transfer::validation::prune(&mut lines).map_err(PyValueError::new_err)?;
    Ok(lines)
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<order::FieldOrder>()?;
    module.add_class::<TransferSetup>()?;
    module.add_function(wrap_pyfunction!(prune_fields, module)?)?;
    module.add_function(wrap_pyfunction!(field_labels, module)?)?;
    module.add_function(wrap_pyfunction!(rename_fields, module)?)?;
    Ok(())
}
