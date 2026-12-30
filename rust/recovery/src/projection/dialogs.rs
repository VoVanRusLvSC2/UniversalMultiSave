//! Private dialog lifetime tracking for the standalone handler compiler.
//! Only rewrite a single include that owns every destructive call. The
//! worker pass still has to prove each parent constructor independently.
use super::{name, number, rows, Analysis, Failure, Value};
use crate::analysis::panels::Panels;
use ums_galaxy::inventory::widget_sites::slots;
use ums_galaxy::inventory::widget_sites::{rewrite::Rewrite, Assignments, Sites, Syntax};

pub(super) const DESTROY: [&str; 4] = [
    "DialogDestroy",
    "DialogControlDestroy",
    "DialogControlDestroyAll",
    "DialogDestroyAll",
];

fn owned(tree: &Value) -> Result<Option<(Syntax, Sites)>, Failure> {
    if !rows(tree, "errors")?.is_empty() {
        return Ok(None);
    }
    for f in rows(tree, "functions")? {
        let symbol = name(&f[2])?;
        if DESTROY.contains(&symbol.as_str())
            || matches!(symbol.as_str(), "DialogLastCreated" | "DialogCreate")
        {
            return Ok(None);
        }
    }
    let mut calls = Sites::new();
    let mut syntax = Syntax::default();
    for call in rows(tree, "calls")? {
        let Some(symbol) = call[3].as_str() else {
            return Ok(None);
        };
        if DESTROY.contains(&symbol) {
            if symbol == "DialogDestroyAll" {
                return Ok(None);
            }
            calls.insert(number(&call[0])?, symbol.into());
        } else if matches!(symbol, "DialogLastCreated" | "DialogControlLastCreated") && call[4] == 0
        {
            let at = number(&call[0])?;
            syntax.getters.insert(at, symbol.into());
            syntax.ends.insert(at, number(&call[1])?);
        }
    }
    if !calls.is_empty() {
        let facts = &tree["widgets"];
        if facts["opaqueRetirement"] != false {
            return Ok(None);
        }
        syntax.invalid = rows(facts, "invalidWrites")?
            .iter()
            .map(name)
            .collect::<Result<_, _>>()?;
        for site in rows(facts, "registrations")? {
            // Named siblings must participate too. Omitting them would
            // incorrectly certify a mixed family as anonymous-only.
            syntax
                .registrations
                .push((name(&site[0])?, name(&site[1])?, number(&site[2])?));
        }
        for item in rows(facts, "directWidgets")? {
            syntax.invalid.insert(name(&item[0])?);
        }
    }
    Ok(Some((syntax, calls)))
}

fn candidates(facts: &Value) -> Result<slots::Candidates, Failure> {
    let mut result = slots::Candidates::default();
    let plans = rows(facts, "anonymousPlans")?;
    if plans.is_empty() {
        return Ok(result);
    }
    let invalid = |e: serde_json::Error| Failure::Query(e.to_string());
    result.recipes = serde_json::from_value(facts["recipes"].clone()).map_err(invalid)?;
    result.unbound = rows(facts, "unboundChildren")?
        .iter()
        .map(|r| name(&r[0]))
        .collect::<Result<_, _>>()?;
    for family in plans {
        let list = |n: usize| {
            family[n]
                .as_array()
                .ok_or_else(|| Failure::Query("Invalid anonymous family".into()))
        };
        let mut sites = vec![];
        for child in list(4)? {
            sites.push(slots::Child {
                creator: name(&child[0])?,
                args: serde_json::from_value(child[1].clone()).map_err(invalid)?,
                start: number(&child[2])?,
                end: number(&child[3])?,
                stop: number(&child[4])?,
                mode: name(&child[5])?,
                proof: serde_json::from_value(child[6].clone()).map_err(invalid)?,
            });
        }
        let mut transfers = vec![];
        for pair in list(5)? {
            transfers.push((name(&pair[0])?, name(&pair[1])?));
        }
        result.families.push(slots::Family {
            owner: name(&family[0])?,
            index: name(&family[1])?,
            decl: number(&family[2])?,
            size: name(&family[3])?,
            sites,
            transfers,
            private: serde_json::from_value(family[6].clone()).map_err(invalid)?,
        });
    }
    Ok(result)
}

pub struct DialogProjection {
    pub index: usize,
    pub body: String,
    pub slots: slots::Plan,
    pub panels: Panels,
}
impl Analysis<'_> {
    pub fn private_dialogs(
        &mut self,
        sources: &[String],
        paths: &[String],
        semantic: &mut Analysis<'_>,
    ) -> Result<Option<DialogProjection>, Failure> {
        self.project_dialogs(sources, paths, semantic, &mut Default::default())
    }

    pub fn project_dialogs(
        &mut self,
        sources: &[String],
        paths: &[String],
        semantic: &mut Analysis<'_>,
        handles: &mut ums_galaxy::inventory::widget_sites::lifetime::Handles,
    ) -> Result<Option<DialogProjection>, Failure> {
        if sources.len() != paths.len() + 1 {
            return Err(Failure::InvalidPlan("Mismatched UI source list".into()));
        }
        if sources.iter().any(|s| s.contains("UMSL47_"))
            || !sources.iter().skip(1).any(|s| s.contains("DialogDestroy"))
        {
            return Ok(None);
        }
        let mut selected = None;
        for (i, s) in sources.iter().enumerate() {
            if !s.contains("Dialog") {
                continue;
            }
            let raw = self.worker.tree(self.cache, self.policy, s.clone())?;
            let tree = crate::parse::decode(&raw)?;
            let Some((syntax, calls)) = owned(&tree)? else {
                return Ok(None);
            };
            if !calls.is_empty() {
                if i == 0 || selected.is_some() {
                    return Ok(None);
                }
                selected = Some((i, syntax, calls, tree));
            }
        }
        let Some((i, mut syntax, mut calls, mut tree)) = selected else {
            return Ok(None);
        };
        let others: Vec<_> = sources
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, s)| s.clone())
            .collect();

        // A sentinel is a plain value even if no live parent needs a rewrite.
        // Test the owning record against every other source before adding it.
        let vacant = serde_json::from_value(tree["widgets"]["vacant"].clone())
            .map_err(|e| Failure::InvalidPlan(format!("Invalid private UI defaults: {e}")))?;
        let defaults =
            ums_galaxy::inventory::widget_sites::lifetime::private_vacant(vacant, &others);
        handles.vacant.extend(defaults);

        let mut panels = Panels::default();
        let mut source = sources[i].clone();
        if !others
            .iter()
            .any(|s| s.contains("TriggerAddEventDialogControl"))
        {
            source = semantic.retain_labels(&source, &others, &mut panels)?;
            source = semantic.retain_variants(&source, &tree["widgets"], &others, &mut panels)?;
        }
        // Added declarations shift every call span, including unrelated arrays.
        if !panels.families.is_empty() {
            tree = crate::parse::decode(&self.worker.tree(
                self.cache,
                self.policy,
                source.clone(),
            )?)?;
            (syntax, calls) = owned(&tree)?.ok_or_else(|| {
                Failure::InvalidPlan("Lost panel ownership after projection".into())
            })?;
        }
        let candidates = candidates(&tree["widgets"])?;
        let mut sites = Sites::new();
        let mut fields = std::collections::HashSet::new();
        for (field, kind, at) in &syntax.registrations {
            // A record member is safe only when the panel pass proved
            // this exact path, including sibling writes and root escapes.
            let proven = panels.families.iter().any(|r| {
                &r.0 == field
                    && ((kind == "Dialog" && r.1.is_empty())
                        || (kind == "Control" && !r.1.is_empty()))
            });
            if (!proven && (kind != "Dialog" || field.contains('.')))
                || field.contains(['[', '?'])
                || syntax.invalid.contains(field)
                || sources
                    .iter()
                    .enumerate()
                    .any(|(j, s)| j != i && s.contains(field))
            {
                continue;
            }
            if let Some(getter) = syntax.getters.get(at) {
                sites.insert(*at, getter.clone());
                fields.insert(field.clone());
            }
        }
        // The parent and every generated child are one transaction. Only
        // publish indexed families for which the parent getter is owned.
        if panels.families.iter().any(|r| !fields.contains(&r.0)) {
            return Err(Failure::InvalidPlan(
                "Incomplete private panel claims".into(),
            ));
        }
        let mut indexed = slots::Plan::default();
        if !candidates.families.is_empty() {
            let observed = syntax.observe(&Default::default());
            let names = observed.fields.into_iter().map(|(key, _)| key).collect();
            indexed = candidates
                .plan(&syntax, &source, &others, &observed.direct, &names)
                .map_err(Failure::InvalidPlan)?;
            let parents: std::collections::HashSet<_> = indexed
                .anonymous
                .iter()
                .map(|(_, (owner, _, _))| owner)
                .collect();
            for (field, _, at) in &syntax.registrations {
                if parents.contains(field) {
                    let getter = syntax.getters.get(at).ok_or_else(|| {
                        Failure::InvalidPlan(format!("Missing parent getter for {field}"))
                    })?;
                    sites.insert(*at, getter.clone());
                }
            }
            // Avoid emitting a claim for a sibling that was not registered.
            let keep: std::collections::HashSet<_> = indexed
                .recipes
                .iter()
                .filter(|(key, _, _, _, _, _)| parents.contains(key))
                .map(|r| r.4)
                .collect();
            indexed.suffixes.retain(|at, _| keep.contains(at));
            indexed.recipes.retain(|(key, parent, _, _, _, _)| {
                parents.contains(key) || parents.contains(parent)
            });
        }
        if sites.is_empty() {
            return Ok(None);
        }
        let claims = syntax
            .stamps(&fields, &Default::default())
            .map_err(Failure::InvalidPlan)?;
        let plan = Rewrite {
            edits: std::mem::take(&mut indexed.edits),
            suffixes: std::mem::take(&mut indexed.suffixes),
            calls,
            assignments: Assignments {
                sites,
                claims,
                ..Default::default()
            },
            ..Default::default()
        };
        let (body, _) = plan
            .render(&syntax, &source, &paths[i - 1])
            .map_err(Failure::InvalidPlan)?;
        Ok(Some(DialogProjection {
            index: i,
            body,
            slots: indexed,
            panels,
        }))
    }
}
