//! Select complete constructor families before emitting a retirement helper.
//! A child belonging to a shared factory or XML layout has a separate owner.
use super::{Analysis, Failure};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{
    inventory::{
        dialog_projection::{Layout, Preset},
        dialogs::{Control, Edge, Staged, Workers},
        policy::Field,
    },
    keys::binding_key,
    transfer::{
        dialogs::{self, children},
        shared_hosts,
        surface::{Control as Widget, Position},
        Names, Phase, Plan, Routes,
    },
};

pub(super) struct Inputs<'a> {
    pub panels: Routes,
    pub clocks: &'a BTreeMap<String, String>,
    pub selections: &'a super::selected_ui::Aliases,
    pub worker_images: &'a BTreeMap<String, (String, String)>,
    pub indexed: &'a ums_galaxy::inventory::widget_sites::slots::Plan,
    pub private: &'a ums_recovery::analysis::private_widgets::Private,
    pub labels: &'a ums_galaxy::frames::scroll::Claims,
    pub projection: &'a Value,
    pub source: &'a str,
    pub receipts: &'a [crate::gui::receipts::Receipt],
    pub dialogs: Vec<Field>,
    pub controls: &'a [Field],
    pub imports: &'a Names,
    pub shared: &'a Names,
    pub stock: &'a Names,
    pub triggers: &'a Value,
}

fn object<'a>(data: &'a Value, key: &str) -> Result<&'a Map<String, Value>, Failure> {
    data[key]
        .as_object()
        .ok_or_else(|| Failure::Query(format!("Missing dialog section {key}")))
}
pub(super) fn text(v: &Value) -> Result<String, Failure> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| Failure::Query("Expected dialog expression".into()))
}
pub(super) fn invalid(e: serde_json::Error) -> Failure {
    Failure::Query(e.to_string())
}

/// Resolve shared array assignments before allowing a scalar sibling to
/// use an independent constructor. A group is valid only as a whole.
fn shared_fields(
    data: &Value,
    source: &str,
    fields: &[Field],
    imports: &Names,
    stock: &Names,
    startup: Names,
) -> Result<(Names, Vec<String>, Vec<Value>), Failure> {
    let mut origins = shared_hosts::Origins::new();
    for row in data["sharedUI"].as_array().into_iter().flatten() {
        origins.insert(
            text(&row[0])?,
            (
                text(&row[1][0])?,
                serde_json::from_value(row[1][1].clone()).map_err(invalid)?,
            ),
        );
    }
    if origins.is_empty() {
        return Ok(Default::default());
    }
    let rows = fields
        .iter()
        .filter(|f| f.axes.len() < 2)
        .map(|f| shared_hosts::Field {
            path: f.path.clone(),
            kind: f.kind.clone(),
            width: f.axes.first().map(|(_, n)| n.clone()),
        })
        .collect::<Vec<_>>();
    let mut owners = Routes::new();
    let mut notes = vec![];
    for (path, kind, note) in shared_hosts::bindings(&rows, &origins, imports, stock) {
        owners.insert(path, kind);
        notes.push(note);
    }
    if owners.is_empty() {
        return Ok(Default::default());
    }
    let mut entries = vec![];
    for row in data["sharedFactories"].as_array().into_iter().flatten() {
        let meta = &row[1];
        entries.push(shared_hosts::Descriptor {
            name: text(&row[0])?,
            parent: text(&meta["parent"])?,
            field: meta["field"].as_str().map(str::to_owned),
            single: meta["single"].as_bool().unwrap_or(false),
        });
    }
    let mut blocked: Names = imports.union(stock).cloned().collect();
    for key in ["private", "staged_images"] {
        blocked.extend(object(data, key)?.keys().cloned());
    }
    let families = shared_hosts::families(source, &rows, &entries, &owners, &blocked);
    let families = families.into_iter().collect::<BTreeMap<_, _>>();
    for family in families.values() {
        let ownership = if family.probe.is_some() {
            "Derived"
        } else {
            "Named"
        };
        notes.push(format!(
            "SharedUI\tDialog\t{}\t{ownership} parent",
            family.path
        ));
        owners.insert(family.path.clone(), "Dialog".into());
        for &i in &family.children {
            if entries[i].single {
                let path = &entries[i].name;
                owners.insert(path.clone(), "Control".into());
                notes.push(format!("SharedUI\tControl\t{path}\tSingle sibling"));
            }
        }
    }
    let steps = super::shared_ui::Scope {
        data,
        fields: &rows,
        owners: &owners,
        families,
        excluded: blocked,
        startup,
        source,
    }
    .compile(&mut notes)?;
    let available: Names = steps
        .iter()
        .filter_map(|s| s["path"].as_str().map(String::from))
        .collect();
    for note in &mut notes {
        if note.starts_with("SharedUI\t")
            && note
                .split('\t')
                .nth(2)
                .is_some_and(|path| available.contains(path))
        {
            *note = note.replace("Requires live handle.", "Static constructor available.");
        }
    }
    Ok((owners.into_keys().collect(), notes, steps))
}

fn workers(receipts: &[crate::gui::receipts::Receipt]) -> Workers {
    let mut result = Workers::default();
    for receipt in receipts {
        let mut edges = Vec::new();
        let mut slots = std::collections::HashMap::new();
        for (slot, (path, child)) in &receipt.targets {
            let edge = if *child {
                Edge::Child(path.clone())
            } else {
                Edge::Parent(path.clone())
            };
            // Reassignment changes a destination, not its first publication order.
            let i = *slots.entry(slot).or_insert(edges.len());
            if i == edges.len() {
                edges.push(edge);
            } else {
                edges[i] = edge;
            }
        }
        if let Some(profile) = &receipt.profile {
            edges.push(Edge::Profile(profile.clone()));
        }
        result.record(receipt.handle.clone(), edges);
    }
    result
}

fn control(child: &str, row: &Value) -> Result<Control, Failure> {
    Ok(Control {
        child: child.to_string(),
        callback: text(&row[0])?,
        trigger: text(&row[1])?,
        kind: text(&row[2])?,
        writes: serde_json::from_value(row[3].clone()).map_err(invalid)?,
    })
}

// A literal-image fallback and the registry can see the same assignment.
// Give it to the registry only when the complete scalar transfer and its
// constructor agree on the parent. Keep the candidate in the field inventory.
fn scalar_children<'a>(
    parents: &Routes,
    factories: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<Names, Failure> {
    let mut owned = Names::new();
    for (child, owner) in factories {
        let Some(other) = parents.get(child) else {
            continue;
        };
        if owner.is_empty() || owner != other {
            return Err(Failure::InvalidPlan(format!(
                "Conflicting constructors for {child}: {owner} and {other}"
            )));
        }
        owned.insert(child.to_owned());
    }
    Ok(owned)
}

pub(super) fn compile(
    ast: &mut Analysis<'_>,
    project: &mut Analysis<'_>,
    providers: super::live_providers::Providers,
    scripts: super::live_ui::Executable<'_>,
    mut input: Inputs<'_>,
) -> Result<(Value, BTreeMap<String, Widget>), Failure> {
    let data = input.projection;
    let builders = object(data, "dialogs")?;
    let children = object(data, "children")?;
    let mut fields = std::mem::take(&mut input.dialogs);
    fields.extend(input.controls.iter().map(|f| Field {
        path: f.path.clone(),
        kind: f.kind.clone(),
        axes: f.axes.clone(),
    }));
    let indexed = super::indexed_ui::compile(&input, &fields)?;
    let scalar = super::scalar_ui::compile(&input, &fields)?;
    let mut parents = Routes::new();
    for (child, row) in children {
        parents.insert(child.clone(), text(&row[0])?);
    }
    let initializers: Vec<(String, String)> =
        serde_json::from_value(input.triggers["initializers"].clone()).map_err(invalid)?;
    let (shared, shared_notes, shared_steps) = shared_fields(
        data,
        input.source,
        &fields,
        input.imports,
        input.stock,
        initializers.iter().map(|(_, cb)| cb.clone()).collect(),
    )?;
    let blocked: Names = shared.union(input.shared).cloned().collect();
    let mut layout = Layout::new(
        &fields,
        input.stock.union(&blocked).cloned().collect(),
        parents,
        builders.keys().cloned().collect(),
    );
    let mut notes = vec![];
    let mut deferred = BTreeSet::new();
    for (owner, row) in object(data, "presets")? {
        let preset = Preset::from_value(row).map_err(Failure::InvalidPlan)?;
        if layout.accepts(owner, &preset) {
            notes.push(preset.note(owner));
        } else {
            layout.builders.remove(owner);
            deferred.insert(owner.clone());
            for child in preset.members {
                layout.parents.remove(&child);
            }
        }
    }
    let mut families = vec![];
    for (path, row) in object(data, "private")? {
        if layout.builders.contains(path) {
            families.push((
                path.clone(),
                serde_json::from_value(row.clone()).map_err(invalid)?,
            ));
        }
    }
    let mut flags = vec![];
    for (child, row) in object(data, "flag_controls")? {
        flags.push(control(child, row)?);
    }
    let mut images = vec![];
    for (child, row) in object(data, "staged_images")? {
        let profile = row
            .as_array()
            .ok_or_else(|| Failure::Query("Expected staged control".into()))?
            .iter()
            .skip(7)
            .map(text)
            .collect::<Result<_, _>>()?;
        images.push(Staged {
            control: control(child, row)?,
            fade: row[4].as_bool().unwrap_or(false),
            members: serde_json::from_value(row[5].clone()).map_err(invalid)?,
            profile,
        });
    }
    // scalar_ui::compile has already validated a one-to-one projection
    // of factory declarations into complete, ordered transfer steps.
    let registered_children = scalar_children(
        &layout.parents,
        input
            .private
            .factories
            .code
            .iter()
            .map(|(child, (owner, _))| (child.as_str(), owner.as_str())),
    )?;
    let links = layout.parents.clone();
    let policy = children::Inputs {
        factories: input
            .private
            .factories
            .code
            .iter()
            .map(|(key, (parent, body))| (key.clone(), !parent.is_empty(), body.clone()))
            .collect(),
        guards: input.private.layers.1.clone(),
        builders: layout.builders.clone(),
        parents: layout.parents,
        specialized: input.stock.union(&registered_children).cloned().collect(),
        shared: blocked.clone(),
        workers: workers(input.receipts),
        images,
        imports: input.imports.clone(),
        copies: serde_json::from_value(data["copies"].clone()).map_err(invalid)?,
        image_candidates: object(data, "staged_images")?.keys().cloned().collect(),
        flags,
        initializers: initializers.iter().cloned().collect(),
        families,
        ..Default::default()
    }
    .plan(&fields);
    notes.extend(policy.notes);
    let mut captions = BTreeMap::new();
    let mut caption_steps = vec![];
    let mut overrides = BTreeMap::new();
    for family in super::dialog_bindings::captions(
        &input,
        links.clone(),
        policy
            .eligible
            .intersection(&layout.builders)
            .cloned()
            .collect(),
        &shared,
        initializers.into_iter().map(|(_, cb)| cb).collect(),
    )? {
        notes.extend(family.report);
        for (path, r) in family.labels {
            use ums_galaxy::transfer::shared::{Factory, Pass, Shared, Stock};
            let caption = Shared {
                factory: Some(Factory {
                    dependency: r.guard.clone(),
                    ..Factory::default()
                }),
                owner: true,
                stock: Stock::Caption { active: true },
                ..Shared::default()
            };
            let width = input
                .controls
                .iter()
                .find(|f| f.path == path)
                .and_then(|f| f.axes.first())
                .and_then(|(_, n)| n.parse().ok())
                .ok_or_else(|| Failure::InvalidPlan(format!("Missing seat count for {path}")))?;
            let emit = |pass| {
                caption
                    .emit(&path, "Control", Some(width), pass, false)
                    .map_err(Failure::InvalidPlan)
            };
            caption_steps.push(json!([
                path,
                emit(Pass::Save)?,
                emit(Pass::Check)?,
                emit(Pass::Prepare)?,
                emit(Pass::Readback)?
            ]));
            captions.insert(
                path,
                json!([family.parent, family.anchor, r.body, r.guard, r.function]),
            );
        }
        overrides.insert(family.parent, family.trimmed);
    }
    notes.extend(super::dialog_bindings::events(&input, &policy.children)?);
    let dedicated: Names = policy
        .staged
        .iter()
        .chain(&policy.direct)
        .map(|(p, _)| p.clone())
        .collect();
    let delayed = super::dialog_bindings::delayed(&input, &mut notes)?;
    let mut reserved: Names = blocked.clone();
    reserved.extend(input.worker_images.keys().cloned());
    reserved.extend(policy.children.iter().cloned());
    reserved.extend(policy.private.iter().cloned());
    reserved.extend(input.stock.iter().cloned());
    for parts in [&indexed, &scalar, &scalar["retained"]] {
        for step in parts["steps"].as_array().into_iter().flatten() {
            reserved.insert(text(&step[0])?);
        }
    }
    let mut live =
        ast.in_project(|tree| super::live_ui::compile(tree, &input, &fields, &reserved, scripts))?;
    // Startup roots determine whether a cursor can be replayed safely.
    // Resolve them before assigning property codecs to split controls.
    providers.describe(project, input.source, &mut live)?;
    let mut built = super::live_builders::Builders::collect(&input, &live)?;
    let (bindings, selectors) = super::dialog_bindings::bind(
        &input,
        &fields,
        links
            .into_iter()
            .filter(|(p, _)| policy.children.contains(p) && !dedicated.contains(p))
            .collect(),
        &notes,
        &delayed,
        &built,
    )?;

    built.apply(input.controls, &bindings, &mut live)?;
    // Startup consumes a copy of the control verdicts. Keep the actual
    // constructor and property dependencies for the phase linker as well.
    live["constructed"]["approvals"] = json!(bindings
        .edits
        .iter()
        .map(|(_, line)| line)
        .collect::<Vec<_>>());
    live["constructed"]["bindings"] = json!(bindings.built);
    live["constructed"]["absolute"] = json!(bindings.absolute);
    live["constructed"]["grids"] = json!(bindings.grids);
    live["constructed"]["samples"] = json!(bindings.samples);
    notes.extend(bindings.records);
    let mut helpers = vec![];
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let stages = policy.staged.into_iter().collect::<BTreeMap<_, _>>();
    let mut steps = vec![];
    let mut checks = vec![];
    let mut readback = vec![];
    let mut controls = BTreeMap::new();
    let mut emit = |child: &str, widget: Widget, notes: &mut Vec<String>| -> Result<(), Failure> {
        let save = plan
            .row(child, "Control", vec![], Phase::Save)
            .map_err(Failure::InvalidPlan)?;
        let prepare = plan
            .row(child, "Control", vec![], Phase::Prepare)
            .map_err(Failure::InvalidPlan)?;
        let capture = widget
            .capture(&plan, &save, &save.key_line)
            .map_err(Failure::InvalidPlan)?;
        let restore = widget.prepare(&plan, &prepare);
        let mut write = save.begin();
        write.extend(save.finish(&capture.code).map_err(Failure::InvalidPlan)?);
        let mut load = prepare.begin();
        load.extend(
            prepare
                .finish(&restore.code)
                .map_err(Failure::InvalidPlan)?,
        );
        checks.extend(capture.checks);
        // Worker image recovery binds the new ID inline. It does not emit
        // a separate property readback, so never publish an empty verifier.
        if widget.worker.is_none() || !capture.readback.is_empty() {
            readback.push(capture.readback.join("\n"));
        }
        notes.extend(capture.report);
        controls.insert(child.to_owned(), widget);
        steps.push(json!([child, write.join("\n"), load.join("\n")]));
        Ok(())
    };
    for (child, recipe) in input.worker_images {
        if !input.controls.iter().any(|f| f.path == *child) {
            return Err(Failure::InvalidPlan(format!(
                "Worker image has no storage: {child}"
            )));
        }
        notes.extend(ums_galaxy::inventory::policy::Widget::Image.report(child, "Control"));
        emit(
            child,
            Widget {
                worker: Some(recipe.clone()),
                ..Default::default()
            },
            &mut notes,
        )?;
    }
    for (child, row) in children {
        if input.worker_images.contains_key(child) || registered_children.contains(child) {
            continue;
        }
        if !policy.children.contains(child) {
            deferred.insert(child.clone());
            continue;
        }
        let key = binding_key(child, "Control");
        let body = ast.guarded_dialog(text(&row[1])?, &key, false)?;
        let owner = text(&row[0])?;
        let (code, note) = dialogs::constructor(child, Some(&owner), &body, &key);
        notes.extend(note);
        helpers.push((child.clone(), "Control", code));
        let widget = Widget {
            parent: Some(owner),
            scroll: bindings.scroll.contains(child),
            built: bindings.built.get(child).cloned(),
            list: bindings
                .lists
                .get(child)
                .and_then(|_| bindings.built.get(child))
                .map(|r| r.0.clone()),
            anchor: bindings.anchors.get(child).cloned(),
            inherited: bindings.inherited.contains(child),
            stage: stages.get(child).map(|(name, _)| name.clone()),
            position: Some(Position {
                sample: bindings.samples.get(child).map(u32::to_string),
                // Recovery's direct private children are literal NativeLib
                // buttons or labels. Only flag and caption writes survive
                // that proof. Do not extend it to staged worker bindings.
                absolute: bindings.absolute.contains(child)
                    || policy.direct.iter().any(|(path, (kind, _))| {
                        path == child && matches!(kind.as_str(), "label" | "button")
                    }),
                ..Default::default()
            }),
            ..Default::default()
        };
        // The builder already reports its fixed children. Private startup
        // labels and buttons use the same sampling mode without a builder.
        if widget.position.as_ref().is_some_and(|p| p.absolute)
            && !bindings.absolute.contains(child)
        {
            notes.push(format!("AbsoluteLayout47\tControl\t{child}"));
        }
        emit(child, widget, &mut notes)?;
    }
    let mut recipes_for_startup = Vec::new();
    let mut registered = BTreeSet::new();
    for (path, recipe) in builders {
        // An include-owned record must go through the allocation registry.
        // Never install a second independent scalar constructor for it.
        if input
            .imports
            .contains(ums_galaxy::inventory::domains::root(path))
            && data["widgets"]["registrations"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r[0] == *path && r[1] == "Dialog"))
        {
            registered.insert(path);
            continue;
        }
        if !layout.builders.contains(path) || !policy.eligible.contains(path) {
            deferred.insert(path.clone());
            continue;
        }
        let key = binding_key(path, "Dialog");
        let source = overrides.remove(path).unwrap_or(text(recipe)?);
        recipes_for_startup.push((path.clone(), source.clone()));
        let body = ast.guarded_dialog(source, &key, false)?;
        let (code, _) = dialogs::constructor(path, None, &body, &key);
        helpers.push((path.clone(), "Dialog", code));
    }
    let recipes: BTreeMap<_, _> = data
        .as_object()
        .ok_or_else(|| Failure::Query("Expected dialog projection".into()))?
        .iter()
        .filter(|(k, _)| {
            !matches!(
                k.as_str(),
                "activeCaptions"
                    | "startupEdges"
                    | "sharedStartup"
                    | "functions"
                    | "ownerGlobals"
                    | "ownerLazy"
                    | "widgets"
                    | "wholeRecords"
                    | "sharedUses"
                    | "sharedChecks"
                    | "attachedButtons"
                    | "sharedComparisons"
                    | "triggers"
            )
        })
        .collect();
    for (name, recipe, release_image) in
        serde_json::from_value::<Vec<(String, String, bool)>>(live["windows"].clone())
            .map_err(invalid)?
    {
        let key = binding_key(&name, "Dialog");
        let body = ast.guarded_dialog(recipe, &key, release_image)?;
        let (code, _) = dialogs::constructor(&name, None, &body, &key);
        helpers.push((name, "Dialog", code));
    }
    // A window with a dedicated constructor already owns its child lifecycle.
    // Only the remaining windows participate in independent slot scans.
    reserved.extend(
        helpers
            .iter()
            .filter(|(_, kind, _)| *kind == "Dialog")
            .map(|(p, _, _)| p.clone()),
    );
    let selected = super::selected_ui::compile(ast, &input, &fields, &reserved, &live)?;
    let properties = super::live_properties::compile(&input, &live, &selected, &delayed)?;
    let delayed = ums_galaxy::transfer::clicks::emit(delayed).map_err(Failure::InvalidPlan)?;
    live["properties"] = properties;
    live["selected"] = selected;
    let startup = super::startup_windows::Inputs {
        fields: &fields,
        live: &live,
        builders: recipes_for_startup,
        private: &policy.private,
        built: bindings.built,
        notes: &notes,
        approvals: bindings.edits.into_iter().map(|(_, r)| r).collect(),
    }
    .compile(ast, &input)?;
    live["startup"] = startup;
    let private = policy.private.into_iter().collect::<BTreeSet<_>>();
    let direct = policy.direct.into_iter().collect::<BTreeMap<_, _>>();
    Ok((
        json!({"live":live,"indexed":indexed,"scalar":scalar,"sharedSteps":shared_steps,"captionSteps":caption_steps,"delayed":delayed,"selectors":selectors,"captions":captions,"registered":registered,"recipes":recipes,"steps":steps,"checks":checks,"readback":readback,"stages":stages,"shared":shared_notes,"helpers":helpers,"private":private,"flags":direct,"modules":policy.lines,"report":notes,"deferred":deferred}),
        controls,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_registered_factory_supersedes_a_child_fallback() {
        let parents = Routes::from([
            ("icon".into(), "top".into()),
            ("other".into(), "side".into()),
        ]);
        let registered = [("top", ""), ("icon", "top"), ("extra", "panel")];
        let owners = scalar_children(&parents, registered.into_iter()).unwrap();
        assert_eq!(owners, Names::from(["icon".into()]));
        assert!(scalar_children(&parents, [("icon", "side")].into_iter()).is_err());
    }
}
