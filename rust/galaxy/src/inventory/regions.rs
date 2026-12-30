//! Region identities and geometry are separate obligations. An AST-proved
//! local shape does not inherit the map's placed-region codec or its IDs.
use super::policy::Field;
use crate::transfer::{registry::layout::declaration, Names, Routes};
use std::collections::HashMap;

#[derive(Default)]
pub struct Regions {
    pub identities: Names,
    pub unions: Names,
    pub shapes: Routes,
    pub startup: Names,
    pub batches: Names,
    pub mixed: HashMap<String, (Vec<String>, Vec<String>)>,
    pub candidates: Names,
    pub mutable: Names,
    pub sources: HashMap<String, (String, Vec<String>)>,
    pub placed: Names,
    pub has_ids: bool,
}

#[derive(Debug, PartialEq)]
pub enum Role {
    Identity,
    Private(String),
    Bound,
    Mixed(String),
    Placed,
    Argument,
    Dynamic,
}
pub struct Plan {
    pub role: Role,
    pub notes: Vec<String>,
    pub probe: bool,
}
impl Plan {
    fn new(role: Role, note: String) -> Self {
        Self {
            role,
            notes: vec![note],
            probe: false,
        }
    }
}
fn note(path: &str, complete: bool, detail: &str) -> String {
    let status = if complete { "Supported" } else { "Partial" };
    format!("{status}\tregion\t{path}\t{detail}")
}

pub fn rectangle(path: &str, ids: &[String], effects: &[String]) -> Plan {
    let codes = ids.join(",");
    let mut detail = String::new();
    let mut calls = vec![];
    for effect in effects {
        if effect == "UnlistedOrigin" {
            detail.push_str(" A placement is absent from Regions. Only witnessed rectangles can be captured as geometry.");
        } else {
            calls.push(effect.split('/').next().unwrap_or(effect));
        }
    }
    if !calls.is_empty() {
        detail.push_str(&format!(
            " External effects need separate verification ({})",
            calls.join(", ")
        ));
    }
    let mut plan = Plan::new(
        Role::Mixed(format!("MixedRect49:{codes}")),
        note(
            path,
            effects.is_empty(),
            &format!("Placed ID or constructed rectangle, bounds and null checked.{detail}"),
        ),
    );
    let mut row = format!("MixedRect49\tregion\t{path}\t{codes}");
    for effect in effects {
        row.push('\t');
        row.push_str(effect)
    }
    plan.notes.push(row);
    plan
}

impl Regions {
    pub fn select(&self, field: &Field, kind: &str) -> Option<Plan> {
        let path = field.path.as_str();
        if kind != "region" {
            return self.identities.contains(kind).then(||Plan::new(Role::Identity,format!("Partial\t{kind}\t{path}\tVerified reference by map identity only. External state stays live.")));
        }
        let name = declaration(path);
        if self.unions.contains(path) {
            return Some(Plan::new(Role::Bound,note(path,true,"Owned union. Literal base, extension, bounds and subscription identity checked.")));
        }
        if let Some(form) = self.shapes.get(&name) {
            return Some(Plan::new(
                Role::Private(form.clone()),
                note(
                    path,
                    true,
                    &format!(
                        "Private {form} bounds, null and readback. AST excludes escaping handles."
                    ),
                ),
            ));
        }
        let scalar = field.axes.is_empty();
        if (scalar && self.batches.contains(path))
            || path.strip_suffix("[i0]").is_some_and(|root| {
                self.batches.iter().any(|member| {
                    member
                        .strip_prefix(root)
                        .is_some_and(|tail| tail.starts_with('['))
                })
            })
        {
            return Some(Plan::new(Role::Bound,note(path,true,"Ordered shared registration, immutable geometry, bounds readback and stable frame identity. Handler delivery assessed separately")));
        }
        if scalar && self.startup.contains(path) {
            let changed = self.mutable.contains(path);
            let extra = if changed {
                " Additive geometry may change."
            } else {
                ""
            };
            return Some(Plan::new(
                Role::Placed,
                note(
                    path,
                    !changed,
                    &format!("Startup identity, host and offset.{extra}"),
                ),
            ));
        }
        if scalar {
            if let Some((ids, effects)) = self.mixed.get(path) {
                return Some(rectangle(path, ids, effects));
            }
        }
        let mut fallback = self.fallback(path, &name, scalar);
        // The source editor may have to verify and instrument a missing
        // origin. Keep the conservative route if it cannot prove the edit.
        fallback.probe = scalar && self.candidates.contains(path);
        Some(fallback)
    }
    fn fallback(&self, path: &str, name: &str, scalar: bool) -> Plan {
        if scalar {
            if let Some((source, codes)) = self.sources.get(path) {
                let mut result = Plan::new(
                    Role::Argument,
                    note(
                        path,
                        true,
                        &format!("Startup argument via {source}. Verified source set and null."),
                    ),
                );
                let mut line = format!("RegionArgument49\tregion\t{path}\t{source}");
                for code in codes {
                    line.push('\t');
                    line.push_str(code)
                }
                result.notes.push(line);
                return result;
            }
        }
        if self.placed.contains(name) {
            return Plan::new(Role::Placed,note(path,true,"Manifest-only reference, null, host and offset. Subscription lifetime checked separately."));
        }
        let prefix = if self.has_ids { "Placed ID, " } else { "" };
        Plan::new(Role::Dynamic,note(path,false,&format!("{prefix}null and same-session dynamic identity with offset. Foreign dynamic regions remain unverified")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn use_complete_constructor_only_when_all_effects_are_known() {
        let ids = ["6".into(), "9".into()];
        let full = rectangle("r", &ids, &[]);
        assert_eq!(full.role, Role::Mixed("MixedRect49:6,9".into()));
        assert!(full.notes[0].starts_with("Supported\t"));
        let external = rectangle("r", &ids, &["UnlistedOrigin".into()]);
        assert!(external.notes[0].starts_with("Partial\t"));
        assert!(external.notes[1].ends_with("\tUnlistedOrigin"));
        assert!(external.notes[0].contains("absent from Regions"));
        assert!(!external.notes[0].contains("External effects"));
        let visible = rectangle(
            "r",
            &ids,
            &["VisRevealerCreate/2/1".into(), "UnlistedOrigin".into()],
        );
        assert!(visible.notes[0].starts_with("Partial\t"));
        assert!(visible.notes[0].contains("absent from Regions"));
        assert!(visible.notes[0].contains("VisRevealerCreate"));
    }
    #[test]
    fn startup_and_private_fields_do_not_borrow_rectangles() {
        let mut facts = Regions::default();
        let field = Field {
            path: "mapArea".into(),
            kind: "region".into(),
            axes: Vec::new(),
        };
        facts.candidates.insert(field.path.clone());
        assert!(facts.select(&field, "region").unwrap().probe);
        facts.startup.insert(field.path.clone());
        let plan = facts.select(&field, "region").unwrap();
        assert_eq!(plan.role, Role::Placed);
        assert!(!plan.probe);
        facts.shapes.insert(field.path.clone(), "circle".into());
        assert_eq!(
            facts.select(&field, "region").unwrap().role,
            Role::Private("circle".into())
        );
    }
}
