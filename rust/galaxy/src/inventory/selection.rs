//! Inventory planning happens before report rendering, so a forward unit
//! reference has exactly the same eligibility as a backward one.
use super::lifetime::{Disposition, Handles, Storage};
use super::policy::{Decision, Declarations, Field, Widget, Widgets};
use super::subscriptions::{Plan, Subscriptions, UnitSlots};
use crate::transfer::Routes;

pub enum Route {
    Handle(Disposition),
    Widget(Widget),
    Trigger(Plan),
}
pub struct Selected {
    pub kind: Option<String>,
    pub note: Option<String>,
    pub managed: bool,
    pub route: Option<Route>,
}

pub fn select(
    fields: &[Field],
    decl: &Declarations,
    widgets: &Widgets,
    handles: &Handles,
    events: &Subscriptions,
    overrides: Vec<(String, String)>,
) -> Result<(Vec<Selected>, Routes), String> {
    let decisions = decl.classify(fields, widgets, overrides)?;
    let mut selected = Vec::with_capacity(fields.len());
    let mut units = UnitSlots::default();
    for (
        field,
        Decision {
            kind,
            note,
            managed,
            widget,
        },
    ) in fields.iter().zip(decisions)
    {
        let route = kind
            .as_deref()
            .and_then(|kind| handles.select(decl, widgets, field, kind, managed))
            .map(Route::Handle)
            .or_else(|| widget.map(Route::Widget));
        if kind.as_deref() == Some("unit")
            && !matches!(
                route,
                Some(Route::Handle(Disposition {
                    storage: Storage::Excluded,
                    ..
                }))
            )
        {
            units.insert(field);
        }
        selected.push(Selected {
            kind,
            note,
            managed,
            route,
        });
    }
    let mut targets = Routes::new();
    for (field, row) in fields.iter().zip(&mut selected) {
        if row.route.is_some() || row.kind.as_deref() != Some("trigger") {
            continue;
        }
        if let Some(mut plan) = events.select(
            field,
            decl.expanded,
            decl.exports.contains(&field.path),
            &units,
        )? {
            targets.extend(plan.targets.drain());
            row.route = Some(Route::Trigger(plan));
        }
    }
    Ok((selected, targets))
}
