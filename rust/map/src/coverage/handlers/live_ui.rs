//! Project parent identities from Recovery before planning type-specific
//! property transfers. Never replace an unresolved array index with zero.
use super::{
    dialog_families::{invalid, text},
    Failure,
};
use serde_json::{json, Value};
use ums_galaxy::{
    inventory::policy::Field,
    transfer::{
        live_owners::{Dimensions, Evidence, Selector},
        owners::Owner,
        registry::layout::declaration,
        Names, Phase, Plan,
    },
};

fn rows<'a>(tree: &'a Value, key: &str) -> Result<&'a [Value], Failure> {
    match tree.get(key) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| Failure::Query(format!("Invalid owner facts: {key}"))),
    }
}
fn read<T: serde_core::de::DeserializeOwned>(tree: &Value, key: &str) -> Result<T, Failure> {
    serde_json::from_value(tree.get(key).cloned().unwrap_or_else(|| json!([])))
        .map_err(|e| Failure::Query(format!("Invalid owner facts {key}: {e}")))
}
fn index(v: &Value) -> Result<usize, Failure> {
    serde_json::from_value(v.clone()).map_err(invalid)
}
fn selectors(v: &Value) -> Option<Vec<Selector>> {
    v.as_array()?
        .iter()
        .map(|x| match x {
            Value::String(key) => Some(Selector::Literal(key.clone())),
            _ => usize::try_from(x.as_u64()?).ok().map(Selector::Axis),
        })
        .collect()
}
fn evidence(tree: &Value, external: &Names) -> Result<Evidence, Failure> {
    let w = &tree["widgets"];
    let mut facts = Evidence {
        sites: read(w, "widgetOwners")?,
        windows: read(w, "liveWindows")?,
        external: external.clone(),
        whole: read(tree, "wholeRecords")?,
        invalid: read(w, "invalidWrites")?,
        bad_windows: read(w, "badLiveWindows")?,
        excluded: read(w, "destroyed")?,
        callers: read(w, "callerOwners")?,
        ..Default::default()
    };
    for row in rows(tree, "ownerGlobals")? {
        facts.globals.insert(text(&row[0])?, text(&row[1])?);
    }
    for (name, target) in [
        ("dialogAliases", &mut facts.aliases),
        ("dialogSlots", &mut facts.dialogs),
    ] {
        for row in rows(w, name)? {
            target.insert(index(&row[0])?, text(&row[1])?);
        }
    }
    {
        for (name, target) in [
            ("registrations", &mut facts.registered),
            ("literalSlots", &mut facts.cells),
        ] {
            for row in rows(w, name)? {
                target.push((text(&row[0])?, text(&row[1])?, index(&row[2])?));
            }
        }
    }
    for row in rows(w, "parameterOwners")? {
        facts.parameters.push((
            index(&row[0])?,
            text(&row[1])?,
            selectors(&row[2]).unwrap_or_default(),
            text(&row[3])?,
        ));
    }
    for row in rows(w, "ownerIndices")? {
        facts
            .indices
            .push((text(&row[0])?, text(&row[1])?, selectors(&row[2])));
    }
    Ok(facts)
}

use ums_galaxy::transfer::{
    linked::Graph,
    live_owners::children::{self, Alternative, Cursor, Origins, SplitPlan},
    registry::cursor::{Candidate, External, Flow},
    writers::{Effects, Writers},
    Routes,
};

fn populated(v: &Value) -> bool {
    v.as_array().is_some_and(|s| !s.is_empty())
        || v.as_bool() == Some(true)
        || v.as_str().is_some_and(|s| !s.is_empty())
}

pub(super) struct Executable<'a> {
    pub code: &'a mut String,
    pub workers: &'a mut String,
    pub waits: &'a std::collections::BTreeMap<String, Vec<String>>,
    pub anchors: Names,
}
type Handoff = (String, String, Vec<Vec<String>>);
struct WritersPlan {
    kinds: Routes,
    starts: Origins,
    handoffs: Vec<Handoff>,
}

// Bind only if the lowered code still contains every expected writer. The
// publication renderer validates both halves before modifying either buffer.
fn displace(
    ast: &super::Analysis<'_>,
    scripts: Executable<'_>,
    graph: &Graph,
    requests: Vec<Handoff>,
    kinds: &mut Routes,
) -> Result<std::collections::BTreeMap<String, usize>, Failure> {
    use ums_galaxy::transfer::publications::{self, Declarations, Edits, Sites};
    let mut counts = std::collections::BTreeMap::new();
    if requests.is_empty()
        || scripts.code.contains("UMSF48_Handoff")
        || scripts.workers.contains("UMSF48_Handoff")
    {
        return Ok(counts);
    }
    let tree = ast.project_tree(&format!("{}\n{}", scripts.code, scripts.workers))?;
    if !tree["errors"].as_array().is_some_and(Vec::is_empty) {
        return Ok(counts);
    }
    let mut sites = Sites::default();
    for row in rows(&tree, "calls")? {
        if row[3] == "DialogControlLastCreated" && row[4] == 0 {
            sites.call(index(&row[0])?, index(&row[1])?, true);
        }
    }
    for row in rows(&tree["widgets"], "buttonTransfers")? {
        sites.control(
            text(&row[0])?,
            serde_json::from_value(row[1].clone()).map_err(invalid)?,
            index(&row[2])?,
            text(&row[3])?,
        );
    }
    let mut edits = Edits::new();
    for (path, kind, slots) in requests {
        if let Some(changes) = sites.buttons(
            &path,
            slots,
            &graph.owners[&path],
            &edits.keys().copied().collect(),
        ) {
            counts.insert(path.clone(), changes.len());
            kinds.insert(path, kind);
            edits.extend(changes);
        }
    }
    if !edits.is_empty() {
        let (code, workers) = publications::render(
            scripts.code,
            scripts.workers,
            edits,
            &Declarations {
                displaced: true,
                ..Default::default()
            },
        )
        .map_err(Failure::InvalidPlan)?;
        *scripts.code = code;
        *scripts.workers = workers;
    }
    Ok(counts)
}

pub(super) fn flow(w: &Value) -> Result<Flow, Failure> {
    let mut flow = Flow {
        sites: read(w, "widgetOwners")?,
        ..Default::default()
    };
    let raw = rows(w, "rawControls")?;
    for row in raw {
        flow.known.push(index(&row[0])?);
    }
    for row in rows(w, "cursorCandidates")? {
        flow.origins.insert(index(&row[0])?);
    }
    for row in rows(w, "cursorRequirements")? {
        if populated(&row[1]) {
            flow.required.insert(index(&row[0])?);
        }
    }
    let choices = rows(w, "flowControls")?;
    for item in choices {
        let r = &item[0];
        flow.pending.push(Candidate {
            site: index(&r[0])?,
            kind: text(&r[1])?,
            symbols: serde_json::from_value(item[1].clone()).map_err(invalid)?,
        });
    }
    Ok(flow)
}

fn writers(
    w: &Value,
    graph: &Graph,
    builders: &Routes,
    external: &Names,
    scripts: Option<&Executable<'_>>,
) -> Result<WritersPlan, Failure> {
    let guarded = scripts.is_none();
    let mut flow = flow(w)?;
    let raw = rows(w, "rawControls")?;
    let choices = rows(w, "flowControls")?;
    if guarded {
        flow.guarded.extend(graph.paths.keys().cloned());
    }
    let (accepted, blocked) = flow
        .classify(&External::Symbols(external.clone()))
        .map_err(Failure::InvalidPlan)?;
    let mut plan = Writers {
        bands: read(w, "writerBands")?,
        fixed: fixed(w, graph)?,
        builders: builders.keys().cloned().collect(),
        replacements: read(w, "replacedControls")?,
        seat_meters: read(w, "seatMeters")?,
        ..Default::default()
    };
    for row in rows(w, "relativeControls")? {
        plan.anchors.push((index(&row[0])?, text(&row[1])?));
    }
    for row in rows(w, "exclusiveSeats")? {
        if row.as_array().is_some_and(|a| a.len() == 2) {
            let (i, j) = (index(&row[0])?, index(&row[1])?);
            plan.seat_pairs.insert((i.min(j), i.max(j)));
        }
    }
    for row in rows(w, "controlEffects")? {
        let name = text(&row[0])?;
        if graph.paths.contains_key(&name) && !blocked.contains(&name) {
            plan.effects.entry(name).or_default().push(Effects {
                makers: serde_json::from_value(row[1].clone()).map_err(invalid)?,
                writes: serde_json::from_value(row[2].clone()).map_err(invalid)?,
                events: populated(&row[3]),
                escaped: populated(&row[4]),
                baseline: serde_json::from_value(row[5].clone()).map_err(invalid)?,
            });
        }
    }
    let mut starts = Origins::new();
    for row in raw
        .iter()
        .chain(accepted.into_iter().map(|i| &choices[i][0]))
    {
        let site = index(&row[0])?;
        let (name, _) = graph
            .sites
            .get(site)
            .ok_or_else(|| Failure::InvalidPlan("Missing UI writer".into()))?;
        starts
            .entry(name.clone())
            .or_default()
            .push(index(&row[3])?);
        let axes: Option<Vec<String>> = serde_json::from_value(row[2].clone()).map_err(invalid)?;
        plan.rows
            .push((site, text(&row[1])?, axes.unwrap_or_default()));
    }
    if let Some(script) = scripts {
        plan.stock = script.anchors.clone();
        for borrow in rows(w, "waitBorrows")? {
            let record = &borrow[0];
            let site = index(&record[0])?;
            let Some((field, _)) = graph.sites.get(site) else {
                continue;
            };
            let Some(found) = script.waits.get(field) else {
                continue;
            };
            let mut callers: Vec<String> =
                serde_json::from_value(borrow[1].clone()).map_err(invalid)?;
            let mut active = found.clone();
            callers.sort_unstable();
            active.sort_unstable();
            if !callers.is_empty() && active == callers {
                let axes: Option<Vec<String>> =
                    serde_json::from_value(record[2].clone()).map_err(invalid)?;
                plan.rows
                    .push((site, text(&record[1])?, axes.unwrap_or_default()));
            }
        }
    }
    plan.rows.sort_by_key(|r| r.0);
    // Overwritten allocations require a separate displaced-handle journal.
    let mut out = WritersPlan {
        kinds: Routes::new(),
        starts,
        handoffs: vec![],
    };
    for (p, k, slots) in plan.classify(graph).map_err(Failure::InvalidPlan)? {
        if let Some(axes) = slots {
            out.handoffs.push((p, k, axes));
        } else {
            out.kinds.insert(p, k);
        }
    }
    Ok(out)
}

use super::dialog_bindings::{effects, locations};
use ums_galaxy::transfer::{
    cells,
    linked::{Constraints, Fixed},
    profiles::Meter,
    registry::{labels, layout::Anchor},
};

fn fixed(w: &Value, graph: &Graph) -> Result<Fixed, Failure> {
    let edges = read::<Vec<(usize, String, String)>>(w, "fixedLinks")?;
    let mut eligible = Names::new();
    if !edges.is_empty() {
        for row in rows(w, "controlEffects")? {
            let (name, e) = effects(row)?;
            if Meter::Fixed.accepts(
                &e.makers,
                &e.writes.into_iter().collect(),
                !e.events.is_empty(),
                !e.escapes.is_empty(),
                &e.baseline,
            ) {
                eligible.insert(name);
            }
        }
    }
    Ok(graph.fixed(&eligible, edges))
}

pub(super) fn cell_sites(
    w: &Value,
    owners: &[(String, String, String)],
    extra: impl Iterator<Item = (usize, String)>,
) -> Result<Vec<cells::Site>, Failure> {
    let limits: Vec<(usize, i64, i64)> = read(w, "cellRanges")?;
    if limits.is_empty() {
        return Ok(vec![]);
    }
    let mut sites: Vec<_> = owners
        .iter()
        .map(|(p, k, _)| cells::Site {
            owner: (k == "Control").then(|| p.clone()),
            ..Default::default()
        })
        .collect();
    let count = sites.len();
    let site = |i: usize| {
        if i < count {
            Ok(i)
        } else {
            Err(Failure::InvalidPlan("Missing range site".into()))
        }
    };
    for (i, lo, hi) in limits {
        let n = site(i)?;
        sites[n].limits.push((lo, hi));
    }
    for (i, kind) in locations(w, "rawControls")?.into_iter().chain(extra) {
        let n = site(i)?;
        sites[n].kinds.push(kind);
    }
    for (i, _) in locations(w, "relativeControls")? {
        let n = site(i)?;
        sites[n].relative = true;
    }
    Ok(sites)
}

fn partitions(w: &Value, graph: &Graph, kinds: &Routes) -> Result<cells::Choices, Failure> {
    let sites = cell_sites(
        w,
        &read::<Vec<(String, String, String)>>(w, "widgetOwners")?,
        std::iter::empty(),
    )?;
    if sites.is_empty() {
        return Ok(vec![]);
    }
    let mut bounds = std::collections::BTreeMap::new();
    for path in graph.owners.keys() {
        if !path.ends_with("[i0]") || kinds.contains_key(path) {
            continue;
        }
        if let [(_, limit)] = graph.dimensions[path].as_slice() {
            bounds.insert(
                path.clone(),
                limit
                    .parse()
                    .map_err(|_| Failure::InvalidPlan(format!("Invalid size for {path}")))?,
            );
        }
    }
    Ok(cells::candidates(&sites, bounds))
}

fn retained_labels(
    w: &Value,
    graph: &Graph,
    builders: &Routes,
    external: &Names,
    triggers: &Value,
) -> Result<Vec<(String, String)>, Failure> {
    let mut candidates = labels::Candidates::default();
    for r in rows(w, "retainedLabels")? {
        candidates.families.push(labels::Sequence {
            field: text(&r[0])?,
            parent: text(&r[1])?,
            steps: serde_json::from_value(r[2].clone()).map_err(invalid)?,
            indices: serde_json::from_value(r[3].clone()).map_err(invalid)?,
            helpers: serde_json::from_value(r[4].clone()).map_err(invalid)?,
        });
    }
    if candidates.families.is_empty() {
        return Ok(vec![]);
    }
    for row in rows(w, "controlEffects")? {
        candidates.effects.push(effects(row)?);
    }
    let (mut inventory, _) = super::shared_ui::facts(w)?;
    inventory.anchors = locations(w, "relativeControls")?;
    for (site, kind, _, (borrowers, copies)) in &graph.links {
        inventory.layout.anchors.push(Anchor {
            site: *site,
            kind: kind.clone(),
            borrowers: borrowers.clone(),
            copied: !copies.is_empty(),
        });
    }
    for row in rows(w, "unboundChildren")? {
        inventory.unbound.push((text(&row[0])?, index(&row[2])?));
    }
    for row in rows(w, "widgetRetirements")? {
        inventory.retirements.push((text(&row[0])?, text(&row[1])?));
    }
    let registry = inventory.compile().map_err(Failure::InvalidPlan)?;
    let report: Vec<String> = read(triggers, "report")?;
    candidates
        .resolve(
            &registry,
            &graph.owners,
            &builders.keys().cloned().collect(),
            external,
            &report,
        )
        .map_err(Failure::InvalidPlan)
}

fn branches(
    w: &Value,
    graph: &mut Graph,
    fields: &[(String, String, String)],
    builders: &Routes,
    external: &Names,
    kinds: &mut Routes,
    notes: &mut Vec<String>,
) -> Result<(), Failure> {
    let candidates = rows(w, "branchFactories")?;
    let invalid: Names = read(w, "invalidWrites")?;
    let destroyed: Names = read(w, "destroyed")?;
    let mut counts = std::collections::HashMap::new();
    for r in candidates {
        *counts.entry(text(&r[0])?).or_insert(0) += 1;
    }
    for r in candidates {
        let (key, host, maker, helper) = (text(&r[0])?, text(&r[1])?, text(&r[2])?, text(&r[3])?);
        let Some(root) = key.strip_suffix("[]") else {
            continue;
        };
        let Some(body) = builders.get(&host) else {
            continue;
        };
        if counts[&key] != 1
            || invalid.contains(&host)
            || destroyed.contains(&host)
            || [root, &host, &maker, &helper]
                .iter()
                .any(|name| external.contains(*name))
            || body.contains(&helper)
            || body.contains(root)
        {
            continue;
        }
        if !fields
            .iter()
            .any(|(path, _, kind)| path == &host && kind == "Dialog")
        {
            continue;
        }
        let Some((child, _, _)) = fields.iter().find(|(path, name, kind)| {
            name == &key && kind == "Control" && graph.dimensions[path].len() == 1
        }) else {
            continue;
        };
        if graph.owners.contains_key(child) {
            continue;
        }
        let Some(suffix) = maker.strip_prefix("libNtve_gf_CreateDialogItem") else {
            continue;
        };
        let effects: Vec<String> =
            serde_json::from_value(r[5].clone()).map_err(super::dialog_families::invalid)?;
        let calls = index(&r[4])?;
        graph.owners.insert(child.clone(), host.clone());
        kinds.insert(child.clone(), format!("c_triggerControlType{suffix}"));
        notes.push(format!("SplitChild48\tControl\t{child}\t{host}"));
        notes.push(format!(
            "BranchOwner49\tControl\t{child}\t{host}\t{helper}\t{calls}\t{maker}\t{}",
            effects.join(",")
        ));
    }
    Ok(())
}

pub(super) fn compile(
    ast: &mut super::Analysis<'_>,
    input: &super::dialog_families::Inputs<'_>,
    fields: &[Field],
    reserved: &Names,
    scripts: Executable<'_>,
) -> Result<Value, Failure> {
    let (source, tree, external) = (input.source, input.projection, input.imports);
    let w = &tree["widgets"];
    if w.get("unknownRetirement").unwrap_or(&w["all"]) != false {
        return Ok(json!({"loops":[],"links":[],"report":[],"modules":[],"windows":[]}));
    }
    let mut dims = Dimensions::new();
    let mut candidates = vec![];
    for f in fields {
        if reserved.contains(&f.path) || input.selections.routes.contains_key(&declaration(&f.path))
        {
            continue;
        }
        dims.insert(f.path.clone(), f.axes.clone());
        candidates.push((f.path.clone(), declaration(&f.path), f.kind.clone()));
    }
    let facts = evidence(tree, external)?;
    let mut graph = Graph {
        sites: facts
            .sites
            .iter()
            .map(|(name, role, _)| (name.clone(), role.clone()))
            .collect(),
        dimensions: dims.clone(),
        ..Default::default()
    };
    let publications = children::Publications {
        registrations: facts.registered.clone(),
        cells: if w.get("projectedSlots").is_some() {
            read(w, "projectedSlots")?
        } else {
            facts.cells.clone()
        },
    };
    let parents = facts
        .resolve(candidates.clone(), dims.clone())
        .map_err(Failure::InvalidPlan)?;
    graph.owners = parents.iter().cloned().collect();
    graph.paths = graph
        .owners
        .keys()
        .map(|p| (declaration(p), p.clone()))
        .collect();
    let mut builders = Routes::new();
    for (name, row) in tree["dialogs"].as_object().into_iter().flatten() {
        builders.insert(name.clone(), text(row)?);
    }
    let mut alternatives = children::Alternatives::new();
    for (name, row) in tree["split_children"].as_object().into_iter().flatten() {
        let trim = match row.as_array().map(Vec::len) {
            Some(3) => None,
            Some(5) => Some((text(&row[3])?, text(&row[4])?)),
            _ => continue,
        };
        alternatives.insert(
            name.clone(),
            Alternative {
                source: text(&row[0])?,
                start: index(&row[1])?,
                end: index(&row[2])?,
                trim,
            },
        );
    }
    graph.links = read(w, "linkedControls")?;
    let WritersPlan {
        mut kinds,
        starts,
        handoffs,
    } = writers(w, &graph, &builders, external, Some(&scripts))?;
    let indexed = scripts.workers.contains("void UMSW_Track(");
    let displaced = displace(ast, scripts, &graph, handoffs, &mut kinds)?;
    let mixed = partitions(w, &graph, &kinds)?;
    for (path, _) in &mixed {
        kinds.insert(path.clone(), cells::selector(path) + "(i0)");
    }
    let labels = retained_labels(w, &graph, &builders, external, input.triggers)?;
    for (path, _) in &labels {
        kinds.insert(path.clone(), "c_triggerControlTypeLabel".into());
    }
    // Split only after checking the actual publications of the replay body.
    let mut split = SplitPlan {
        owners: parents,
        kinds: kinds.clone(),
        builders,
        alternatives,
        starts,
        source: publications,
    };
    let changes = split.classify(|body| ast.projected_controls(body))?;
    let mut notes = changes.report;
    for name in changes.discard {
        graph.owners.remove(&name);
    }
    for name in changes.untyped {
        kinds.remove(&name);
    }
    notes.extend(
        labels
            .into_iter()
            .filter(|(p, _)| kinds.contains_key(p))
            .map(|(_, note)| note),
    );
    split.builders.extend(changes.trimmed);
    if !rows(w, "cursorCandidates")?.is_empty() && !split.builders.is_empty() {
        let mut cursor = Cursor::new(
            graph.owners.clone(),
            split.builders.keys().cloned().collect(),
        );
        for r in rows(w, "cursorCandidates")? {
            cursor.guess(index(&r[0])?, text(&r[1])?);
        }
        let mut spans = vec![];
        for r in rows(tree, "functions")? {
            if r[2] == "UMSL47_HideDialog" {
                spans.push((index(&r[0])?, index(&r[1])?));
            }
        }
        let retained = ums_galaxy::inventory::dialog_projection::retained(source, &spans);
        for r in rows(w, "windowEffects")? {
            cursor.window(
                text(&r[0])?,
                index(&r[1])?,
                serde_json::from_value(r[4].clone()).map_err(invalid)?,
                retained,
            );
        }
        let proposed = cursor
            .propose(evidence(tree, external)?, candidates.clone(), dims)
            .map_err(Failure::InvalidPlan)?;
        if !proposed.is_empty() {
            graph.paths = proposed
                .iter()
                .map(|(p, _)| (declaration(p), p.clone()))
                .collect();
            let saved = std::mem::replace(&mut graph.owners, proposed.iter().cloned().collect());
            let WritersPlan {
                kinds: proven,
                starts: origins,
                ..
            } = writers(w, &graph, &split.builders, external, None)?;
            graph.owners = saved;
            let (controls, records) = children::guarded(
                proposed,
                proven,
                &split.builders,
                &split.alternatives,
                &origins,
            );
            notes.extend(records);
            for (p, parent, kind) in controls {
                graph.owners.insert(p.clone(), parent);
                kinds.insert(p, kind);
            }
        }
    }
    branches(
        w,
        &mut graph,
        &candidates,
        &split.builders,
        external,
        &mut kinds,
        &mut notes,
    )?;
    let (modules, ranges) = cells::emit(mixed, &kinds.keys().cloned().collect());
    notes.extend(ranges);
    graph.paths = graph
        .owners
        .keys()
        .map(|path| (declaration(path), path.clone()))
        .collect();
    let meters = fixed(w, &graph)?;
    if !graph.links.is_empty() {
        let rules = Constraints {
            selected: input.selections.routes.clone(),
            builders: split.builders.keys().cloned().collect(),
            fixed: meters.clone(),
            anchors: locations(w, "relativeControls")?,
            named: locations(w, "namedAnchors")?.into_iter().collect(),
        };
        kinds = graph.resolve(&rules, kinds);
    }
    let windows = super::live_windows::compile(
        w,
        &graph,
        &kinds,
        &split.builders,
        &split.starts,
        &candidates,
        input,
        &mut notes,
    )?;
    let parents = std::collections::BTreeMap::from_iter(graph.owners);
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut links = vec![];
    let mut transfers = vec![];
    for (path, parent) in parents {
        let field = fields
            .iter()
            .find(|f| f.path == path)
            .ok_or_else(|| Failure::InvalidPlan(format!("No control field {path}")))?;
        let handoff = displaced.get(&path);
        if let Some(n) = handoff {
            notes.push(format!("Displaced48\tControl\t{path}\t{parent}\t{n}"));
        }
        let owner = Owner {
            parent: parent.clone(),
            kind: kinds.get(&path).cloned(),
            displaced: handoff.is_some(),
            ..Default::default()
        };
        let mut guards = vec![];
        for phase in [Phase::Save, Phase::Prepare] {
            let row = plan
                .row(&path, "Control", field.axes.clone(), phase)
                .map_err(Failure::InvalidPlan)?;
            guards.push(owner.guard(&row, ""));
        }
        let (refresh, prepare) = control_loops(&plan, field, &owner, indexed)?;
        transfers.push(json!([path, refresh, prepare]));
        links.push(json!([path, parent, guards, kinds.get(&path)]));
    }
    Ok(
        json!({"branchRuns":w["branchRuns"],"fixed":meters.into_values().collect::<Vec<_>>(),"links":links,"loops":transfers,"report":notes,"modules":modules,"windows":windows}),
    )
}

/// Keep the key and loop bounds attached to every phase, including capture.
/// A correct setter under another array index corrupts a different slot.
pub(super) fn transfer_loop(
    row: &ums_galaxy::transfer::Row,
    body: &str,
) -> Result<String, Failure> {
    let mut lines = row.begin();
    lines.extend(row.finish(body).map_err(Failure::InvalidPlan)?);
    Ok(lines.join("\n"))
}

// Both phases must walk exactly the same cells. Restore the raw handle
// before applying properties so a reused engine ID cannot receive them.
fn control_loops(
    plan: &Plan,
    field: &Field,
    owner: &Owner,
    indexed: bool,
) -> Result<(String, String), Failure> {
    use ums_galaxy::transfer::surface::{self, Control};
    let emit = |phase| {
        let row = plan
            .row(&field.path, "Control", field.axes.clone(), phase)
            .map_err(Failure::InvalidPlan)?;
        let body = if phase == Phase::Refresh {
            surface::refresh(&row, indexed)
        } else {
            owner.guard(&row, &Control::default().prepare(plan, &row).code)
        };
        transfer_loop(&row, &body)
    };
    Ok((emit(Phase::Refresh)?, emit(Phase::Prepare)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_and_recreation_use_the_same_nested_cells() {
        let field = Field {
            path: "menu[i0].button[i1]".into(),
            kind: "Control".into(),
            axes: vec![("i0".into(), "3".into()), ("i1".into(), "7".into())],
        };
        let owner = Owner {
            parent: "menu[i0].panel".into(),
            kind: Some("c_triggerControlTypeButton".into()),
            ..Default::default()
        };
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        for indexed in [true, false] {
            let (refresh, prepare) = control_loops(&plan, &field, &owner, indexed).unwrap();
            assert_eq!(refresh.contains("UMSW_Track"), indexed);
            let row = plan
                .row(&field.path, "Control", field.axes.clone(), Phase::Save)
                .unwrap();
            let capture = transfer_loop(&row, &owner.guard(&row, "")).unwrap();
            for body in [&refresh, &capture, &prepare] {
                assert!(body.contains(&row.key_line));
                assert!(body.contains("while (i0<3)"));
                assert!(body.contains("while (i1<7)"));
            }
            assert!(
                prepare.find("UMSF48_PrepareRaw").unwrap() < prepare.find("UMSX_Control").unwrap()
            );
        }
    }

    #[test]
    fn ambiguous_axis_does_not_turn_into_a_literal() {
        assert_eq!(selectors(&json!([true])), None);
        assert_eq!(
            selectors(&json!([0, "0"])),
            Some(vec![Selector::Axis(0), Selector::Literal("0".into())])
        );
        let widget = json!({"ownerGlobals":[["panel","int",[]],["c","int",[]]],"widgets":{"widgetOwners":[["panel","Dialog","#1"],["c","Control","panel"]]}});
        let links = evidence(&widget, &Names::new())
            .unwrap()
            .resolve(
                vec![
                    ("panel".into(), "panel".into(), "Dialog".into()),
                    ("c".into(), "c".into(), "Control".into()),
                ],
                Dimensions::new(),
            )
            .unwrap();
        assert_eq!(links, vec![("c".to_owned(), "panel".to_owned())]);
    }
}
