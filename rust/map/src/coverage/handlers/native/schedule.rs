//! Resolve each domain field to one transfer owner before emitting phases.
use super::*;

pub(super) fn catalog(
    ast: &mut Analysis<'_>,
    source: &str,
) -> Result<(Vec<String>, Vec<String>), String> {
    use crate::catalog_targets::{prime, writes, WRITERS};
    let Some(raw) = ast
        .catalog_sites(source, WRITERS)
        .map_err(|e| format!("{e:?}"))?
    else {
        return Ok((
            vec![],
            vec!["CatalogReview\tAST diagnostics prevented early catalog sampling".into()],
        ));
    };
    if raw == "[]" {
        return Ok(Default::default());
    }
    let sites = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let sdk = serde_json::from_str(&ast.frontend.signatures()).map_err(|e| e.to_string())?;
    Ok(prime(&writes(sites), &sdk))
}

// A specialized verdict supersedes a generic description. Keep every explicit
// verdict so lifecycle::field_counts rejects competing writers.
pub(super) fn append_defaults(report: &mut Vec<String>, defaults: Vec<String>) {
    let identities: HashSet<_> = report
        .iter()
        .filter_map(|line| {
            let mut row = line.split('\t');
            matches!(
                row.next()?,
                "Supported" | "Partial" | "Unsupported" | "Blocked" | "Unstable"
            )
            .then(|| Some((row.next()?.to_owned(), row.next()?.to_owned())))?
        })
        .collect();
    report.extend(defaults.into_iter().filter(|d| {
        let mut it = d.split('\t').skip(1);
        !identities.contains(&(
            it.next().unwrap_or_default().into(),
            it.next().unwrap_or_default().into(),
        ))
    }));
}

impl Module {
    pub(super) fn vision_owns(&self, path: &str) -> bool {
        let family = ums_galaxy::transfer::registry::layout::declaration(path);
        !self.vision.capture.is_empty()
            && !self.vision.restore.is_empty()
            && self.vision.owners.iter().any(|owner| owner == &family)
            && (self.vision.entries.is_empty()
                || self.vision.entries.iter().any(|(name, _, _)| name == path))
    }

    pub(super) fn schedule(
        &self,
        ui: &ui::Routes,
        ast: &mut Analysis<'_>,
    ) -> Result<(Schedule, Vec<String>), String> {
        let mut ownership = vec![];
        let mut declarations = self.inventory.declarations(&Default::default());
        declarations
            .unused_banks
            .clone_from(&self.state.plan.unused);
        for path in &self.linking.private_phases {
            if !self.state.plan.local.contains(path)
                && !self.includes.iter().any(|(_, src)| src.contains(path))
            {
                declarations.private.insert(path.clone());
                declarations.owners.insert(
                    path.clone(),
                    "Provider-local configuration. A saved active phase requires initialization in the current session.".into(),
                );
            }
        }
        let domains = &self.inventory.domains.fields;
        let decisions = declarations.classify(domains, &Default::default(), vec![])?;
        let mut fields = vec![];
        let mut missing = vec![];
        let mut seen = HashSet::new();
        let regions = transfer_paths(&self.region_fields)?;
        let vacancies = transfer_paths(&self.empty_ui)?;
        let triggers: HashSet<_> = self.triggers["steps"]
            .as_array()
            .ok_or("Missing trigger transfers")?
            .iter()
            .filter_map(|s| s[0].as_str())
            .collect();
        for (f, decision) in domains.iter().zip(decisions) {
            let path = &f.path;
            if !seen.insert(path) {
                return Err(format!("Duplicate field {path}"));
            }
            // The common policy proves declarations without executable uses
            // and provider-local phases. Keep that evidence in the report.
            if decision.kind.is_none() {
                if let Some(note) = decision.note {
                    if note.starts_with("Unused\t")
                        || (declarations.private.contains(path) && note.starts_with("Partial\t"))
                    {
                        ownership.push(note);
                        continue;
                    }
                }
            }
            if f.kind == "revealer" && self.vision_owns(path) {
                continue;
            }
            if f.kind == "int"
                && self.countdowns["registry"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|name| name == path))
            {
                continue;
            }
            if self.linking.markers.owns(path) {
                continue;
            }
            let family = ums_galaxy::transfer::registry::layout::declaration(path);
            // The repaint and invocation passes emit their own actor transfers.
            // Keep a field verdict even though a second emitter would overwrite it.
            if f.kind == "trigger" && self.linking.dispatched.contains(path) {
                continue;
            }
            if f.kind == "actor" {
                let owns = |key: &str| {
                    self.media[key]
                        .as_array()
                        .is_some_and(|v| v.iter().any(|p| p == path))
                };
                if owns("repaint") {
                    if self.presentation.repaint.is_empty() {
                        return Err(format!("Missing actor replay for {path}"));
                    }
                    ownership.push(format!("Partial\tactor\t{path}\tObserved actor templates and destruction. Animation phase is estimated."));
                    continue;
                }
                if owns("transferred") {
                    ownership.push(format!("Partial\tactor\t{path}\tInvocation-owned reference. Animation phase is estimated."));
                    continue;
                }
            }
            // Match the exact AST field, never every bank in the same record.
            if f.kind == "bank"
                && self
                    .profile_aliases
                    .iter()
                    .any(|r| r.split('\t').nth(2) == Some(path))
            {
                continue;
            }
            let kind = if (f.kind == "bank" && !self.references.banks.is_empty())
                || (f.kind == "doodad" && !self.references.doodads.is_empty())
            {
                f.kind.as_str()
            } else if regions.contains(path.as_str())
                || self.area_aliases["staticRefs"].get(path).is_some()
                || (f.kind == "region" && self.observers.unions.contains(path))
            {
                "region"
            } else if vacancies.contains(path.as_str()) {
                "int"
            } else if let Some(t) = self.empty_ui["external"]
                .get(&family)
                .and_then(|v| v.as_str())
                .filter(|t| matches!(*t, "Control" | "Dialog") && f.kind == "int")
            {
                t
            } else if ui.registered.project(path, &mut fields)?
                || ui.staged.project(path, &mut fields)?
            {
                continue;
            } else if let Some(t) = ui.kind(path) {
                t
            } else if self.linking.xml_owners.controls.contains_key(path)
                || self.linking.startup.fields.contains(path)
                || (self.linking.widgets.contains_key(path) && f.axes.is_empty())
            {
                "Control"
            } else if self.private_window(path) && f.axes.is_empty() {
                "Dialog"
            } else if let Some(t) = ui.existing.kind(path) {
                t
            } else if f.kind == "int"
                && self
                    .inventory
                    .handles
                    .boards
                    .contains(&ums_galaxy::transfer::registry::layout::declaration(path))
            {
                "int"
            } else if triggers.contains(path.as_str()) {
                "trigger"
            } else if let Some(t) = self.values["types"][path].as_str() {
                t
            } else if let Some(t) = self.countdowns["types"][path].as_str() {
                t
            } else if let Some(t) = self.media["types"][path]
                .as_str()
                .filter(|k| matches!(*k, "sound" | "Objective" | "Cutscene" | "actor"))
            {
                t
            } else {
                let hint = self
                    .inventory
                    .handles
                    .hints
                    .get(&family)
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| f.kind.clone());
                missing.push((hint, path.clone()));
                continue;
            };
            fields.push(Field {
                path: path.clone(),
                kind: kind.into(),
                axes: f.axes.clone(),
            });
        }
        if !missing.is_empty() {
            let count = missing.len();
            missing.truncate(12);
            let sites = live_windows::missing(self, ast, &missing);
            return Err(format!(
                "Expanded needs additional field transfers ({count}): {sites}"
            ));
        }
        ui.shared.extend(&mut fields)?;
        let mut order = Order {
            rows: fields
                .iter()
                .map(|f| (f.path.clone(), f.kind.clone()))
                .collect(),
            ..Default::default()
        };
        ui.registered.order(&mut order);
        ui.shared.order(&mut order);
        ui.staged.order(&mut order);
        ui.projected.order(&mut order);
        ui.images.order(&mut order);
        ui.portraits.order(&mut order);
        let (common, _) = order.indices(false)?;
        let (prepare, bounds) = order.indices(true)?;
        Ok((
            Schedule {
                fields,
                common,
                prepare,
                bounds,
                branches: Default::default(),
                live: Names::new(),
                images: ui.images.paths(),
            },
            ownership,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_explicit_verdict_can_replace_a_default() {
        let mut rows = vec![
            "SharedUI\tDialog\tpanel\tNamed parent".to_owned(),
            "Partial\tControl\tbutton\tExisting control".into(),
            "Unsupported\tControl\tother\tNo readback".into(),
        ];
        append_defaults(
            &mut rows,
            vec![
                "Partial\tDialog\tpanel\tNo constructor".into(),
                "Supported\tControl\tbutton".into(),
                "Supported\tControl\tother".into(),
            ],
        );
        let counts = lifecycle::field_counts(&rows).unwrap();
        assert_eq!(counts["Partial"], 2);
        assert_eq!(counts["Unsupported"], 1);
        assert!(!counts.contains_key("Supported"));
        rows.push("Supported\tControl\tbutton".into());
        append_defaults(&mut rows, vec![]);
        assert!(lifecycle::field_counts(&rows).is_err());
    }
}
