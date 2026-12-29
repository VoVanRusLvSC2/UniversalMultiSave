//! Intersect include-local control ownership, factory placement and
//! independent event proofs before emitting a registered field profile.
use super::{
    layout::declaration,
    subscriptions::{Binding, Origin, Owners},
};
use crate::transfer::{profiles, Names, Routes};
use std::collections::HashMap;

#[derive(Default)]
pub struct Factories {
    pub scalar: Routes,
    pub rebuild: Routes,
    pub loops: Routes,
    pub owners: Owners,
    pub emit: bool,
    pub sampling: bool,
}

pub struct Profile {
    pub path: String,
    pub native: String,
    pub parent: String,
    pub operations: String,
    pub mask: u32,
    pub report: Vec<String>,
}

impl Factories {
    fn factory(&self, path: &str, kind: &str) -> Option<(&str, bool, bool)> {
        if let Some(parent) = self.loops.get(path) {
            if !matches!(kind, "Image" | "Label" | "Button") || !self.scalar.get(parent)?.is_empty()
            {
                return None;
            }
            return Some((parent, true, true));
        }
        let source = if self.scalar.contains_key(path) {
            &self.scalar
        } else {
            &self.rebuild
        };
        let parent = source.get(path)?;
        if parent.is_empty() || !source.get(parent)?.is_empty() {
            return None;
        }
        let indexed =
            self.rebuild.contains_key(path) && path.ends_with("[i0]") && parent.ends_with("[i0]");
        Some((parent, false, indexed))
    }

    pub fn resolve(
        &self,
        paths: Vec<String>,
        effects: &HashMap<String, Origin>,
        bindings: &HashMap<String, Binding>,
    ) -> Vec<Profile> {
        paths
            .into_iter()
            .filter_map(|path| {
                let name = declaration(&path);
                let (native, changes, baseline) = effects.get(&name)?;
                let kind = native
                    .strip_prefix("c_triggerControlType")
                    .unwrap_or(native);
                let evidence = bindings.get(&name);
                let (parent, loop_child, projected) = self.factory(&path, kind)?;
                let writes: Names = changes.iter().cloned().collect();
                let mut covered =
                    profiles::registered(kind, &writes, &baseline.iter().cloned().collect());
                if matches!(kind, "ListBox" | "Pulldown") {
                    if !matches!(evidence, Some(Binding::List(..)))
                        || !writes.contains("DialogControlAddItem")
                    {
                        return None;
                    }
                    if evidence?.journaled() {
                        covered.insert("DialogControlRemoveAllItems".into());
                    }
                }
                let mut mask = 0;
                if !writes.is_subset(&covered) {
                    // Only a private stock scalar may read inherited colors.
                    if !self.sampling
                        || !self.scalar.contains_key(&path)
                        || path.contains('[')
                        || !matches!(kind, "Label" | "Image")
                        || loop_child
                        || evidence.is_some()
                    {
                        return None;
                    }
                    mask = profiles::samples(
                        kind,
                        &[format!("libNtve_gf_CreateDialogItem{kind}")],
                        &writes,
                        Some(&covered),
                    );
                    if mask == 0 {
                        return None;
                    }
                }
                let mut operations = if changes.is_empty() {
                    "constructor".into()
                } else {
                    changes.join(",")
                };
                let mut report = vec![];
                if let Some(binding) = evidence {
                    if !self.emit || (loop_child && !matches!(binding, Binding::Pointer(..))) {
                        return None;
                    }
                    report = binding.resolve(&path, &self.owners, projected, kind)?;
                    if report.first()?.starts_with("RegisteredPointer49\t") {
                        operations = format!("pointer:{}:{operations}", report.len());
                    }
                }
                Some(Profile {
                    path,
                    native: native.clone(),
                    parent: parent.to_owned(),
                    operations,
                    mask,
                    report,
                })
            })
            .collect()
    }
}
