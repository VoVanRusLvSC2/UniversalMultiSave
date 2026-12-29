//! Only adapt the existing map facts here. The same Rust policy handles
//! the GUI rows and script exports in declaration order.
use super::{names, selections::axes};
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::inventory::lifetime::{Disposition, Handles, Storage, Vision};
use ums_galaxy::inventory::policy::{self, Declarations, Field, Widget, Widgets};
use ums_galaxy::inventory::{
    selection::{self, Route},
    subscriptions::{Binding, Plan},
};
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

pub(super) type RouteRow = (&'static str, Option<String>, Vec<String>);
type DecisionRow = (Option<String>, Option<String>, Option<RouteRow>);

fn handles(
    decl: &Bound<'_, PyAny>,
    life: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
) -> PyResult<Handles> {
    let window = life.getattr("timer_ui")?;
    let mut facts = Handles {
        destroyed: names(life, "destroyed")?,
        destroyed_all: names(life, "destroyed_all")?,
        empty: life.getattr("empty_handles")?.extract()?,
        reset: life.getattr("reset_members")?.extract()?,
        idle: window.getattr("idle")?.extract()?,
        bindings: decl.getattr("managed_fields")?.extract()?,
        units: names(decl, "unit_fields")?,
        unit_handles: scripts.getattr("unit_handles")?.extract()?,
        literals: names(scripts, "literal_handles")?,
        areas: names(scripts, "area_aliases")?,
        markers: names(scripts, "verified_markers")?,
        ..Default::default()
    };
    let recipes = window.getattr("recipes")?;
    for key in recipes.try_iter()? {
        let key = key?;
        if recipes.get_item(&key)?.is_truthy()? {
            facts.recipes.insert(key.extract()?);
        }
    }
    let targets = scripts.getattr("static_refs")?;
    for key in targets.try_iter()? {
        let key = key?;
        facts
            .targets
            .insert(key.extract()?, targets.get_item(&key)?.len()?);
    }
    let vision = scripts.getattr("vision_recipes")?;
    for key in vision.try_iter()? {
        let key = key?;
        let recipe = vision.get_item(&key)?;
        let role = if recipe.eq(0)? {
            Vision::Empty
        } else if recipe.eq(1)? {
            Vision::World
        } else {
            Vision::Fixed
        };
        facts.vision.insert(key.extract()?, role);
    }
    for row in scripts.getattr("vision_grids")?.try_iter()? {
        let row = row?;
        if row.get_item(2)?.is_truthy()? {
            facts.grids.insert(row.get_item(0)?.extract()?);
        }
    }
    Ok(facts)
}

fn handle_row(disposition: Disposition) -> RouteRow {
    let mut dependency = None;
    let mode = match disposition.storage {
        Storage::Absent => "absent",
        Storage::Derived(value) => {
            dependency = Some(value);
            "derived"
        }
        Storage::AreaAlias => "area_alias",
        Storage::Reference => "reference",
        Storage::Excluded => "excluded",
    };
    (mode, dependency, disposition.notes)
}

fn widget_row(path: &str, kind: &str, route: Widget) -> RouteRow {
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

fn trigger_row(plan: Plan) -> RouteRow {
    let (mode, callback) = match plan.binding {
        Binding::Immediate(value) => ("immediate", Some(value)),
        Binding::Fixed(value) => ("fixed_trigger", Some(value)),
        Binding::Tick(value) => ("tick", Some(value)),
        Binding::Factory(value) => ("factory", Some(value)),
        Binding::Unresolved => ("unresolved", None),
        Binding::Destroyed => ("excluded", None),
    };
    (mode, callback, plan.notes)
}

#[pyfunction]
fn classify_fields(
    rows: &Bound<'_, PyAny>,
    decl: &Bound<'_, PyAny>,
    life: &Bound<'_, PyAny>,
    ui: &Bound<'_, PyAny>,
    events: &Bound<'_, PyAny>,
    regions: &Bound<'_, PyAny>,
) -> PyResult<(Vec<DecisionRow>, Routes)> {
    let scripts = decl.getattr("scripts")?;
    let policy = declarations(decl, life, &scripts)?;
    let widgets = widgets(ui, &scripts)?;
    let lifetimes = handles(decl, life, &scripts)?;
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
    let subscriptions = super::bindings::project(events, &scripts)?;
    let facts = selection::Facts {
        declarations: policy,
        widgets,
        handles: lifetimes,
        events: subscriptions,
        values: super::values::values(life, &scripts)?,
        regions: super::values::regions(regions, &scripts)?,
    };
    let (decisions, targets) = facts
        .select(&fields, manual)
        .map_err(PyValueError::new_err)?;
    let output = fields
        .iter()
        .zip(decisions)
        .map(|(field, decision)| {
            let route = decision.route.map(|route| match route {
                Route::Widget(w) => {
                    widget_row(&field.path, decision.kind.as_deref().unwrap_or_default(), w)
                }
                Route::Handle(h) => handle_row(h),
                Route::Trigger(t) => trigger_row(t),
                Route::Region(r) => super::values::region_row(r),
                Route::Value(v) => super::values::value_row(v),
            });
            (decision.kind, decision.note, route)
        })
        .collect();
    Ok((output, targets))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(library_credential, module)?)?;
    module.add_function(wrap_pyfunction!(classify_fields, module)?)?;
    Ok(())
}
