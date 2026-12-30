//! Project resolved field and widget plans onto the native phase barriers.
mod discovery;
mod dispatch;
mod listeners;
mod modules;
pub(crate) mod order;
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    closing::{self, Closing},
    lifecycle::{self, Hooks},
    names as locals,
    phases::Setup,
    user_fields::{self, Field},
    Names, Routes,
};

#[pyclass(frozen, module = "_ums_native")]
pub(crate) struct TransferSetup(pub(crate) Setup, pub(crate) Closing);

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
#[pymethods]
impl TransferSetup {
    #[new]
    pub(crate) fn new(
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
        let scripts = layout.getattr("scripts")?;
        let mut circles = vec![];
        for item in scripts
            .getattr("circle_events")?
            .call_method0("items")?
            .try_iter()?
        {
            let item = item?;
            circles.push((
                item.get_item(0)?.extract()?,
                item.get_item(1)?.get_item(0)?.str()?.extract()?,
            ));
        }
        let closing = Closing {
            copies: ui.getattr("copies")?.extract()?,
            fields: layout.getattr("user_rows")?.extract()?,
            circles,
            local: keys(&scripts.getattr("local_events")?)?
                .into_iter()
                .collect(),
            unions: keys(&scripts.getattr("union_events")?)?
                .into_iter()
                .collect(),
            batches: scripts.getattr("region_batches")?.len()?,
            units: events.getattr("event_units")?.extract()?,
            labels: layout.getattr("labels")?.extract()?,
        };
        Ok(Self(
            Setup {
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
            },
            closing,
        ))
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
}
#[pyfunction]
fn copy_statement(action: &str, dest: &str, src: &str) -> PyResult<String> {
    closing::copy(action, dest, src).map_err(PyValueError::new_err)
}
#[pyfunction]
fn user_routine(kind: &str, codec: &str) -> String {
    user_fields::routine(kind, codec)
}
#[pyfunction]
fn user_calls(rows: Vec<Field>, mode: u8) -> Vec<String> {
    user_fields::calls(&rows, mode)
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
fn field_counts(rows: Vec<String>) -> PyResult<std::collections::BTreeMap<String, usize>> {
    lifecycle::field_counts(&rows).map_err(PyValueError::new_err)
}
#[pyfunction]
fn handler_phase(
    clocks: &str,
    events: bool,
    workers: bool,
    camera: bool,
    notes: &str,
) -> PyResult<(String, String, Hooks)> {
    let phase = lifecycle::handlers(clocks, events, workers, camera, notes)
        .map_err(PyValueError::new_err)?;
    Ok((phase.early, phase.late, phase.hooks))
}
#[pyfunction]
fn bind_lifecycle(source: &str, hooks: Hooks) -> PyResult<String> {
    lifecycle::bind(source, hooks).map_err(PyValueError::new_err)
}
#[pyfunction(signature=(lines, report, inline))]
fn finish_fields(
    lines: Vec<String>,
    report: Vec<String>,
    inline: Option<Hooks>,
) -> PyResult<(String, String)> {
    lifecycle::finish(lines, report, inline).map_err(PyValueError::new_err)
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(copy_statement, module)?)?;
    module.add_function(wrap_pyfunction!(user_calls, module)?)?;
    module.add_function(wrap_pyfunction!(user_routine, module)?)?;
    module.add("USER_CODECS", user_fields::CODECS.to_vec())?;
    discovery::register(module)?;
    dispatch::register(module)?;
    modules::register(module)?;
    listeners::register(module)?;
    module.add_class::<TransferSetup>()?;
    module.add_function(wrap_pyfunction!(field_counts, module)?)?;
    module.add_function(wrap_pyfunction!(handler_phase, module)?)?;
    module.add_function(wrap_pyfunction!(bind_lifecycle, module)?)?;
    module.add_function(wrap_pyfunction!(finish_fields, module)?)?;
    module.add_function(wrap_pyfunction!(field_labels, module)?)?;
    module.add_function(wrap_pyfunction!(rename_fields, module)?)?;
    Ok(())
}
