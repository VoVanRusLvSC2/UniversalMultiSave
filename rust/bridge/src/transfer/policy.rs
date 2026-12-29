//! Only adapt the existing map facts here. The same Rust policy handles
//! the GUI rows and script exports in declaration order.
use super::{names, selections::axes};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::inventory::policy::{self, Declarations, Field, Widget, Widgets};
use ums_galaxy::transfer::Routes;

#[pyfunction]
fn library_credential(path: &str, kind: &str) -> bool {
    policy::credential(path, kind)
}

fn declarations(
    input: &Bound<'_, PyAny>,
    life: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
) -> PyResult<Declarations> {
    let reference = input.getattr("other")?;
    let other = if reference.is_none() {
        None
    } else {
        let mut rows = std::collections::HashMap::new();
        for path in reference.try_iter()? {
            let path = path?;
            let entry = reference.get_item(&path)?;
            rows.insert(
                path.extract()?,
                (entry.get_item(0)?.extract()?, axes(&entry.get_item(1)?)?),
            );
        }
        Some(rows)
    };
    let mut pins = Routes::new();
    let mapping = input.getattr("pins")?;
    for path in mapping.try_iter()? {
        let path = path?;
        pins.insert(path.extract()?, mapping.get_item(&path)?.str()?.extract()?);
    }
    Ok(Declarations {
        expanded: input.getattr("expanded")?.is_truthy()?,
        exports: names(input, "script_paths")?,
        named: names(input, "named")?,
        pins,
        unused: names(input, "unused")?,
        unused_banks: names(scripts, "unused_banks")?,
        other,
        owners: input.getattr("owners")?.extract()?,
        private: names(scripts, "private_phases")?,
        stock: names(input, "stock")?,
        hints: input.getattr("hints")?.extract()?,
        goals: names(life, "goals")?,
        retire_goals: life.getattr("destroyed_all")?.contains("Objective")?,
    })
}

fn widgets(input: &Bound<'_, PyAny>, scripts: &Bound<'_, PyAny>) -> PyResult<Widgets> {
    let reset = input.getattr("ui_retirement")?;
    Ok(Widgets {
        external: scripts.getattr("external_widgets")?.extract()?,
        guarded: scripts.getattr("guarded_widgets")?.extract()?,
        owned: scripts.getattr("widgets")?.extract()?,
        scalar: names(scripts, "scalar_widgets")?,
        shells: names(input, "shell_claims")?,
        images: names(input, "image_recipes")?,
        art: names(input, "art_windows")?,
        builders: names(input, "builders")?,
        private: names(input, "private")?,
        include_names: names(scripts, "include_names")?,
        sentinel: scripts.getattr("sentinel_reads")?.extract()?,
        dormant: scripts.getattr("dormant_widgets")?.extract()?,
        vacant: scripts.getattr("vacant_widgets")?.extract()?,
        registered: scripts.getattr("observed_widgets")?.extract()?,
        script_reset: reset.get_item("script")?.is_truthy()?,
        global_reset: reset.get_item("global_ui")?.is_truthy()?,
    })
}

type WidgetRow = (&'static str, Option<String>, Vec<String>);
type DecisionRow = (Option<String>, Option<String>, bool, Option<WidgetRow>);

fn widget_row(path: &str, kind: &str, route: Widget) -> WidgetRow {
    let notes = route.report(path, kind);
    let mut parent = None;
    let mode = match route {
        Widget::Image => "image",
        Widget::External => "external",
        Widget::Guarded(name) => {
            parent = Some(name);
            "guarded"
        }
        Widget::Builder => "builder",
        Widget::Isolated(true) => "live",
        Widget::Isolated(false) => "included",
        Widget::Sentinel(_) => "sentinel",
        Widget::Dormant(_) => "dormant",
        Widget::Vacant => "vacant",
        Widget::Registered => "registered",
        Widget::ScriptLifetime | Widget::GlobalLifetime => "unsupported",
        Widget::Grid => "grid",
    };
    (mode, parent, notes)
}

#[pyfunction]
fn classify_fields(
    rows: &Bound<'_, PyAny>,
    decl: &Bound<'_, PyAny>,
    life: &Bound<'_, PyAny>,
    ui: &Bound<'_, PyAny>,
) -> PyResult<Vec<DecisionRow>> {
    let scripts = decl.getattr("scripts")?;
    let policy = declarations(decl, life, &scripts)?;
    let widgets = widgets(ui, &scripts)?;
    let mut fields = Vec::new();
    for row in rows.try_iter()? {
        let row = row?;
        fields.push(Field {
            path: row.get_item(0)?.extract()?,
            kind: row.get_item(1)?.extract()?,
            axes: axes(&row.get_item(2)?)?,
        });
    }
    let manual = decl
        .getattr("manual")?
        .call_method0("items")?
        .try_iter()?
        .map(|pair| pair?.extract())
        .collect::<PyResult<_>>()?;
    let decisions = policy
        .classify(&fields, &widgets, manual)
        .map_err(PyValueError::new_err)?;
    Ok(fields
        .iter()
        .zip(decisions)
        .map(|(field, decision)| {
            let widget = decision.widget.map(|route| {
                widget_row(
                    &field.path,
                    decision.kind.as_deref().unwrap_or_default(),
                    route,
                )
            });
            (decision.kind, decision.note, decision.managed, widget)
        })
        .collect())
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(library_credential, module)?)?;
    module.add_function(wrap_pyfunction!(classify_fields, module)?)?;
    Ok(())
}
