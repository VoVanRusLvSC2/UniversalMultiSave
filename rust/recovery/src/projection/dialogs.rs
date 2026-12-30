//! Private dialog lifetime tracking for the standalone handler compiler.
//! Only rewrite a single include that owns every destructive call. The
//! worker pass still has to prove each parent constructor independently.
use super::{name, number, rows, Analysis, Failure, Value};
use crate::analysis::panels::Panels;
use ums_galaxy::inventory::widget_sites::slots;
use ums_galaxy::inventory::widget_sites::{rewrite::Rewrite, Assignments, Sites, Syntax};
mod captions;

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
        for call in rows(tree, "calls")? {
            syntax.ends.insert(number(&call[0])?, number(&call[1])?);
        }
        syntax.whole = serde_json::from_value(tree["wholeRecords"].clone())
            .map_err(|e| Failure::Query(e.to_string()))?;
        syntax.owners = serde_json::from_value(facts["widgetOwners"].clone())
            .map_err(|e| Failure::Query(e.to_string()))?;
        syntax.axes = serde_json::from_value(facts["assignmentAxes"].clone())
            .map_err(|e| Failure::Query(e.to_string()))?;
        syntax.factories = serde_json::from_value(facts["factorySites"].clone())
            .map_err(|e| Failure::Query(e.to_string()))?;
        for row in rows(&tree["state"], "globals")? {
            if row[1] == "int" && row[2].as_array().is_some_and(Vec::is_empty) {
                syntax.globals.insert(name(&row[0])?);
            }
        }
        for site in rows(facts, "registrations")? {
            // Named siblings must participate too. Omitting them would
            // incorrectly certify a mixed family as anonymous-only.
            syntax
                .registrations
                .push((name(&site[0])?, name(&site[1])?, number(&site[2])?));
        }
        for item in rows(facts, "directWidgets")? {
            syntax
                .direct
                .push((name(&item[0])?, name(&item[1])?, number(&item[2])?));
        }
    }
    Ok(Some((syntax, calls)))
}

fn candidates(facts: &Value, others: &[String]) -> Result<slots::Candidates, Failure> {
    let mut result = slots::Candidates::default();
    let plans = rows(facts, "anonymousPlans")?;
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
            let mut proof = serde_json::from_value(child[6].clone()).map_err(invalid)?;
            // A cross-loop proof is valid only for this include. A shadow
            // drops the proof, preserving the original registration and
            // its storage even when the last cursor remains unclassified.
            if let Some(exit) = child.get(7) {
                let (writes, dependencies): (Vec<String>, Vec<String>) =
                    serde_json::from_value(exit.clone()).map_err(invalid)?;
                if dependencies
                    .iter()
                    .all(|symbol| !others.iter().any(|s| s.contains(symbol)))
                {
                    proof = Some(writes);
                }
            }
            sites.push(slots::Child {
                creator: name(&child[0])?,
                args: serde_json::from_value(child[1].clone()).map_err(invalid)?,
                start: number(&child[2])?,
                end: number(&child[3])?,
                stop: number(&child[4])?,
                mode: name(&child[5])?,
                proof,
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
        self.project_scoped(sources, paths, semantic, handles, true)
    }

    fn project_scoped(
        &mut self,
        sources: &[String],
        paths: &[String],
        semantic: &mut Analysis<'_>,
        handles: &mut ums_galaxy::inventory::widget_sites::lifetime::Handles,
        split: bool,
    ) -> Result<Option<DialogProjection>, Failure> {
        if sources.len() != paths.len() + 1 {
            return Err(Failure::InvalidPlan("Mismatched UI source list".into()));
        }
        if sources.iter().any(|s| s.contains("UMSL47_"))
            || !sources.iter().skip(1).any(|s| s.contains("DialogDestroy"))
        {
            return Ok(None);
        }
        let mut lifespan = super::panel_slots::Lifespan::default();
        let mut selected = None;
        for (i, s) in sources.iter().enumerate() {
            if !s.contains("Dialog") {
                continue;
            }
            let raw = self.worker.tree(self.cache, self.policy, s.clone())?;
            let tree = crate::parse::decode(&raw)?;
            lifespan.add(i, &tree["widgets"])?;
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

        if split {
            if let Some(plan) =
                crate::analysis::panels::reused::project(&sources[i], &tree["widgets"], &others)?
            {
                let mut candidate = sources.to_vec();
                candidate[i] = plan.body.clone();
                let mut private = Default::default();
                if let Some(mut result) =
                    self.project_scoped(&candidate, paths, semantic, &mut private, false)?
                {
                    if plan.complete(&result.panels) {
                        result.panels.image_routes = plan.routes;
                        handles.vacant.extend(private.vacant);
                        return Ok(Some(result));
                    }
                }
            }
        }
        // A sentinel is a plain value even if no live parent needs a rewrite.
        // Test the owning record against every other source before adding it.
        let vacant = serde_json::from_value(tree["widgets"]["vacant"].clone())
            .map_err(|e| Failure::InvalidPlan(format!("Invalid private UI defaults: {e}")))?;
        let defaults =
            ums_galaxy::inventory::widget_sites::lifetime::private_vacant(vacant, &others);
        handles.vacant.extend(defaults);

        let mut panels = Panels::default();
        let mut source = sources[i].clone();
        let mut guarded = lifespan.guarded(i, &mut source)?;
        if !guarded.is_empty() {
            tree = crate::parse::decode(&self.worker.tree(
                self.cache,
                self.policy,
                source.clone(),
            )?)?;
            (syntax, calls) = owned(&tree)?
                .ok_or_else(|| Failure::InvalidPlan("Lost guarded window ownership".into()))?;
        }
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
        let candidates = candidates(&tree["widgets"], &others)?;
        if !others
            .iter()
            .any(|s| s.contains("TriggerAddEventDialogControl"))
        {
            syntax.literals = serde_json::from_value(tree["widgets"]["literalSlots"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
            syntax.slots = serde_json::from_value(tree["widgets"]["claimSlots"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
            syntax.borrowed = serde_json::from_value(tree["widgets"]["borrowedControls"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
            syntax.borrowed_only = serde_json::from_value(tree["widgets"]["borrowedOnly"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
            captions::join(&mut tree["widgets"], &mut syntax, &others)?;
            let reserved = panels.families.iter().map(|r| r.0.clone()).collect();
            panels.registered =
                semantic.private_factories(&source, &tree, &syntax, &others, &reserved)?;
            let recipes: Vec<_> = panels
                .families
                .iter()
                .map(
                    |(key, parent, code, members)| ums_galaxy::inventory::factories::Recipe {
                        name: key.clone(),
                        owner: parent.clone(),
                        body: ums_galaxy::inventory::factories::Body::Single(code.clone()),
                        members: members.clone(),
                    },
                )
                .collect();
            let panels_code = ums_galaxy::inventory::factories::Factories::build(
                &recipes,
                &reserved,
                &Default::default(),
                &Default::default(),
            )
            .map_err(Failure::InvalidPlan)?;
            panels.registered.factories.code.extend(panels_code.code);
            panels.registered.factories.notes.extend(panels_code.notes);
            let proof = &mut panels.registered.subscriptions;
            for (_, _, _, child, effects) in &panels.labels {
                let style = "libNtve_gf_SetDialogItemStyle".to_string();
                let mut writes = effects.clone();
                writes.push(style.clone());
                writes.sort();
                writes.dedup();
                proof.origins.insert(
                    child.clone(),
                    ("c_triggerControlTypeLabel".into(), writes, vec![style]),
                );
            }
            for (parent, _, _, children, profile) in &panels.variants {
                proof
                    .windows
                    .insert(parent.clone(), format!("{profile},DialogSetPosition"));
                panels
                    .registered
                    .variants
                    .insert(parent.clone(), children.clone());
                for child in children {
                    proof.origins.insert(
                        child.clone(),
                        (
                            "c_triggerControlTypeImage".into(),
                            vec!["DialogControlSetSize".into()],
                            vec![],
                        ),
                    );
                }
            }
        } else if !candidates.recipes.is_empty() || !candidates.families.is_empty() {
            panels.registered.subscriptions =
                crate::analysis::widget_rows::Subscriptions::read(&tree["widgets"], &others)?;
        }
        for name in panels
            .registered
            .fields
            .keys()
            .chain(panels.families.iter().map(|r| &r.0))
        {
            guarded.remove(name);
        }
        let observed = syntax.observe(&guarded);
        let mut sites = Sites::new();
        let mut fields = std::collections::HashSet::new();
        for (field, kind, at) in &syntax.registrations {
            // A record member is safe only when the panel pass proved
            // this exact path, including sibling writes and root escapes.
            let proven = panels.registered.fields.get(field) == Some(kind)
                || panels.families.iter().any(|r| {
                    &r.0 == field
                        && ((kind == "Dialog" && r.1.is_empty())
                            || (kind == "Control" && !r.1.is_empty()))
                });
            if (!proven && (kind != "Dialog" || field.contains('.')))
                || (field.contains('[') && !proven)
                || field.contains('?')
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
        if !candidates.families.is_empty() || !candidates.recipes.is_empty() {
            let observed = syntax.observe(&Default::default());
            let names = observed.fields.into_iter().map(|(key, _)| key).collect();
            indexed = candidates
                .plan(&syntax, &source, &others, &observed.direct, &names)
                .map_err(Failure::InvalidPlan)?;
            // The slot planner has already excluded ambiguous families and
            // external aliases. Named children use the same post-assignment
            // stamp as anonymous ones, after the indexed target is written.
            let owned: std::collections::HashSet<_> =
                indexed.recipes.iter().map(|r| &r.0).collect();
            for (field, _, at) in &syntax.registrations {
                if owned.contains(field) {
                    let getter = syntax.getters.get(at).ok_or_else(|| {
                        Failure::InvalidPlan(format!("Missing indexed getter for {field}"))
                    })?;
                    sites.insert(*at, getter.clone());
                }
            }
        }
        if sites.is_empty() {
            return Ok(None);
        }
        // First establish an exclusive owner. Only then instrument sibling
        // writers. Another include may use a different cell of the same array.
        for (field, _, at) in syntax.registrations.iter().chain(&syntax.direct) {
            let root = field.split(['.', '[']).next().unwrap_or(field);
            if !others.iter().any(|text| text.contains(root)) {
                if let Some(getter) = observed.sites.get(at) {
                    sites.insert(*at, getter.clone());
                }
            }
        }
        let mut state = ums_galaxy::inventory::widget_sites::State {
            observed: observed.fields.into_iter().collect(),
            guarded,
            scalars: panels
                .registered
                .factories
                .code
                .iter()
                .map(|r| r.0.clone())
                .collect(),
            ..Default::default()
        };
        let mut claims = syntax
            .stamps(&state.scalars, &panels.registered.indexed)
            .map_err(Failure::InvalidPlan)?;
        let mut literal = std::collections::HashMap::<String, ums_galaxy::transfer::Names>::new();
        for path in &state.scalars {
            let key = ums_galaxy::transfer::registry::layout::declaration(path);
            if panels.registered.indexed.contains(&key) {
                literal.entry(key).or_default().insert(path.clone());
            }
        }
        ums_galaxy::inventory::widget_sites::late::indexed::preserve_live_keys(
            &syntax,
            &literal,
            &mut state,
            &mut claims,
        )
        .map_err(Failure::InvalidPlan)?;
        let (cells, notes) = syntax
            .cells(&literal, &state, &claims)
            .map_err(Failure::InvalidPlan)?;
        state.cells = cells;
        syntax.borrow(&mut state, &others, &mut claims, false);
        for key in panels.registered.fields.keys() {
            if syntax.borrowed_only.contains(key) && !state.borrowed.contains(key) {
                return Err(Failure::InvalidPlan(format!(
                    "Missing callback binding for {key}"
                )));
            }
        }
        for (key, _, at) in &syntax.registrations {
            if state.borrowed.contains(key) {
                sites.insert(
                    *at,
                    syntax
                        .getters
                        .get(at)
                        .ok_or_else(|| {
                            Failure::InvalidPlan(format!("Missing callback getter for {key}"))
                        })?
                        .clone(),
                );
            }
        }
        state
            .recipes
            .extend(indexed.recipes.iter().map(|r| r.0.clone()));
        state
            .scalars
            .extend(panels.registered.indexed.iter().cloned());
        let mut assignments = syntax.assign(
            &mut state,
            &others,
            Assignments {
                sites,
                claims,
                ..Default::default()
            },
        );
        panels.registered.slots = super::panel_slots::Slots::bind(
            &tree["widgets"],
            &syntax,
            &state,
            &mut assignments,
            &others,
            notes,
        )?;
        if ["unknownRetirement", "opaqueRetirement", "all"]
            .iter()
            .all(|k| tree["widgets"][*k] == false)
        {
            panels.registered.slots.inventory.tables =
                ums_galaxy::inventory::widget_sites::panels::tables::discover(
                    &source,
                    &syntax,
                    &state,
                    &assignments,
                    &others,
                    &mut indexed.suffixes,
                );
        }
        for key in state
            .claimed
            .iter()
            .chain(assignments.counts.keys())
            .chain(state.borrowed.iter())
        {
            if let Some(kind) = state.observed.get(key) {
                panels
                    .registered
                    .fields
                    .entry(key.clone())
                    .or_insert_with(|| kind.clone());
            }
        }
        for (key, parent) in &state.guarded {
            panels
                .registered
                .fields
                .entry(key.clone())
                .or_insert_with(|| {
                    if key == parent {
                        "Dialog".into()
                    } else {
                        "Control".into()
                    }
                });
        }
        panels.registered.direct = state.claimed;
        panels.registered.borrowed = state.borrowed.into_iter().collect();
        panels.registered.locals = state
            .locals
            .into_iter()
            .map(|(key, names)| (key, names.into_iter().collect()))
            .collect();
        let facts = &tree["widgets"];
        let constructors: Vec<(usize, String)> =
            serde_json::from_value(facts["constructors"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
        let plan = Rewrite {
            constructors: constructors.into_iter().collect(),
            delayed: serde_json::from_value(facts["delayedParents"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?,
            scalars: state.scalars,
            factories: observed.factories,
            assignments,
            edits: std::mem::take(&mut indexed.edits),
            suffixes: std::mem::take(&mut indexed.suffixes),
            calls,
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
