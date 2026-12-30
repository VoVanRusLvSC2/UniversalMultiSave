//! Compile named window families from one editable include. Analyze each
//! replay body separately so the constructor and its recorded getters agree.
use super::widget_types::{handles, list_prefixes};
use super::{input, Analysis, Failure, Scalar, Value};
use crate::projection::name;
mod suspended;
use ums_galaxy::{
    inventory::{
        factories::{Body, Factories, Recipe},
        widget_sites::{
            builders::{Builders, Loop, Scope},
            diagnostics::Site,
            dimensions,
            fragment::Fragment,
            journals::Candidates,
            late::{indexed, Late},
            Syntax,
        },
    },
    transfer::{registry::cursor::External, Names, Routes},
};

#[derive(Default)]
pub struct Private {
    pub frame_windows: ums_galaxy::frames::window::members::Windows,
    pub frame_workers:
        std::collections::HashMap<String, ums_galaxy::transfer::registry::subscriptions::Origin>,
    pub slots: crate::projection::panel_slots::Slots,
    pub subscriptions: super::widget_rows::Subscriptions,
    pub siblings: Vec<Vec<String>>,
    pub hosts: Routes,
    pub inherited: std::collections::BTreeMap<String, String>,
    pub variants: std::collections::HashMap<String, Vec<String>>,
    pub factories: Factories,
    pub borrowed: std::collections::BTreeSet<String>,
    pub locals: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    pub payloads: std::collections::BTreeMap<String, String>,
    pub direct: Names,
    pub members: std::collections::HashMap<String, Names>,
    pub layers_plan: Vec<ums_galaxy::inventory::widget_sites::layers::Child>,
    pub layered: Names,
    pub layers: (Vec<String>, Vec<String>),
    pub links: std::collections::BTreeMap<String, String>,
    pub deferred: std::collections::BTreeSet<String>,
    pub repairs: Vec<Loop>,
    pub sparse_buttons: Names,
    pub cell_origins: suspended::Cells,
    pub fields: Routes,
    pub indexed: Names,
    pub delayed: Vec<(String, String)>,
}
fn error(e: serde_json::Error) -> Failure {
    Failure::Query(format!("Invalid include UI evidence: {e}"))
}
macro_rules! from {
    ($v:expr) => {
        serde_json::from_value($v.clone()).map_err(error)?
    };
}

fn builders(
    plan: &Value,
    scope: &Scope,
    dims: &dimensions::Dimensions,
) -> Result<Builders, Failure> {
    let mut b = Builders {
        windows: from!(plan["dialogs"]),
        ..Default::default()
    };
    if let Some(children) = plan["children"].as_object() {
        for (field, row) in children {
            b.controls
                .insert(field.clone(), (name(&row[0])?, name(&row[1])?));
        }
    }
    if let Some(items) = plan["registered"].as_object() {
        for (field, row) in items {
            b.registered.push((field.clone(), from!(row)));
        }
    }
    if let Some(loops) = plan["loopFamilies"].as_object() {
        for (key, row) in loops {
            b.loops.insert(key.clone());
            if !b.windows.contains_key(key) {
                continue;
            }
            if let Some(members) = dimensions::loop_members(
                from!(row[0]),
                from!(row[1]),
                dims,
                &scope.counts,
                &scope.observed,
            ) {
                if let Some((_, targets)) = b.registered.iter_mut().find(|r| &r.0 == key) {
                    *targets = members;
                } else {
                    b.registered.push((key.clone(), members));
                }
            }
        }
    }
    if let Some(repeated) = plan.get("repeated") {
        b.repeated = from!(repeated);
    }
    if let Some(repairs) = plan.get("loopChildren") {
        b.repairs = from!(repairs);
    }
    Ok(b)
}
impl Analysis<'_> {
    pub(crate) fn private_factories(
        &mut self,
        source: &str,
        tree: &Value,
        syntax: &Syntax,
        others: &[String],
        reserved: &Names,
    ) -> Result<Private, Failure> {
        let w = &tree["widgets"];
        let mut counts = dimensions::Counts::new();
        for (field, _, _) in &syntax.registrations {
            *counts.entry(field.clone()).or_default() += 1;
        }
        let mut types = handles(tree)?;
        let globals: Names = types
            .globals
            .iter()
            .filter(|(_, ty)| ty.name == "int" && ty.dims.is_empty())
            .map(|(key, _)| key.clone())
            .collect();
        let mut observed = syntax.observe(&Default::default()).available;
        observed.retain(|p, _| !reserved.contains(p));
        let mut preview = ums_galaxy::inventory::widget_sites::State {
            observed: observed.clone(),
            ..Default::default()
        };
        let borrowed = syntax.borrow(&mut preview, others, &mut Default::default(), true);
        let mut frame_workers = Default::default();
        let worker_origins =
            super::widget_rows::worker_profiles(w, &borrowed, others, &mut frame_workers)?;
        let workers = worker_origins.keys().cloned().collect();
        types.unsafe_names.retain(|p| !borrowed.contains(p));
        let mut anchors = std::collections::BTreeMap::new();
        if !others
            .iter()
            .any(|s| s.contains("DialogSetPositionRelative"))
        {
            for row in w["relativeOnly"].as_array().into_iter().flatten() {
                let key = name(&row[0])?;
                if observed.get(&key).is_some_and(|kind| kind == "Dialog")
                    && !syntax.invalid.contains(&key)
                {
                    types.unsafe_names.remove(&key);
                    anchors.insert(key, from!(row[1]));
                }
            }
        }
        let candidates =
            Candidates::select(&counts, &observed, &types.unsafe_names, &globals, others);
        if !candidates.has_window {
            return Ok(Private::default());
        }
        let (dims, _) = types
            .resolve(&candidates.scalar, false)
            .map_err(Failure::InvalidPlan)?;
        let slots = dimensions::literal_cells(syntax.literals.clone(), &dims, &counts, &observed);
        let mut fields = dims
            .iter()
            .filter(|(k, d)| k.contains('.') && !k.contains('[') && d.is_empty())
            .map(|(k, _)| k.clone())
            .collect::<Vec<_>>();
        for (_, cells) in &slots {
            fields.extend(cells.keys().cloned());
        }
        anchors.retain(|key, _| candidates.scalar.contains(key));
        let prefixes = list_prefixes(w, &candidates.scalar, &External::Source(&others.join("\n")))?;
        let raw = self
            .request(
                "umsDialogBuilders",
                &[
                    Scalar::Text(input(source.to_owned())),
                    Scalar::Boolean(true),
                    Scalar::Text(serde_json::to_string(&fields).map_err(error)?),
                    Scalar::Boolean(true),
                    Scalar::Text("[]".into()),
                    Scalar::Boolean(false),
                    Scalar::Boolean(false),
                    Scalar::Text(
                        serde_json::to_string(&anchors.keys().collect::<Vec<_>>())
                            .map_err(error)?,
                    ),
                    Scalar::Text("[]".into()),
                    Scalar::Text(serde_json::to_string(&prefixes).map_err(error)?),
                ],
            )?
            .ok_or_else(|| Failure::Query("Missing private dialog projections".into()))?;
        let plan: Value = serde_json::from_str(&raw).map_err(error)?;
        let scope = Scope {
            counts,
            observed,
            eligible: candidates.repeated,
            candidates: candidates.scalar,
            slots,
            borrowed,
            workers,
        };
        let mut b = builders(&plan, &scope, &dims)?;
        let evidence = if plan["genericEvents"] == true
            && ["journalRows", "layerRows"]
                .iter()
                .any(|key| plan[key].as_array().is_some_and(|v| !v.is_empty()))
        {
            Some(super::widget_rows::Evidence::read(w)?)
        } else {
            None
        };
        let mut payloads = if let Some(e) = &evidence {
            e.journals(tree, &plan, &scope, &dims, &mut b)?
        } else {
            Default::default()
        };
        let mut parser = self.project_session()?;
        let mut project =
            |query: Fragment, code: &str| self.project_family(&mut parser, query, code);
        let mut result = b.bind(&scope, &mut project)?;
        let mut subscriptions = super::widget_rows::Subscriptions::read(w, others)?;
        let mut sparse_buttons = Names::new();
        let mut cell_origins = suspended::Cells::default();
        let mut deferred = std::collections::BTreeSet::new();
        let mut delayed = vec![];
        let mut delayed_sites: Vec<Site> = from!(w["delayedChildren"]);
        let mut children = vec![];
        if plan["genericEvents"] == true {
            let mut late = Late {
                registrations: syntax.registrations.clone(),
                delayed: delayed_sites.clone(),
                dimensions: dims.clone(),
                repeated: result.equivalent.iter().map(|r| r.0.clone()).collect(),
                repairs: result.repairs.iter().map(|r| r.0.clone()).collect(),
                ..Default::default()
            };
            if let Some(rows) = w.get("suspendedPanels") {
                let panels: Vec<suspended::Panel> = from!(rows);
                if !panels.is_empty() {
                    let proof = suspended::Proof {
                        scope: &scope,
                        syntax,
                        subscriptions: &subscriptions,
                        retirements: from!(w["widgetRetirements"]),
                        explicit: from!(w["explicitChildren"]),
                    };
                    for panel in panels {
                        if let Some(group) = proof.bind(panel, &result.recipes, &mut project)? {
                            result.recipes.extend(group.recipes);
                            late.delayed.extend(group.later);
                            cell_origins.extend(group.cells);
                        }
                    }
                }
            }
            if let Some(detached) = plan.get("detachedRows") {
                late.detached = from!(detached);
            }
            if !late.repeated.is_empty() {
                late.explicit = from!(w["explicitChildren"]);
                late.eligible = scope.eligible.clone();
                late.eligible.extend(
                    globals.into_iter().filter(|g| {
                        scope.candidates.contains(g) && scope.counts.get(g) == Some(&1)
                    }),
                );
            }
            for recipe in &result.recipes {
                late.fields.insert(recipe.name.clone());
                if recipe.owner.is_empty() && matches!(recipe.body, Body::Single(_)) {
                    late.hosts
                        .insert(recipe.name.clone(), recipe.members.clone());
                }
            }
            if let Some(rows) = w.get("captionChildren") {
                let captions: Vec<(String, String, usize, String, bool)> = from!(rows);
                for (owner, field, pos, code, styled) in captions {
                    // A placeholder is safe only when the typed stock profile
                    // can restore the recorded caption for every mapped seat.
                    // Never let an untyped fallback consume this constructor.
                    let Some((kind, changes, initial)) = subscriptions.origins.get(&field) else {
                        continue;
                    };
                    let writes: Names = changes.iter().cloned().collect();
                    let baseline: Names = initial.iter().cloned().collect();
                    let style = "libNtve_gf_SetDialogItemStyle";
                    if kind != "c_triggerControlTypeLabel"
                        || !scope.candidates.contains(&field)
                        || scope.counts.get(&field) != Some(&1)
                        || !late.hosts.contains_key(&owner)
                        || late.fields.contains(&field)
                        || !syntax.owners.iter().any(|(key, ty, host)| {
                            key == &field && ty == "Control" && host == &owner
                        })
                        || subscriptions.bindings.contains_key(&field)
                        || baseline.iter().any(|op| op != style)
                        || styled != baseline.contains(style)
                        || !writes.is_subset(&ums_galaxy::transfer::profiles::registered(
                            "Label", &writes, &baseline,
                        ))
                    {
                        continue;
                    }
                    let site = (owner, field, pos, code);
                    late.delayed.push(site.clone());
                    delayed_sites.push(site);
                }
            }
            if let Some(rows) = w.get("sparseButtons") {
                let buttons: Vec<(String, String, String)> = from!(rows);
                for (field, owner, code) in buttons {
                    let Some([size]) = dims.get(&field).map(Vec::as_slice) else {
                        continue;
                    };
                    let Some((kind, changes, initial)) = subscriptions.origins.get(&field) else {
                        continue;
                    };
                    let writes: Names = changes.iter().cloned().collect();
                    let covered = ums_galaxy::transfer::profiles::registered(
                        "Button",
                        &writes,
                        &initial.iter().cloned().collect(),
                    );
                    // This family owns the complete child sequence. Restoring
                    // in ascending index order also preserves its draw order.
                    if kind != "c_triggerControlTypeButton"
                        || !writes.is_subset(&covered)
                        || !late.hosts.get(&owner).is_some_and(Vec::is_empty)
                        || late.detached.iter().any(|r| r.0 == field || r.1 == owner)
                        || late.delayed.iter().any(|r| r.0 == owner)
                    {
                        continue;
                    }
                    sparse_buttons.insert(field.clone());
                    late.detached.push((field, owner, 0, *size as i64, code));
                }
            }
            // Literal parent slots have separate constructor keys. Check
            // complete writer sets before joining the normal delayed routes.
            let mut cells = if late.delayed.iter().any(|r| r.0.contains('[')) {
                let unbound = w["unboundChildren"]
                    .as_array()
                    .ok_or_else(|| Failure::InvalidPlan("Missing unbound UI children".into()))?
                    .iter()
                    .map(|r| name(&r[0]))
                    .collect::<Result<Names, _>>()?;
                let functions: Vec<_> = from!(tree["functions"]);
                // Recovery distinguishes fixed parent indices (strings)
                // from child-axis selectors (numbers). Only the former
                // prove that sibling layers occupy different windows.
                let mut owner_cells = Vec::new();
                for row in crate::projection::rows(w, "ownerIndices")? {
                    let owner = name(&row[1])?;
                    let cell = match row[2].as_array().map(Vec::as_slice) {
                        Some([Value::String(index)]) if owner.ends_with("[]") => index
                            .parse::<usize>()
                            .ok()
                            .filter(|n| n.to_string() == *index)
                            .map(|n| owner.replacen("[]", &format!("[{n}]"), 1)),
                        _ => None,
                    };
                    owner_cells.push((name(&row[0])?, owner, cell));
                }
                indexed::Evidence {
                    syntax,
                    functions: &functions,
                    unbound: &unbound,
                    delayed: &late.delayed,
                    owner_cells: &owner_cells,
                }
                .bind(&scope, &result.recipes, &mut project)?
            } else {
                Default::default()
            };
            late.fields
                .extend(cells.controls.iter().map(|r| r.name.clone()));
            let mut extra = late.bind(&scope, &mut project)?;
            extra.members.append(&mut cells.members);
            extra.controls.append(&mut cells.controls);
            for (host, child) in extra.members {
                let target = result
                    .recipes
                    .iter_mut()
                    .find(|r| r.name == host)
                    .ok_or_else(|| Failure::InvalidPlan("Missing delayed owner".into()))?;
                target.members.push(child);
            }
            for r in &extra.controls {
                match &r.body {
                    Body::Single(_) => delayed.push((r.name.clone(), r.owner.clone())),
                    Body::Indexed(cells) => delayed.extend(cells.iter().map(|c| {
                        (
                            c.target.clone(),
                            c.window.as_ref().unwrap_or(&r.owner).clone(),
                        )
                    })),
                }
            }
            result.repairs.extend(extra.loops);
            result.recipes.extend(extra.controls);
            if let Some(e) = evidence {
                children = e.layers(
                    &plan,
                    &scope,
                    dims,
                    &mut result,
                    &mut deferred,
                    &mut project,
                )?;
            }
        }
        let edges: Vec<(String, String)> = from!(plan["deferredWindows"]);
        let links = relative_links(&mut result.recipes, &anchors, &edges, &mut deferred);
        delayed.retain(|r| !deferred.contains(&r.1));
        result.repairs.retain(|r| !deferred.contains(&r.1));
        sparse_buttons.retain(|field| result.repairs.iter().any(|r| r.0 == *field));
        payloads.retain(|key, _| {
            result
                .repairs
                .iter()
                .any(|r| r.0 == ums_galaxy::transfer::registry::layout::declaration(key))
        });
        children.retain(|r| !deferred.contains(&r.parent));
        let layered = children
            .iter()
            .filter(|c| c.slots.is_some())
            .map(|c| c.parent.clone())
            .collect();
        let layers = ums_galaxy::inventory::widget_sites::layers::guards(children.clone())
            .map_err(Failure::InvalidPlan)?;
        let fields: Routes = result
            .recipes
            .iter()
            .flat_map(|r| std::iter::once(&r.name).chain(&r.members))
            .filter_map(|p| scope.observed.get(p).map(|k| (p.clone(), k.clone())))
            .collect();
        let indexed = result
            .recipes
            .iter()
            .filter(|r| matches!(r.body, Body::Indexed(_)))
            .map(|r| r.name.clone())
            .collect();
        let factories = Factories::build(
            &result.recipes,
            &fields.keys().cloned().collect(),
            &scope.borrowed,
            &Names::new(),
        )
        .map_err(Failure::InvalidPlan)?;
        let mut equivalent: std::collections::HashMap<_, _> =
            result.equivalent.into_iter().collect();
        for r in &result.recipes {
            if let Body::Indexed(cells) = &r.body {
                if r.owner.is_empty() && !cells.is_empty() && r.name.ends_with("[]") {
                    equivalent.insert(r.name.clone(), cells.len());
                }
            }
        }
        for (key, origin) in worker_origins {
            if scope.borrowed.contains(&key) && result.repairs.iter().any(|r| r.0 == key) {
                subscriptions.origins.insert(key, origin);
            }
        }
        let members = result
            .recipes
            .iter()
            .filter(|r| r.owner.is_empty())
            .map(|r| (r.name.clone(), r.members.iter().cloned().collect()))
            .collect();
        let windows = super::panels::surface_profiles(w, others, &equivalent)?;
        subscriptions.windows.extend(
            windows
                .into_iter()
                .filter(|(k, _)| equivalent.contains_key(k)),
        );
        let mut inherited: std::collections::BTreeMap<String, String> =
            if let Some(labels) = plan.get("inheritedLabels") {
                from!(labels)
            } else {
                Default::default()
            };
        inherited.retain(|child, owner| {
            result
                .recipes
                .iter()
                .any(|r| r.name == *owner && r.members.as_slice() == [child.as_str()])
        });
        let siblings = ums_galaxy::inventory::widget_sites::diagnostics::siblings(
            from!(tree["functions"]),
            delayed_sites,
            &delayed.iter().cloned().collect(),
        );
        let hosts = super::panels::relative_hosts(w, others, &links, &mut subscriptions.windows)?;
        Ok(Private {
            frame_windows: ums_galaxy::frames::window::members::Windows::from_syntax(syntax),
            frame_workers,
            slots: Default::default(),
            direct: Names::new(),
            members,
            layers_plan: children,
            siblings,
            hosts,
            inherited,
            variants: Default::default(),
            subscriptions,
            factories,
            borrowed: Default::default(),
            locals: Default::default(),
            layered,
            layers,
            payloads,
            links,
            deferred,
            fields,
            indexed,
            repairs: result.repairs,
            sparse_buttons,
            cell_origins,
            delayed,
        })
    }
}

// A single ambiguous parent invalidates its whole connected component.
// Otherwise a correct child could bind to a stale engine ID after rollback.
fn relative_links(
    recipes: &mut Vec<Recipe>,
    anchors: &std::collections::BTreeMap<String, usize>,
    edges: &[(String, String)],
    deferred: &mut std::collections::BTreeSet<String>,
) -> std::collections::BTreeMap<String, String> {
    let roots: Names = recipes
        .iter()
        .filter(|r| r.owner.is_empty())
        .map(|r| r.name.clone())
        .collect();
    let mut links = std::collections::BTreeMap::new();
    let mut counts = std::collections::HashMap::new();
    let mut neighbors = std::collections::HashMap::<_, Vec<_>>::new();
    for (child, parent) in edges {
        *counts.entry(parent).or_insert(0usize) += 1;
        neighbors.entry(child).or_default().push(parent);
        neighbors.entry(parent).or_default().push(child);
        if links.insert(child.clone(), parent.clone()).is_some()
            || child.contains('[')
            || !roots.contains(parent)
            || !roots.contains(child)
            || !anchors.contains_key(parent)
        {
            deferred.insert(child.clone());
        }
    }
    for (key, n) in anchors {
        if counts.get(key) != Some(n) {
            deferred.insert(key.clone());
        }
    }
    let mut done = Names::new();
    for key in links.keys() {
        let mut path = Names::new();
        let mut node = key;
        while let Some(next) = links.get(node) {
            if done.contains(node) {
                break;
            }
            if !path.insert(node.clone()) {
                deferred.insert(node.clone());
                break;
            }
            node = next;
        }
        done.extend(path);
    }
    let mut pending: Vec<_> = deferred.iter().cloned().collect();
    while let Some(name) = pending.pop() {
        for peer in neighbors.get(&name).into_iter().flatten() {
            if deferred.insert((*peer).clone()) {
                pending.push((*peer).clone());
            }
        }
    }
    recipes.retain(|r| !deferred.contains(&r.name) && !deferred.contains(&r.owner));
    links.retain(|child, _| !deferred.contains(child));
    links
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root(key: &str) -> Recipe {
        Recipe {
            name: key.into(),
            owner: String::new(),
            body: Body::Single(String::new()),
            members: vec![],
        }
    }
    #[test]
    fn only_complete_acyclic_groups_survive() {
        let mut recipes = ["a", "b", "c", "d", "e", "f", "g"]
            .map(root)
            .into_iter()
            .collect();
        let edges = [("a", "b"), ("b", "a"), ("c", "b"), ("d", "e"), ("f", "g")]
            .map(|(x, y)| (x.into(), y.into()));
        let anchors = [("a", 1), ("b", 2), ("e", 2), ("g", 1)]
            .into_iter()
            .map(|(k, n)| (k.to_owned(), n))
            .collect();
        let links = relative_links(&mut recipes, &anchors, &edges, &mut Default::default());
        assert_eq!(links.len(), 1);
        assert_eq!(links["f"], "g");
        assert_eq!(recipes.len(), 2);
    }
}
