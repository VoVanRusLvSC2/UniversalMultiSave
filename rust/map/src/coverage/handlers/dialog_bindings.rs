//! Adapter between Recovery AST facts and the shared stock-control planner.
//! All constructor, mutation and event evidence must come from the same tree.
use super::{
    dialog_families::{invalid, text, Inputs},
    Failure,
};
use serde_json::{json, Value};
use ums_galaxy::transfer::{registry::cursor::External, selectors};
use ums_galaxy::{
    inventory::{dialog_projection, policy::Field},
    transfer::{
        active_captions::{self, Family},
        builder::bind::{output::Update, Source},
        projection::Effects,
        registry::{lists::Recipe, Inventory},
        Names, Routes,
    },
};

fn rows<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v[k].as_array().into_iter().flatten()
}
macro_rules! decode {
    ($v:expr) => {
        serde_json::from_value($v.clone()).map_err(invalid)?
    };
}
pub(super) fn effects(row: &Value) -> Result<(String, Effects), Failure> {
    Ok((
        text(&row[0])?,
        Effects {
            makers: decode!(row[1]),
            writes: decode!(row[2]),
            events: decode!(row[3]),
            escapes: decode!(row[4]),
            baseline: decode!(row[5]),
        },
    ))
}
pub(super) fn locations(data: &Value, key: &str) -> Result<Vec<(usize, String)>, Failure> {
    rows(data, key)
        .map(|row| Ok((decode!(row[0]), text(&row[1])?)))
        .collect()
}
pub(super) fn inventory(w: &Value) -> Result<Inventory, Failure> {
    let mut inventory = Inventory {
        sites: decode!(w["widgetOwners"]),
        native: locations(w, "rawControls")?,
        anchors: locations(w, "relativeControls")?,
        registrations: decode!(w["registrations"]),
        writes: decode!(w["invalidWrites"]),
        destroyed: decode!(w["destroyed"]),
        ..Default::default()
    };
    for row in rows(w, "linkedControls") {
        inventory
            .layout
            .anchors
            .push(ums_galaxy::transfer::registry::layout::Anchor {
                site: decode!(row[0]),
                kind: text(&row[1])?,
                borrowers: decode!(row[3][0]),
                copied: row[3][1].as_array().is_none_or(|a| !a.is_empty()),
            });
    }
    for row in rows(w, "unboundChildren") {
        inventory.unbound.push((text(&row[0])?, decode!(row[2])));
    }
    for row in rows(w, "widgetRetirements") {
        inventory
            .retirements
            .push((text(&row[0])?, decode!(row[1])));
    }
    Ok(inventory)
}

// A synchronous dispatch may follow a named child's publication. Its
// proof protects the control cursor only within the linked call graph.
// Feed the candidate through the same all-writers and import checks as
// other cursor proofs, without making it an independent raw factory.
fn include_dispatched_children(
    flow: &mut ums_galaxy::transfer::registry::cursor::Flow,
    widgets: &Value,
    children: &Routes,
) -> Result<(), Failure> {
    for pair in rows(widgets, "dispatchControls") {
        let site: usize = decode!(pair[0][0]);
        let Some((path, role, owner)) = flow.sites.get(site) else {
            return Err(Failure::InvalidPlan(
                "Unknown dispatched control site".into(),
            ));
        };
        let kind = text(&pair[0][1])?;
        let Some(expected) = children.get(path) else {
            continue;
        };
        let mut published =
            rows(widgets, "dispatchParents").filter(|link| link[0].as_u64() == Some(site as u64));
        let implicit = if let Some(link) = published.next() {
            let slot: usize = decode!(link[1]);
            published.next().is_none()
                && owner.starts_with('#')
                && flow.sites.get(slot).is_some_and(|(dialog, ty, token)| {
                    ty == "Dialog" && token == owner && dialog == expected
                })
                && flow
                    .sites
                    .iter()
                    .filter(|(dialog, ty, token)| {
                        ty == "Dialog" && (dialog == expected || token == owner)
                    })
                    .count()
                    == 1
        } else {
            false
        };
        if role == "Control"
            && !path.contains('[')
            && (expected == owner || implicit)
            && matches!(
                kind.as_str(),
                "c_triggerControlTypeLabel"
                    | "c_triggerControlTypeImage"
                    | "c_triggerControlTypeButton"
                    | "c_triggerControlTypeEditBox"
            )
        {
            flow.pending
                .push(ums_galaxy::transfer::registry::cursor::Candidate {
                    site,
                    kind,
                    symbols: decode!(pair[1]),
                });
        }
    }
    Ok(())
}

// Keep slot classification separate from replay. Each argument of a
// private callback may be fed by several independently owned arrays.
// Only the fields whose *every* borrower has a committed control slot
// can contribute effects to the stock constructor planner.
pub(super) fn bind_borrowers(
    w: &mut Value,
    candidates: &[ums_galaxy::inventory::widget_sites::Borrow],
    controls: &[Field],
    frames: &[String],
    notes: &mut Vec<String>,
) -> Result<(), Failure> {
    use ums_galaxy::transfer::registry::layout::declaration;
    if candidates.is_empty() {
        return Ok(());
    }
    let tracked = controls
        .iter()
        .map(|f| (declaration(&f.path), f.path.as_str()))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut verified = Names::new();
    let mut rejected = Names::new();
    let mut records = vec![];
    for row in rows(w, "borrowedControls") {
        let binding: ums_galaxy::inventory::widget_sites::Borrow = decode!(row);
        let ((callback, local), fields, private) = &binding;
        let slot = (|| {
            if !candidates.contains(&binding) {
                return None;
            }
            let paths = fields
                .iter()
                .map(|f| tracked.get(f).copied())
                .collect::<Option<Vec<_>>>()?;
            let [_, mailbox, _] = private.as_slice() else {
                return None;
            };
            let all = || frames.iter().chain(notes.iter());
            let mut slots = all().filter_map(|s| {
                let mut parts = s.strip_prefix("WaitControl48\t")?.split('\t');
                let id = parts.next()?;
                (parts.next()? == callback
                    && parts.next()? == local
                    && parts.next()?.starts_with("uwDatacontrol"))
                .then_some(id)
            });
            let id = slots.next()?;
            let private = format!("PrivateCallback\t{id}\t{callback}");
            if slots.next().is_some() || !all().any(|r| r == &private) {
                return None;
            }
            Some(format!(
                "IndexedBorrow99\t{id}\t{callback}\t{local}\t{mailbox}\t{}",
                paths.join(",")
            ))
        })();
        if let Some(record) = slot {
            records.push(record);
            verified.extend(fields.iter().cloned());
        } else {
            rejected.extend(fields.iter().cloned());
        }
    }
    notes.extend(records);
    verified.retain(|f| !rejected.contains(f) && rows(w, "borrowedOnly").any(|r| r == f));
    if verified.is_empty() {
        return Ok(());
    }
    // Both the stock control and the dialog owner must see the same writers.
    // Keep an ordinary effect row authoritative if one already exists.
    let extra = rows(w, "workerEffects")
        .filter(|row| {
            row[0].as_str().is_some_and(|p| verified.contains(p))
                && !rows(w, "controlEffects").any(|r| r[0] == row[0])
        })
        .cloned()
        .collect::<Vec<_>>();
    if !extra.is_empty() {
        w["controlEffects"]
            .as_array_mut()
            .ok_or_else(|| Failure::Query("Missing UI effects".into()))?
            .extend(extra);
    }
    Ok(())
}

pub(super) fn bind(
    input: &Inputs<'_>,
    fields: &[Field],
    parents: Routes,
    notes: &[String],
    delayed: &ums_galaxy::transfer::clicks::Clicks,
    split: &super::live_builders::Builders,
) -> Result<(Update, selectors::Emitted), Failure> {
    if parents.is_empty() && split.raw.is_empty() {
        return Ok(Default::default());
    }
    let data = input.projection;
    let w = &data["widgets"];
    let mut source = Source::default();
    for path in rows(w, "activeImages") {
        source.evidence.active_images.insert(text(path)?);
    }
    let mut report = notes.to_vec();
    split.attach(input, &mut source, &mut report)?;
    for field in fields {
        if let Some(parent) = parents.get(&field.path) {
            report.push(format!(
                "Partial\tControl\t{}\tRecreate under {parent}",
                field.path
            ));
        }
        if !field.axes.is_empty() {
            source.fields.insert(field.path.clone(), field.axes.clone());
        }
    }
    for (name, (a, b, c, n)) in input.labels {
        source.scroll.insert(
            name.clone(),
            vec![a.clone(), b.clone(), c.clone(), n.to_string()],
        );
    }
    source.evidence.children = parents;
    source.evidence.delayed = delayed.clone().into_iter().collect();
    source.evidence.external = input.imports.clone();
    source
        .evidence
        .excluded
        .extend(input.shared.iter().cloned());
    if let Some(records) = data["retained"].as_object() {
        for (parent, item) in records {
            for path in item[2].as_array().into_iter().flatten() {
                source
                    .evidence
                    .retained
                    .insert((parent.clone(), text(path)?));
            }
        }
    }
    for row in rows(w, "placementHosts") {
        let hosts: Vec<String> = decode!(row[1]);
        source
            .evidence
            .hosts
            .entry(text(&row[0])?)
            .or_default()
            .extend(hosts);
    }
    let mut inventory = inventory(w)?;
    let mut flow = super::live_ui::flow(w)?;
    include_dispatched_children(&mut flow, w, &source.evidence.children)?;
    flow.guarded = ums_galaxy::transfer::builder::bind::Scope::from_rows(&report)
        .map_err(Failure::InvalidPlan)?
        .cursor_guards(&split.raw)
        .unwrap_or_default();
    // A symbol exposed to another source can invalidate LastCreated.
    // Reject the whole declaration if any of its writers escapes.
    let (claims, rejected) = flow
        .classify(&External::Symbols(input.imports.clone()))
        .map_err(Failure::InvalidPlan)?;
    source.mixed.sites = super::live_ui::cell_sites(
        w,
        &inventory.sites,
        claims.iter().map(|&i| {
            let c = &flow.pending[i];
            (c.site, c.kind.clone())
        }),
    )?;
    for index in claims {
        let c = &flow.pending[index];
        inventory.native.push((c.site, c.kind.clone()));
    }
    inventory.native.sort_by_key(|r| r.0);
    source.sites.owners = inventory.sites.iter().map(|r| r.0.clone()).collect();
    source.sites.named = locations(w, "namedAnchors")?;
    source.sites.relative = inventory.anchors.clone();
    source.sites.checked = decode!(w["checkedListeners"]);
    for row in rows(w, "controlEffects") {
        if !rejected.contains(&text(&row[0])?) {
            source.sites.effects.push(effects(row)?);
        }
    }
    for row in rows(w, "selectionEffects") {
        source
            .sites
            .selections
            .push((decode!(row[0]), effects(&row[1])?));
    }
    for row in rows(w, "stagedControls") {
        let (child, ops) = effects(&row[2])?;
        source
            .stages
            .push((text(&row[0])?, text(&row[1])?, child, ops));
    }
    for receipt in input.receipts {
        for (step, (path, child)) in &receipt.targets {
            if *child {
                source.edges.push((
                    path.clone(),
                    receipt.owner.to_string(),
                    receipt.handle.clone(),
                    step.to_string(),
                ));
            }
        }
    }
    let triggers: Vec<(String, String)> = decode!(input.triggers["fixed"]);
    source.triggers = triggers.into_iter().collect();
    source.layouts = decode!(w["stagedPositions"]);
    source.priors = decode!(w["priorPositions"]);
    for row in rows(w, "registeredLists") {
        let recipe = Recipe {
            labels: decode!(row[3]),
            selected: decode!(row[4]),
            publication: decode!(row.get(5).unwrap_or(&json!(0))),
            layout: decode!(row.get(6).unwrap_or(&json!([]))),
            writers: decode!(row.get(7).unwrap_or(&json!([]))),
        };
        let j = recipe.journal().map_err(Failure::InvalidPlan)?;
        source.lists.push((
            decode!(row[0]),
            text(&row[1])?,
            decode!(row[2]),
            recipe.labels,
            j.selected,
            j.publication,
            j.layout,
            j.writers,
        ));
    }
    let mut selectors = selectors::Inputs {
        controls: Default::default(),
        reconstructed: source.evidence.children.keys().cloned().collect(),
        parents: source.evidence.children.clone(),
        triggers: source.triggers.clone(),
        includes: input.imports.clone(),
        builders: source.stages.clone(),
        edges: source.edges.clone(),
    };
    for field in input.controls {
        if !field.axes.is_empty()
            && !split.raw.contains_key(&field.path)
            && !input.stock.contains(&field.path)
            && !input.shared.contains(&field.path)
        {
            selectors.controls.insert(
                selectors::shape(&field.path),
                (field.path.clone(), field.axes.clone()),
            );
            report.push(format!(
                "Partial\tControl\t{}\tExisting control",
                field.path
            ));
        }
    }
    let mut update = source
        .compile(&inventory.compile().map_err(Failure::InvalidPlan)?, &report)
        .map_err(Failure::InvalidPlan)?;
    for (i, line) in &update.edits {
        report[*i] = line.clone();
    }
    let (_, records, plans, children) = selectors.bind(&report, decode!(w["selectorArrays"]));
    update.records.extend(records);
    update.built.extend(children);
    Ok((
        update,
        selectors::emit(plans).map_err(Failure::InvalidPlan)?,
    ))
}

pub(super) fn captions(
    input: &Inputs<'_>,
    anchors: Routes,
    pending: Names,
    claimed: &Names,
    startup: Names,
) -> Result<Vec<Family>, Failure> {
    let data = input.projection;
    let w = &data["widgets"];
    if data["sharedStartup"] != true
        || rows(data, "activeCaptions").next().is_none()
        || w.get("unknownRetirement").unwrap_or(&w["all"]) != false
        || w["opaqueRetirement"] != false
    {
        return Ok(vec![]);
    }
    let mut ranges = vec![];
    for row in rows(data, "functions").filter(|r| r[2] == "UMSL47_HideDialog") {
        ranges.push((decode!(row[0]), decode!(row[1])));
    }
    let fixed: Vec<(String, String)> = decode!(input.triggers["dispatchable"]);
    let mut evidence = active_captions::Evidence {
        anchors,
        pending,
        claimed: claimed.clone(),
        excluded: input.imports.clone(),
        startup: active_captions::dispatched(
            decode!(data["startupEdges"]),
            startup,
            fixed.into_iter().collect(),
            input.imports.clone(),
        ),
        retained: !input.imports.contains("UMSL47_HideDialog")
            && dialog_projection::retained(input.source, &ranges),
        ..Default::default()
    };
    for field in input.controls {
        if let [(_, width)] = field.axes.as_slice() {
            if !input.stock.contains(&field.path) {
                if let Ok(n) = width.parse() {
                    evidence.widths.insert(field.path.clone(), n);
                }
            }
        }
    }
    for row in rows(w, "windowEffects") {
        let name = text(&row[0])?;
        if evidence.pending.contains(&name) {
            let builder = text(&data["dialogs"][&name])?;
            evidence.windows.insert(
                name,
                active_captions::Window {
                    count: decode!(row[1]),
                    writes: decode!(row[2]),
                    escapes: decode!(row[4]),
                    builder,
                },
            );
        }
    }
    let groups: Vec<active_captions::Group> = decode!(data["activeCaptions"]);
    Ok(groups
        .into_iter()
        .filter_map(|g| evidence.split(g))
        .collect())
}

/// Use the same wildcard and callback ownership proof as packed-route checks.
/// A callback subscribed to a specific old control cannot be rebound this way.
pub(super) fn events(input: &Inputs<'_>, children: &Names) -> Result<Vec<String>, Failure> {
    click_routes(input, children, &Names::new(), true)
}

pub(super) fn click_routes(
    input: &Inputs<'_>,
    children: &Names,
    projected: &Names,
    child: bool,
) -> Result<Vec<String>, Failure> {
    if children.is_empty() {
        return Ok(vec![]);
    }
    use ums_galaxy::{
        clicks,
        transfer::registry::subscriptions::{wildcards, Events},
    };
    let w = &input.projection["widgets"];
    let clicks = &w["clicks"];
    let counts = |v: &Value| {
        let mut result = std::collections::HashMap::new();
        for r in v.as_array().into_iter().flatten() {
            *result.entry(text(r)?).or_default() += 1;
        }
        Ok::<_, Failure>(result)
    };
    let mut proof = clicks::Evidence {
        local: decode!(w["localClicks"]),
        listeners: counts(&clicks[0])?,
        events: Events {
            pointers: wildcards(
                decode!(w["subscriptionCounts"]),
                decode!(w["pointerListeners"]),
            )
            .into(),
            checks: counts(&w["checkedListeners"])?.into(),
            scalar: decode!(clicks.get(1).unwrap_or(&json!([]))),
            ..Default::default()
        },
        ..Default::default()
    };
    let fixed: Vec<(String, String)> = decode!(input.triggers["fixed"]);
    if w["reverseClicks"].is_array() {
        proof.events.reverse = decode!(w["reverseClicks"]);
    }
    let mut selections = counts(&w["selectionChanged"])?;
    if child {
        let subscriptions: Vec<(String, usize)> = decode!(w["subscriptionCounts"]);
        selections.retain(|id, _| subscriptions.iter().any(|(key, n)| key == id && *n == 1));
    }
    proof.events.selections = selections.into();
    if !child {
        proof.events.indexed = decode!(w["indexedClicks"]);
        proof.excluded = decode!(w["excludedClicks"]);
        proof.predicates = decode!(w["clickPredicates"]);
        proof.selections = decode!(w["clickSelections"]);
    }
    Ok(proof.describe(&fixed.into_iter().collect(), children, projected, child))
}

/// Preserve aliases of an event target across a wait. The click journal
/// records a bit for each equal field, since several slots may share one ID.
pub(super) fn delayed(
    input: &Inputs<'_>,
    notes: &mut Vec<String>,
) -> Result<ums_galaxy::transfer::clicks::Clicks, Failure> {
    use ums_galaxy::transfer::clicks;
    let data = input.projection;
    let w = &data["widgets"];
    if rows(w, "delayedClicks").next().is_none() {
        return Ok(Default::default());
    }
    let fixed: Vec<(String, String)> = decode!(input.triggers["fixed"]);
    let listeners: Vec<String> = decode!(w["clicks"][0]);
    let records: Names = decode!(data["wholeRecords"]);
    let controls = input
        .controls
        .iter()
        .map(|f| (f.path.clone(), f.axes.clone()))
        .collect();
    let (claims, evidence) = clicks::collect(
        decode!(w["delayedClicks"]),
        &listeners,
        &fixed.into_iter().collect(),
        &controls,
        input.imports,
        &records,
    );
    notes.extend(evidence);
    Ok(claims)
}
