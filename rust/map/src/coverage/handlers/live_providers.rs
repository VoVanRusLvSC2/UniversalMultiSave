//! Reanalyze cursor effects using the exact installed dependency graph.
//! Only effect facts change. A changed allocation or write invalidates the join.
use super::{
    dialog_families::{invalid, text},
    Analysis, Failure,
};
use serde_json::Value;
use ums_galaxy::transfer::{ascii_json, Names};
use ums_recovery::analysis::cursors::{self, Graph, Sources};

#[derive(Default)]
pub(super) struct Providers {
    sources: Sources,
    graph: Graph,
    sites: cursors::Widgets,
    requirements: cursors::Requirements,
    note: Option<String>,
}

fn entries<'a>(tree: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    tree[name].as_array().into_iter().flatten()
}

impl Providers {
    pub fn connect(
        ast: &mut Analysis<'_>,
        source: &str,
        tree: &mut Value,
        providers: Sources,
        outside: &Names,
    ) -> Result<Self, Failure> {
        let mut result = Self::default();
        let original = &tree["widgets"];
        if !original.is_object()
            || (providers.is_empty()
                && !source.contains("UnitInventory")
                && !source.contains("UnitGroupIssueOrder"))
        {
            return Ok(result);
        }
        let unresolved = entries(original, "cursorFailures")
            .filter_map(|row| row[1]["operation"].as_str().map(str::to_owned))
            .collect::<Names>();
        if unresolved.is_empty() && entries(original, "cursorRequirements").next().is_none() {
            return Ok(result);
        }
        for (name, script) in providers {
            let library = ast.project_tree(&script)?;
            if !library["errors"].as_array().is_some_and(Vec::is_empty) {
                continue;
            }
            let functions = entries(&library, "functions")
                .map(|r| text(&r[2]))
                .collect::<Result<Vec<_>, _>>()?;
            let calls = entries(&library, "calls")
                .map(|r| {
                    Ok((
                        serde_json::from_value(r[2].clone()).map_err(invalid)?,
                        text(&r[3])?,
                    ))
                })
                .collect::<Result<Vec<_>, Failure>>()?;
            result.graph.extend(cursors::library(
                &name,
                &result.graph.keys().cloned().collect(),
                functions,
                calls,
            ));
            result.sources.push((name, script));
        }
        if !unresolved.is_empty() {
            if let Some(contracts) = ast.cursor_contracts(
                source.into(),
                result.sources.clone(),
                &result.graph,
                outside,
                &unresolved,
            )? {
                let lazy = entries(tree, "ownerLazy")
                    .map(|r| Ok((text(&r[0])?, text(&r[1])?)))
                    .collect::<Result<Vec<_>, Failure>>()?;
                if let Some(raw) =
                    ast.relink_widgets(source.into(), lazy, contracts.contracts.clone())?
                {
                    let mut linked: Value = serde_json::from_str(&raw).map_err(invalid)?;
                    if linked["widgetOwners"] == original["widgetOwners"]
                        && linked["registrations"] == original["registrations"]
                    {
                        let used = entries(&linked, "flowControls")
                            .flat_map(|r| r[1].as_array().into_iter().flatten())
                            .map(text)
                            .collect::<Result<Names, _>>()?;
                        if let Some(note) = contracts.report(&used) {
                            for key in ["stockSlots", "stockParts"] {
                                linked[key] = original[key].clone();
                            }
                            result.note = Some(note);
                            tree["widgets"] = linked;
                        }
                    }
                }
            }
        }
        let facts = &tree["widgets"];
        if entries(facts, "cursorRequirements").next().is_some() {
            result.sites =
                serde_json::from_value(facts["widgetOwners"].clone()).map_err(invalid)?;
            result.requirements =
                serde_json::from_value(facts["cursorRequirements"].clone()).map_err(invalid)?;
        }
        Ok(result)
    }

    pub fn describe(
        self,
        ast: &mut Analysis<'_>,
        source: &str,
        plan: &mut Value,
    ) -> Result<(), Failure> {
        if self.note.is_none() && self.requirements.is_empty() {
            return Ok(());
        }
        let mut notes: Vec<String> =
            serde_json::from_value(plan["live"]["report"].take()).map_err(invalid)?;
        let evidence = cursors::dependencies(self.sites, self.requirements, &notes, &self.graph);
        notes.extend(self.note);
        notes.extend(evidence.notes);
        if !self.sources.is_empty() && !evidence.required.is_empty() {
            if let Some(roots) =
                ast.dialog_roots(source.into(), self.sources, evidence.required, false)?
            {
                notes.push(format!("DialogRoots49\t{}", ascii_json(&roots)));
                notes.extend(evidence.candidates);
            }
        }
        plan["live"]["report"] = serde_json::json!(notes);
        Ok(())
    }
}
