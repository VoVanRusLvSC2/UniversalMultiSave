//! Project the selected field only. Keep the saved code, checks and report in
//! the same order as the transfer plan, including callbacks for stock slots.
use super::{Lines, TransferPlan};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::Row;
use ums_galaxy::transfer::{
    surface::{self, Control, Dialog, Frame, Panel, Position},
    Output, Phase,
};

struct Facts<'a, 'py> {
    ui: &'a Bound<'py, PyAny>,
    graph: Bound<'py, PyAny>,
    path: &'a str,
}
fn strings(value: &Bound<'_, PyAny>) -> PyResult<Lines> {
    value.try_iter()?.map(|v| v?.str()?.extract()).collect()
}
fn pair(value: &Bound<'_, PyAny>) -> PyResult<(String, String)> {
    Ok((
        value.get_item(0)?.str()?.extract()?,
        value.get_item(1)?.str()?.extract()?,
    ))
}
impl<'py> Facts<'_, 'py> {
    fn ui(&self, key: &str) -> PyResult<bool> {
        self.ui.getattr(key)?.contains(self.path)
    }
    fn has(&self, key: &str) -> PyResult<bool> {
        self.graph.getattr(key)?.contains(self.path)
    }
    fn value(&self, key: &str) -> PyResult<Bound<'py, PyAny>> {
        self.ui.getattr(key)?.get_item(self.path)
    }
    fn fact(&self, key: &str) -> PyResult<Bound<'py, PyAny>> {
        self.graph.getattr(key)?.get_item(self.path)
    }
    fn optional(&self, key: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.has(key)?.then(|| self.fact(key)).transpose()
    }
    fn text(&self, key: &str) -> PyResult<Option<String>> {
        self.optional(key)?.map(|v| v.str()?.extract()).transpose()
    }
    fn members(&self, key: &str) -> PyResult<Option<Lines>> {
        self.optional(key)?.map(|v| strings(&v)).transpose()
    }

    fn dialog(&self) -> PyResult<Dialog> {
        let art = self.has("art_history")?;
        let first_art = if art {
            let history = self.graph.getattr("art_history")?;
            history.len()? > 1
                && strings(&history)?
                    .iter()
                    .min()
                    .is_some_and(|s| s == self.path)
        } else {
            false
        };
        Ok(Dialog {
            paired: self
                .ui("paired")?
                .then(|| self.value("paired")?.extract())
                .transpose()?,
            seat_pair: self
                .ui("seat_pairs")?
                .then(|| self.value("seat_pairs")?.extract())
                .transpose()?,
            window: self.has("windows")?,
            atomic: self.members("atomic_windows")?,
            once: self.text("once_windows")?,
            image_window: self.has("image_windows")?,
            builder: self.ui("builders")?,
            private: self.ui("private")?,
            reset: self.ui("reset_parents")?,
            art,
            first_art,
            builder_surface: self.has("builder_surfaces")?,
            parked: self.has("parked_windows")?,
            staged: None,
            panels: Default::default(),
            conditional: self.members("conditional_children")?.unwrap_or_default(),
            private_children: self.members("private_windows")?,
            fixed_cell: self
                .optional("fixed_cells")?
                .as_ref()
                .map(pair)
                .transpose()?,
            fixed: self.has("fixed_windows")?,
        })
    }

    fn position(&self) -> PyResult<Position> {
        let profile = self.has("profiles")?;
        let decoration = self.ui("decorations")?;
        let sample = self.text("samples")?;
        Ok(Position {
            absolute: self.has("absolute_layouts")?,
            cursor: self.text("cursor_owners")?,
            grid: self.text("grid_anchors")?,
            named: self
                .optional("named_anchors")?
                .as_ref()
                .map(pair)
                .transpose()?,
            host: self.text("scalar_hosts")?,
            panel: self
                .optional("panel_routes")?
                .as_ref()
                .map(pair)
                .transpose()?,
            fixed: self.text("fixed_meters")?,
            owner: if profile || decoration {
                self.value("live_links")?.extract()?
            } else {
                String::new()
            },
            native: if profile || decoration || (sample.is_some() && !self.ui("children")?) {
                self.value("raw_controls")?.extract()?
            } else {
                String::new()
            },
            sample,
            profile,
            decoration: if decoration {
                Some(ums_galaxy::transfer::owners::decoration_guard(
                    &self.value("decorations")?.extract::<String>()?,
                ))
            } else {
                None
            },
            displaced: self.ui("displaced")?,
        })
    }

    fn panel(&self) -> PyResult<(String, Panel)> {
        let record = self.value("position_panels")?;
        let panel = if record.len()? > 2 {
            if record.len()? == 3 && record.get_item(2)?.eq("native")? {
                Panel::Native
            } else {
                Panel::Button
            }
        } else if record.get_item(1)?.is_truthy()? {
            Panel::Sized
        } else {
            Panel::Plain
        };
        Ok((record.get_item(0)?.extract()?, panel))
    }

    fn control(&self, save: bool) -> PyResult<Control> {
        let field = |key: &str| self.value(key)?.get_item(0)?.extract::<String>();
        let mut data = Control {
            parent: self
                .ui("children")?
                .then(|| field("children"))
                .transpose()?,
            worker: self
                .ui("image_recipes")?
                .then(|| self.value("image_recipes")?.extract())
                .transpose()?,
            ..Control::default()
        };
        if self.ui("frames")? {
            let mut frames = vec![];
            for frame in self.value("frames")?.try_iter()? {
                let frame = frame?;
                frames.push(Frame {
                    axes: strings(&frame.get_item(0)?)?,
                    kind: frame.get_item(1)?.extract()?,
                    layout: frame.get_item(2)?.extract()?,
                });
            }
            data.frames = Some(frames);
        }
        if !save {
            data.inherited = self.has("inherited_labels")?;
            data.transparent = self.ui("transparent")?;
            data.stage = self.ui("staged")?.then(|| field("staged")).transpose()?;
            return Ok(data);
        }
        data.journal = self.text("journal_lists")?;
        data.external = self.ui("external_layouts")?;
        data.panel = self
            .ui("position_panels")?
            .then(|| self.panel())
            .transpose()?;
        data.position = self
            .ui("positioned")?
            .then(|| self.position())
            .transpose()?;
        data.built = self.optional("built")?.map(|v| v.extract()).transpose()?;
        data.anchor = self.text("builder_anchors")?;
        data.scroll = self.has("scroll_labels")?;
        data.list = self
            .optional("builder_lists")?
            .map(|v| v.get_item(0)?.extract())
            .transpose()?;
        data.surface = self
            .ui("surface_plans")?
            .then(|| pair(&self.value("surface_plans")?))
            .transpose()?;
        data.passive = self.ui("passive")?;
        data.slot = self
            .optional("stock_slots")?
            .map(|v| v.call_method1("symbol", (self.path,))?.extract())
            .transpose()?;
        Ok(data)
    }
}

#[pyfunction]
#[pyo3(signature=(child,recipe,capture=None))]
fn worker_transfer(child: &str, recipe: (String, String), capture: Option<&str>) -> String {
    surface::worker_image(child, &recipe, capture)
}

pub(super) fn surface_widget(
    backend: &TransferPlan,
    row: &Row,
    ui: &Bound<'_, PyAny>,
    world: &Bound<'_, PyAny>,
    key_line: &str,
) -> PyResult<Output> {
    let plan = &backend.0;
    let path = &row.path;
    let facts = Facts {
        ui,
        graph: ui.getattr("graph")?,
        path,
    };
    let mut out = Output::default();
    match (row.kind.as_str(), row.phase) {
        ("timer", Phase::Prepare) => {
            out.code = surface::timer(plan, row, world.getattr("private_timers")?.contains(path)?)
        }
        ("TimerWindow", Phase::Prepare) => {
            let direct = world
                .getattr("direct_windows")?
                .call_method1("get", (path,))?
                .extract()?;
            out.code = surface::countdown(plan, row, direct).map_err(PyValueError::new_err)?;
        }
        ("Control", Phase::Prepare) => out = facts.control(false)?.prepare(plan, row),
        ("Control", Phase::Save) if plan.expanded => {
            out = facts
                .control(true)?
                .capture(plan, row, key_line)
                .map_err(PyValueError::new_err)?
        }
        ("Control", Phase::Restore) if plan.expanded => {}
        ("Dialog", phase)
            if phase != Phase::Refresh && (plan.expanded || phase == Phase::Restore) =>
        {
            out = facts
                .dialog()?
                .emit(plan, row)
                .map_err(PyValueError::new_err)?;
        }
        ("Dialog" | "Control", _) => out.code = surface::refresh(row, backend.1.widgets.index),
        _ => {
            return Err(PyValueError::new_err(format!(
                "unexpected surface route for {path}"
            )))
        }
    }
    Ok(out)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(worker_transfer, module)?)?;
    Ok(())
}
