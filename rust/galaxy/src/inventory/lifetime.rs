//! Decide if a live handle may be dereferenced at all. Invariant null
//! slots still get a bank marker and readback. Unsupported lifetimes
//! never enter the generic serializer, even when their IDs look valid.
use super::policy::{Declarations, Field, Widgets};
use crate::transfer::{registry::layout::declaration, Names, Routes};
use std::collections::HashMap;

#[derive(Default)]
pub struct Handles {
    pub destroyed: Names,
    pub destroyed_all: Names,
    pub empty: Routes,
    pub reset: Routes,
    pub idle: HashMap<String, (String, String)>,
    pub recipes: Names,
    pub bindings: HashMap<String, (String, String, String)>,
    pub units: Names,
    pub unit_handles: Routes,
    pub literals: Names,
    pub targets: HashMap<String, usize>,
    pub areas: Names,
    pub markers: Names,
    pub vision: HashMap<String, Vision>,
    pub grids: Names,
}

#[derive(Clone, Copy)]
pub enum Vision {
    Owned,
    Empty,
    World,
    Fixed,
}

#[derive(Debug, PartialEq)]
pub enum Storage {
    Excluded,
    Absent,
    Derived(String),
    Reference,
    AreaAlias,
}
#[derive(Debug)]
pub struct Disposition {
    pub storage: Storage,
    pub notes: Vec<String>,
}

pub fn vision_label(recipe: Option<&Vision>, grid: bool) -> Option<&'static str> {
    if matches!(recipe, Some(Vision::Empty)) {
        return Some(
                    "Verified empty vision field. No source or record escape. Null required on capture and load.",
                );
    }
    if grid {
        let label = match recipe {
                    Some(Vision::Owned) => "Owned vision source. Constructor, retirement, mapped owner, geometry and aliases checked.",
                    Some(Vision::World) => "Whole-map region source. Sparse aliases, mapped owner and enabled journal checked.",
                    Some(_) => "Fixed region source. Sparse aliases, placed identity, mapped owner and enabled journal checked.",
                    None => "Named region source. Sparse aliases, placed identity, mapped owner and enabled journal checked.",
                };
        return Some(label);
    }
    None
}

impl Handles {
    fn owner<'a>(&self, path: &str, kind: &str, reason: &'a str) -> (&'static str, &'a str) {
        if kind == "Ping" && self.markers.contains(&declaration(path)) {
            return ("Supported", reason);
        }
        if kind == "revealer" {
            if let Some(label) = vision_label(self.vision.get(path), self.grids.contains(path)) {
                return ("Supported", label);
            }
        }
        ("Partial", reason)
    }

    pub fn select(
        &self,
        decl: &Declarations,
        ui: &Widgets,
        field: &Field,
        kind: &str,
        managed: bool,
    ) -> Option<Disposition> {
        let path = field.path.as_str();
        let name = declaration(path);
        let scalar = field.axes.is_empty();
        let note = |mode: &str, detail: &str| format!("{mode}\t{kind}\t{path}\t{detail}");
        let decision = |storage, mode: &str, detail: &str| {
            Some(Disposition {
                storage,
                notes: vec![note(mode, detail)],
            })
        };
        if matches!(kind, "sound" | "region")
            && !self.targets.contains_key(path)
            && !self.literals.contains(path)
            && !decl.private.contains(path)
        {
            let root = path.split('[').next().unwrap();
            let writer = if kind == "sound" {
                "SoundStop"
            } else {
                "RegionSetCenter"
            };
            let empty = !path.contains('.')
                && self.empty.get(root).is_some_and(|t| t == kind)
                && !ui.include_names.contains(root)
                && !ui.include_names.contains(writer);
            if empty || self.reset.get(&name).is_some_and(|t| t == kind) {
                return decision(
                    Storage::Absent,
                    "Supported",
                    "AST invariant null. Explicit bank marker, preflight and restore readback.",
                );
            }
        }
        if kind == "TimerWindow" {
            if let Some((owner, size)) = self.idle.get(&name) {
                if (scalar && size == "-") || matches!(field.axes.as_slice(),[(_,n)] if n==size) {
                    let detail =
                        "AST invariant zero. Disconnected action, explicit marker and readback.";
                    return Some(Disposition {
                        storage: Storage::Absent,
                        notes: vec![
                            note("Supported", detail),
                            note("IdleWindow50", &format!("{owner}\t{size}")),
                        ],
                    });
                }
            }
        }
        if let Some((role, mode, detail)) = self.bindings.get(&name) {
            if role == kind {
                return decision(Storage::Excluded, mode, detail);
            }
        }
        if decl.expanded && matches!(kind, "Ping" | "actor" | "revealer") {
            if let Some(reason) = decl.owners.get(&name) {
                let (mode, detail) = self.owner(path, kind, reason);
                return decision(Storage::Excluded, mode, detail);
            }
        }
        if !managed
            && matches!(kind, "Ping" | "TimerWindow" | "Objective")
            && (self.destroyed_all.contains(kind)
                || (self.destroyed.contains(&name)
                    && !(kind == "TimerWindow" && self.recipes.contains(&name))))
        {
            return decision(
                Storage::Excluded,
                "Unsupported",
                "UnsafeLifetime: the map destroys this handle",
            );
        }
        if !decl.expanded || !scalar {
            return None;
        }
        if matches!(kind, "actorscope" | "wave") {
            if let Some(unit) = self
                .unit_handles
                .get(path)
                .filter(|unit| self.units.contains(*unit))
            {
                return decision(
                    Storage::Derived(unit.clone()),
                    "Partial",
                    &format!("AST unit reference via {unit}, engine internals not captured"),
                );
            }
        }
        if self.literals.contains(path) {
            return decision(
                Storage::Reference,
                "Partial",
                "AST literal factory, null or one immutable value. No engine internals",
            );
        }
        if matches!(kind, "trigger" | "region") {
            if let Some(count) = self.targets.get(path) {
                if kind == "region" && self.areas.contains(path) {
                    return Some(Disposition {
                        storage: Storage::AreaAlias,
                        notes: Vec::new(),
                    });
                }
                return decision(
                    Storage::Reference,
                    "Partial",
                    &format!("AST reference from {count} validated targets, null preserved"),
                );
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marker_verification_is_family_specific_and_independent_of_report_wording() {
        let mut h = Handles::default();
        let stale = "Checked permanent marker with static model and scoped destruction";
        assert_eq!(h.owner("hud[i].marker", "Ping", stale).0, "Partial");
        h.markers.insert("hud[].marker".into());
        assert_eq!(
            h.owner("hud[i].marker", "Ping", "new report label").0,
            "Supported"
        );
        assert_eq!(h.owner("hud[i].other", "Ping", stale).0, "Partial");
        assert_eq!(h.owner("hud[i].marker", "actor", stale).0, "Partial");
    }

    fn classify(facts: &Handles, ui: &Widgets, kind: &str) -> Option<Storage> {
        let decl = Declarations {
            expanded: true,
            ..Default::default()
        };
        let field = Field {
            path: "hud[i]".into(),
            kind: "int".into(),
            axes: vec![("i".into(), "9".into())],
        };
        facts
            .select(&decl, ui, &field, kind, false)
            .map(|result| result.storage)
    }
    #[test]
    fn disconnected_windows_require_exact_extent_and_destroy_all_defeats_recipe() {
        let mut h = Handles::default();
        let ui = Widgets::default();
        h.idle
            .insert("hud[]".into(), ("factory".into(), "8".into()));
        h.destroyed.insert("hud[]".into());
        assert_eq!(classify(&h, &ui, "TimerWindow"), Some(Storage::Excluded));
        h.recipes.insert("hud[]".into());
        assert_eq!(classify(&h, &ui, "TimerWindow"), None);
        h.destroyed_all.insert("TimerWindow".into());
        assert_eq!(classify(&h, &ui, "TimerWindow"), Some(Storage::Excluded));
        h.idle
            .insert("hud[]".into(), ("factory".into(), "9".into()));
        assert_eq!(classify(&h, &ui, "TimerWindow"), Some(Storage::Absent));
    }
    #[test]
    fn external_writers_and_known_targets_prevent_null_inference() {
        let mut h = Handles::default();
        let mut ui = Widgets::default();
        h.empty.insert("hud".into(), "sound".into());
        assert_eq!(classify(&h, &ui, "sound"), Some(Storage::Absent));
        ui.include_names.insert("SoundStop".into());
        assert_eq!(classify(&h, &ui, "sound"), None);
        ui.include_names.clear();
        h.targets.insert("hud[i]".into(), 1);
        assert_eq!(classify(&h, &ui, "sound"), None);
    }
}
