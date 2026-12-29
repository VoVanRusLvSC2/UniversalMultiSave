//! Project host facts into the native transfer pipeline. A scalar row never
//! crosses the Python boundary, even in a multidimensional table.
use super::{names, registered, selections, shared, surface, widgets, Lines, TransferPlan};
use crate::phases::{order::FieldOrder, TransferSetup};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::{
    pipeline::{Field, Pipeline, Schedule, Site},
    router::Route,
    shared::Pass,
    Output, Phase,
};

struct Inputs<'a, 'py> {
    layout: &'a Bound<'py, PyAny>,
    ui: &'a Bound<'py, PyAny>,
    world: &'a Bound<'py, PyAny>,
    graph: Bound<'py, PyAny>,
    backend: TransferPlan,
}

impl Inputs<'_, '_> {
    fn schedule(&self) -> PyResult<Schedule> {
        let order = FieldOrder::new(self.layout, self.ui)?;
        let mut fields = Vec::new();
        for row in self.layout.getattr("rows")?.try_iter()? {
            let row = row?;
            fields.push(Field {
                path: row.get_item(0)?.extract()?,
                kind: row.get_item(1)?.extract()?,
                axes: selections::axes(&row.get_item(2)?)?,
            });
        }
        let branches =
            if !order.prepare.is_empty() && self.graph.getattr("branch_runs")?.is_truthy()? {
                let paths = order
                    .prepare
                    .iter()
                    .map(|&i| fields[i].path.clone())
                    .collect();
                widgets::branch_repairs(paths, &self.graph)?
            } else {
                Default::default()
            };
        Ok(Schedule {
            fields,
            common: order.common,
            prepare: order.prepare,
            bounds: order.bounds,
            branches,
            live: names(self.ui, "live_links")?,
            images: names(&self.graph, "image_cells")?,
        })
    }

    fn shared(&self, site: &Site) -> PyResult<Output> {
        let row = site.row;
        let recipes = self.ui.getattr("shared_recipes")?;
        let width = row
            .axes
            .first()
            .map(|(_, n)| n.parse::<usize>())
            .transpose()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let program = shared::projection(&recipes, &row.path)?;
        let emit = |pass, track| {
            program
                .emit(&row.path, &row.kind, width, pass, track)
                .map_err(PyValueError::new_err)
        };
        let mut out = Output::default();
        if row.phase == Phase::Prepare
            && recipes.is_truthy()?
            && recipes.getattr("stock")?.contains(&row.path)?
        {
            out.readback.push(emit(Pass::Readback, false)?);
        }
        let phase = match row.phase {
            Phase::Prepare => Pass::Prepare,
            Phase::Refresh => Pass::Refresh,
            Phase::Save => Pass::Save,
            Phase::Restore => Pass::Restore,
        };
        out.code = emit(phase, self.backend.1.widgets.index)?;
        Ok(out)
    }

    fn widget(&self, site: Site, code: String) -> PyResult<Output> {
        let row = site.row;
        let mut out = match site.route {
            Route::Shared => return self.shared(&site),
            Route::Registered | Route::IndexGrid => {
                registered::registered_widget(&site, self.layout, self.ui)?
            }
            Route::Prepare | Route::Control | Route::Window => {
                surface::surface_widget(&self.backend, row, self.ui, self.world, site.key)?
            }
            Route::Alias => {
                let alias = self.ui.getattr("aliases")?.get_item(&row.path)?;
                let (code, checks) = selections::plan(&alias)?
                    .transfer(
                        row.phase,
                        &row.field,
                        &row.axes,
                        site.key,
                        &self.backend.0.conflicts,
                    )
                    .map_err(PyValueError::new_err)?;
                Output {
                    code,
                    checks,
                    ..Default::default()
                }
            }
            Route::Native => Output {
                code,
                ..Default::default()
            },
            Route::Skip | Route::Inline(_) => {
                return Err(PyValueError::new_err("unexpected inline widget"))
            }
        };
        if site.live {
            let (code, checks) = widgets::live_control(row, &out.code, site.key, self.ui)?;
            out.code = code;
            out.checks.extend(checks);
        }
        if site.image {
            let cells = self
                .graph
                .getattr("image_cells")?
                .get_item(&row.path)?
                .extract()?;
            let defaults = self
                .graph
                .getattr("image_defaults")?
                .call_method1("get", (&row.path,))?
                .extract()?;
            let (code, checks, readback) = widgets::image_cells(
                cells,
                &row.path,
                &row.field,
                row.save(),
                &out.code,
                defaults,
            );
            out.code = code;
            out.checks.extend(checks);
            out.readback.extend(readback);
        }
        Ok(out)
    }
}

#[pyfunction]
fn compile_transfer<'py>(
    layout: &Bound<'py, PyAny>,
    ui: &Bound<'py, PyAny>,
    world: &Bound<'py, PyAny>,
    events: &Bound<'py, PyAny>,
    output: &Bound<'py, PyAny>,
    lines: &Bound<'py, PyAny>,
    probes: (Lines, Lines),
) -> PyResult<TransferSetup> {
    let setup = TransferSetup::new(layout, ui, world, events)?;
    let inputs = Inputs {
        layout,
        ui,
        world,
        graph: ui.getattr("graph")?,
        backend: TransferPlan::new(layout, ui, world, events)?,
    };
    let schedule = inputs.schedule()?;
    let pipeline = Pipeline {
        schedule: &schedule,
        setup: &setup.0,
        closing: &setup.1,
        plan: &inputs.backend.0,
        router: &inputs.backend.1,
    };
    let links = output.getattr("position_links")?;
    let initial = links.len()?;
    let mut result = pipeline
        .compile(links.extract()?, probes.0, probes.1, |site, code| {
            inputs.widget(site, code).map_err(|e| e.to_string())
        })
        .map_err(PyValueError::new_err)?;
    // Publish only after all phases succeeded, never a partial function.
    lines.call_method1("extend", (result.lines,))?;
    output
        .getattr("checks")?
        .call_method1("extend", (result.checks,))?;
    output
        .getattr("report")?
        .call_method1("extend", (result.report,))?;
    output
        .getattr("stock_checks")?
        .call_method1("extend", (result.readback,))?;
    links.call_method1("extend", (result.links.split_off(initial),))?;
    Ok(setup)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(compile_transfer, module)?)?;
    Ok(())
}
