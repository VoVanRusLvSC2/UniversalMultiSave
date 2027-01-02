//! Complete window proofs after routing, when every child has one transfer
//! owner. Publish a history only if all getter sites in both scripts agree.
mod anchors;
mod factories;
use super::{strings, surface::Dialog, ui, Analysis, Module, Names, Output, Schedule, Setup};
use factories::{constructor, staged_window, tokens};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{
    inventory::domains::root,
    keys::binding_key,
    source::{mask, View},
    transfer::{
        art_order,
        builder_surfaces::{self, Candidate, Graph, Origin},
        dialogs, names, pair_history,
        pipeline::{Pipeline, Program},
        publications,
        registry::packed::parked,
        router::Route,
        selectors, Phase, Routes, Row,
    },
};
use ums_recovery::Scalar;

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

fn read<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid dialog proof: {e}"))
}

fn query<T: serde_core::de::DeserializeOwned>(
    ast: &mut Analysis<'_>,
    source: &str,
    method: &str,
    args: Value,
) -> Result<Vec<T>, String> {
    let source = if source.contains("/*") {
        mask(source, View::Recovery)
    } else {
        source.to_owned()
    };
    match ast
        .worker
        .analyze(
            ast.cache,
            ast.policy,
            method,
            &[Scalar::Text(source), Scalar::Text(args.to_string())],
        )
        .map_err(|e| format!("{e:?}"))?
    {
        Scalar::Null => Ok(Vec::new()),
        Scalar::Text(data) => serde_json::from_str(&data).map_err(|e| e.to_string()),
        _ => Err(format!("Invalid result from {method}")),
    }
}

fn candidates(recipes: &Value) -> Result<BTreeMap<String, Candidate>, String> {
    let mut result = BTreeMap::new();
    for key in ["conditional", "retained"] {
        for (path, row) in recipes[key]
            .as_object()
            .ok_or("Missing window candidates")?
        {
            let n = row.as_array().ok_or("Invalid window candidate")?.len();
            let origin = match (key, n) {
                ("conditional", 3 | 5) => Origin::Startup {
                    trigger: read(&row[1])?,
                    scroll: if n == 5 {
                        Some((read(&row[3])?, read(&row[4])?))
                    } else {
                        None
                    },
                },
                ("retained", 3 | 4) if n == 3 || row[3] == "presence" => Origin::Retained {
                    count: read(&row[1])?,
                    presence: n == 4,
                },
                _ => continue,
            };
            let candidate = Candidate {
                callback: read(&row[0])?,
                members: strings(&row[2])?,
                origin,
            };
            if result.insert(path.clone(), candidate).is_some() {
                return Err(format!("Conflicting dialog lifetimes for {path}"));
            }
        }
    }
    Ok(result)
}

#[derive(Default)]
pub(super) struct Dialogs {
    windows: BTreeMap<String, Dialog>,
    lists: Routes,
    modules: Vec<String>,
    notes: Vec<String>,
    checks: Vec<String>,
    // Each promotion consumes the original pending verdict exactly once.
    edits: Vec<(String, String)>,
    history_groups: art_order::Children,
    duplicate_sites: BTreeMap<String, (String, String)>,
    caption_resets: BTreeMap<String, builder_surfaces::records::captions::Retirement>,
    art_order: bool,
}

impl Dialogs {
    pub fn collect(
        m: &mut Module,
        ast: &mut Analysis<'_>,
        ui: &ui::Routes,
        schedule: &Schedule,
    ) -> Result<Self, String> {
        let mut out = Self::default();
        let data = &m.inventory.dialogs;
        let recipes = &data["recipes"];
        let mut evidence = strings(&data["report"])?;
        evidence.extend(strings(&m.triggers["report"])?);
        evidence.extend_from_slice(ui.builders.verdicts());
        // The split-owner pass keeps the original form order in the live
        // inventory. Its verdicts contain the per-control checks only.
        if let Some(live) = data["live"]["report"].as_array() {
            evidence.extend(
                live.iter()
                    .filter_map(Value::as_str)
                    .filter(|s| s.starts_with("StockForm49\t") || s.starts_with("SplitChild48\t"))
                    .map(str::to_owned),
            );
        }
        let mut graph = Graph {
            private: strings(&data["private"])?.into_iter().collect(),
            imports: m.linking.imports.clone(),
            triggers: read::<Vec<(String, String)>>(&m.triggers["fixed"])?
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let mut closed = selectors::windows::Inputs {
            pending: HashMap::new(),
            available: Names::new(),
            private: graph.private.clone(),
            children: Names::new(),
            includes: graph.imports.clone(),
            order: vec![],
            built: HashMap::new(),
            selectors: HashMap::new(),
        };
        let mut scalar = vec![];
        for f in &schedule.fields {
            if !f.axes.is_empty() || ui.registered.owns(&f.path) {
                continue;
            }
            let path = &f.path;
            if f.kind == "Dialog" {
                if ui.codec(m, path) == "builder" && ui.builders.kind(path) == Some("Dialog") {
                    graph.builders.insert(path.clone());
                    scalar.push(path.clone());
                } else if ui.codec(m, path) == "direct" && m.private_window(path) {
                    closed.available.insert(path.clone());
                    closed.pending.insert(path.clone(), evidence.len());
                    evidence.push(format!("Partial\tDialog\t{path}\tPrivate constructor"));
                }
            } else if f.kind == "Control"
                && ui.builders.direct(path)
                && ui.codec(m, path) == "direct"
            {
                closed.order.push(path.clone());
                closed.children.insert(path.clone());
                if let Some((kind, owner, mode)) = m.linking.widgets[path].built.as_ref() {
                    if mode == "Child" && m.linking.widgets[path].parent.as_ref() == Some(owner) {
                        graph.children.insert(path.clone(), owner.clone());
                        if kind == "c_triggerControlTypeEditBox" {
                            graph.direct_edits.insert(path.clone());
                        }
                        if let Some(list) = builder_surfaces::records::lists::StaticList::from_rows(
                            &evidence, path, kind,
                        ) {
                            graph.direct_lists.insert(path.clone(), list);
                        }
                        if m.linking.widgets[path].position.is_some() {
                            graph.positioned.insert(path.clone());
                        }
                        if kind == "c_triggerControlTypeImage"
                            && m.linking.widgets[path]
                                .position
                                .as_ref()
                                .and_then(|pos| pos.sample.as_deref())
                                == Some("32768")
                        {
                            graph.active_images.insert(path.clone());
                        }
                        closed
                            .built
                            .insert(path.clone(), (kind.clone(), owner.clone(), mode.clone()));
                    }
                }
            }
        }
        if graph.builders.is_empty() && closed.available.is_empty() {
            return Ok(out);
        }
        for (path, recipe) in recipes["children"]
            .as_object()
            .ok_or("Missing dialog children")?
        {
            graph.controls.insert(path.clone(), read(&recipe[0])?);
        }
        let mut supported_controls = HashSet::new();
        let mut classified = HashSet::new();
        let mut stock_forms = HashSet::new();
        for line in &evidence {
            let mut columns = line.split('\t');
            match (columns.next(), columns.next(), columns.next()) {
                (Some(status @ ("Supported" | "Partial")), Some(kind), Some(path)) => {
                    classified.insert(path);
                    if status == "Supported" && kind == "Control" {
                        supported_controls.insert(path);
                    }
                }
                (Some("StockForm49"), Some("Dialog"), Some(path)) => {
                    stock_forms.insert(path);
                }
                _ => {}
            }
        }
        // Projected buttons with local offsets are replayed by the containing
        // builder. They have a Raw48 record instead of an independent recipe.
        for f in &schedule.fields {
            let path = &f.path;
            if f.kind != "Control" || !f.axes.is_empty() || ui.codec(m, path) != "builder" {
                continue;
            }
            let Some((parent, kind)) = ui.builders.projected_member(path) else {
                continue;
            };
            if !parent.contains('.')
                || !graph.builders.contains(parent)
                || graph.controls.contains_key(path)
                || graph.children.contains_key(path)
                || !art_order::HISTORY_KINDS.contains(&kind)
                || !supported_controls.contains(path.as_str())
            {
                continue;
            }
            graph.children.insert(path.clone(), parent.into());
            graph.controls.insert(path.clone(), parent.into());
            graph.projected_kinds.insert(path.clone(), kind.into());
        }
        for (i, line) in evidence.iter().enumerate() {
            let fields = line.split('\t').collect::<Vec<_>>();
            match fields.as_slice() {
                ["Partial", "Dialog", name, _] if graph.builders.contains(*name) => {
                    if graph.pending.insert(name.to_string(), i).is_some() {
                        return Err(format!("Ambiguous window candidate {name}"));
                    }
                }
                ["ScrollFrame50", child, owner, handler, local, _]
                    if m.linking.widgets.get(*child).is_some_and(|c| c.scroll) =>
                {
                    graph
                        .scroll_locals
                        .insert(child.to_string(), local.to_string());
                    graph
                        .scroll
                        .insert(child.to_string(), (owner.to_string(), handler.to_string()));
                }
                _ => {}
            }
        }
        out.private(&closed, recipes, &evidence, m)?;
        let mut sites = candidates(recipes)?;
        let mut staged = BTreeMap::new();
        let mut indexed = BTreeMap::new();
        let mut forms = BTreeMap::new();
        let parents: HashSet<_> = graph.children.values().cloned().collect();
        if graph
            .pending
            .keys()
            .any(|p| p.contains('.') || parents.contains(p))
            || !stock_forms.is_empty()
        {
            let script = format!("{}\n{}", m.output.code, m.output.runtime.frames.script);
            if let Ok(index) = builder_surfaces::records::Index::parse(&script) {
                let mut counts = HashMap::new();
                for owner in graph.controls.values() {
                    *counts.entry(owner.as_str()).or_insert(0usize) += 1;
                }
                for child in &closed.children {
                    let Some(parent) = graph.controls.get(child) else {
                        continue;
                    };
                    let c = &m.linking.widgets[child];
                    if !parent.contains('.')
                        || !graph.pending.contains_key(parent)
                        || sites.contains_key(parent)
                        || graph.children.contains_key(child)
                        || c.parent.as_ref() != Some(parent)
                        || c.built.is_some()
                        || c.inherited
                        || c.stage.is_some()
                        || c.position.is_none()
                        || c.worker.is_some()
                        || c.external
                        || c.panel.is_some()
                        || c.frames.is_some()
                        || counts.get(parent.as_str()) != Some(&1)
                        || classified.contains(child.as_str())
                    {
                        continue;
                    }
                    if let Some(reset) = index.retiring_caption(parent, child, &graph) {
                        graph.retiring_captions.insert(parent.clone(), reset);
                        graph.children.insert(child.clone(), parent.clone());
                    }
                }
                // The record and scalar paths share the same ownership,
                // constructor comparison and duplicate publication proof.
                for path in graph.pending.keys() {
                    let record = path.contains('.');
                    if !record && stock_forms.contains(path.as_str()) {
                        if let Some(plan) = constructor(data, path)
                            .ok()
                            .and_then(|body| index.stock_form(path, &body, &evidence, &graph))
                        {
                            forms.insert(path.clone(), plan);
                        }
                        continue;
                    }
                    if sites.contains_key(path) || (!record && !parents.contains(path)) {
                        continue;
                    }
                    let Some(recipe) = recipes["dialogs"][path].as_str() else {
                        continue;
                    };
                    if record {
                        if let Some((mut plan, literal)) = constructor(data, path)
                            .ok()
                            .filter(|body| body.contains(&"for") || body.contains(&"["))
                            .and_then(|body| {
                                index
                                    .indexed(path, &body, &graph)
                                    .map(|plan| (plan, !body.contains(&"for")))
                            })
                        {
                            if literal {
                                for f in &schedule.fields {
                                    if f.kind != "Control" || !plan.1.fields.contains_key(&f.path) {
                                        continue;
                                    }
                                    if let [(axis, size)] = f.axes.as_slice() {
                                        if axis == "i0" {
                                            let _ = plan.1.literal_extent(
                                                &f.path,
                                                size.parse().unwrap_or_default(),
                                            );
                                        }
                                    }
                                }
                            }
                            indexed.insert(path.clone(), plan);
                            continue;
                        }
                    }
                    if let Some((site, other)) = index.family_candidate(path, recipe, &graph) {
                        if let Some(name) = other {
                            out.duplicate_sites.insert(path.clone(), name);
                        }
                        sites.insert(path.clone(), site);
                    } else if record {
                        if let Some(stage) = staged_window(data, &index, path, &graph, &evidence) {
                            staged.insert(path.clone(), stage);
                        }
                    }
                }
            }
        }
        // A constructor rewrite can remove a suffix owned by another route.
        // Match the exact order still present in the guarded, linked helper.
        sites.retain(|path, candidate| {
            graph.builders.contains(path)
                && constructor(data, path).is_ok_and(|words| {
                    builder_surfaces::published_members(&words).as_ref() == Some(&candidate.members)
                })
        });
        let mut result = builder_surfaces::Output::default();
        let requested: Vec<_> = scalar
            .iter()
            .filter(|p| sites.contains_key(*p))
            .cloned()
            .collect();
        graph.bind(&requested, false, &mut result);
        graph.certify(&sites, &evidence, &mut result);
        let mut recurring = BTreeMap::new();
        for path in &result.families {
            let claim = &sites[path];
            if matches!(claim.origin, Origin::Retained { .. }) {
                if let Some(reset) = graph.retiring_captions.get(path) {
                    closed.built.insert(
                        reset.child.clone(),
                        (
                            "c_triggerControlTypeLabel".into(),
                            path.clone(),
                            "Child".into(),
                        ),
                    );
                    out.caption_resets.insert(path.clone(), reset.clone());
                }
                let roster = claim
                    .members
                    .iter()
                    .map(|name| {
                        let kind = graph
                            .projected_kinds
                            .get(name)
                            .or_else(|| closed.built.get(name).map(|item| &item.0))?;
                        (art_order::HISTORY_KINDS.contains(&kind.as_str())
                            || graph.direct_lists.contains_key(name)
                            || graph.direct_edits.contains(name))
                        .then(|| (name.clone(), kind.clone(), binding_key(name, "Control")))
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(roster) = roster {
                    recurring.insert(path.clone(), roster);
                }
            }
            out.windows.insert(
                path.clone(),
                Dialog {
                    builder: true,
                    builder_surface: true,
                    private: true,
                    conditional: claim.members.clone(),
                    ..Default::default()
                },
            );
        }
        for (path, (worker, roster)) in indexed {
            if !roster.fields.iter().all(|(field, n)| {
                schedule.fields.iter().any(|f| {
                    f.kind == "Control"
                        && f.path == *field
                        && match f.axes.as_slice() {
                            [] => !field.contains('[') && *n == 1,
                            [(axis, size)] => {
                                axis == "i0" && field.ends_with("[i0]") && size == &n.to_string()
                            }
                            [(a, h), (b, w)] => {
                                a == "i0"
                                    && b == "i1"
                                    && roster.shape(field).is_some_and(|(rows, cols)| {
                                        *h == rows.to_string() && *w == cols.to_string()
                                    })
                            }
                            _ => false,
                        }
                })
            }) || graph
                .attach_indexed(&path, &worker, &roster, &evidence, &mut result)
                .is_none()
            {
                continue;
            }
            out.windows.insert(
                path.clone(),
                Dialog {
                    builder: true,
                    builder_surface: true,
                    private: true,
                    conditional: roster.names(),
                    ..Default::default()
                },
            );
            recurring.insert(path, roster.cells);
        }
        for (path, (worker, form)) in forms {
            if graph
                .attach_form(&path, &worker, &form, &mut result)
                .is_some()
            {
                out.windows.insert(
                    path.clone(),
                    Dialog {
                        builder: true,
                        builder_surface: true,
                        private: true,
                        conditional: form.names(),
                        ..Default::default()
                    },
                );
                recurring.insert(path, form.cells);
            }
        }
        for (index, note) in result.edits.drain(..) {
            out.edits.push((evidence[index].clone(), note));
        }
        for (path, stage) in staged {
            let slot = graph.pending[&path];
            if !out.retire(
                &mut graph,
                &mut result,
                &path,
                vec![stage.first.clone(), stage.late.clone()],
            ) {
                continue;
            }
            out.modules
                .push(builder_surfaces::records::stages::runtime());
            out.notes.push(stage.note(&path));
            out.edits.push((evidence[slot].clone(),format!("Supported\tDialog\t{path}\tStaged startup window. Wait frames, image ownership, retirement and visibility checked.")));
            out.windows
                .get_mut(&path)
                .ok_or("Missing staged window")?
                .staged = Some(stage);
        }
        out.parked(m, ast, &mut graph, &evidence, &mut result)?;
        out.journals(m, ast, ui, &mut graph, &evidence, &mut result)?;
        // Attached captions depend on the owner's live/hidden state even
        // when we cannot prove retirement of every child. Limit this
        // fallback to actual caption owners so startup and ordered artwork
        // proofs still get first choice of their own constructors.
        let shared = strings(&data["shared"])?;
        let owners: Names = shared
            .iter()
            .chain(&evidence)
            .filter_map(|line| {
                let rest = line.strip_prefix("ActiveCaption50\tControl\t")?;
                Some(rest.split('\t').nth(1)?.to_owned())
            })
            .collect();
        scalar.retain(|p| {
            owners.contains(p) && !out.windows.contains_key(p) && !graph.private.contains(p)
        });
        graph.bind(&scalar, false, &mut result);
        for path in result.surfaces {
            out.windows.entry(path).or_insert_with(|| Dialog {
                builder: true,
                builder_surface: true,
                ..Default::default()
            });
        }
        out.modules.extend(result.code);
        out.notes.extend(result.notes);
        out.checks.extend(result.checks);
        let artwork = recipes["art_windows"]
            .as_object()
            .ok_or("Missing artwork windows")?;
        let mut art: Vec<_> = artwork.keys().filter(|p| {
            let proof = format!("DialogLifetime\tDialog\t{p}\tPrivate constructor, 0 children, explicit absence");
            closed.available.contains(*p) && evidence.contains(&proof)
        }).cloned().collect();
        let anchors = anchors::candidates(m, ast, &graph, &out)?;
        let pair_extent = ui.pairs.members.values().map(|(_, n)| *n).sum::<usize>();
        if art.len() == artwork.len() {
            if pair_extent + art.len() + recurring.len() + anchors.len() <= 64 {
                art.extend(anchors.keys().cloned());
            }
            if (!art.is_empty() || !recurring.is_empty())
                && (!ui.pairs.history || pair_extent + art.len() + recurring.len() <= 64)
            {
                out.history(m, ast, art, recurring, &evidence, ui.pairs.history)?;
                out.attach(anchors, &graph, &evidence)?;
            }
        }
        Ok(out)
    }

    fn private(
        &mut self,
        closed: &selectors::windows::Inputs,
        recipes: &Value,
        evidence: &[String],
        m: &Module,
    ) -> Result<(), String> {
        let mut ordered = vec![];
        for (parent, row) in recipes["closed_windows"]
            .as_object()
            .ok_or("Missing closed windows")?
        {
            if !closed.available.contains(parent) {
                continue;
            }
            let members = strings(row)?;
            if members.is_empty() || recipes["private"][parent] != *row {
                continue;
            }
            if let [child] = members.as_slice() {
                let lifetime = format!("DialogLifetime\tDialog\t{parent}\tPrivate constructor, 1 children, explicit absence");
                if closed.children.contains(child)
                    && m.linking.widgets[child].inherited
                    && closed
                        .built
                        .get(child)
                        .is_some_and(|(_, p, mode)| p == parent && mode == "Child")
                    && evidence
                        .contains(&format!("StagedInheritance49\tControl\t{child}\t{parent}"))
                    && evidence.contains(&lifetime)
                {
                    self.notes.push(format!("Supported\tDialog\t{parent}\tPrivate window with staged child. Lifetime, visibility and flags checked."));
                    self.notes
                        .push(format!("PrivateWindow49\tDialog\t{parent}\t{child}"));
                    self.windows.insert(parent.clone(), private_window(members));
                    continue;
                }
            }
            ordered.push((parent.clone(), members));
        }
        let (edits, notes, lines, owners) = closed.bind(evidence, vec![], ordered);
        self.notes.extend(edits.into_iter().map(|(_, s)| s));
        self.notes.extend(notes);
        self.modules.extend(lines);
        for (parent, members) in owners {
            self.windows.insert(parent, private_window(members));
        }
        if !self.windows.is_empty() {
            self.modules.extend([
                template!("WindowGraph49").into(),
                template!("PrivateWindow49").into(),
            ]);
        }
        Ok(())
    }

    // A parked allocation has not yet published its handle. Require the exact
    // pending instruction in the generated worker, as well as the authored site.
    fn parked(
        &mut self,
        m: &Module,
        ast: &mut Analysis<'_>,
        graph: &mut Graph,
        evidence: &[String],
        result: &mut builder_surfaces::Output,
    ) -> Result<(), String> {
        let workers = &m.output.runtime.frames.script;
        if !workers.contains("uwHandoffNew")
            || [
                "DialogCreate",
                "DialogSetVisible",
                "Wait",
                "c_invalidDialogId",
            ]
            .iter()
            .any(|k| graph.imports.contains(*k))
        {
            return Ok(());
        }
        let mut names = graph
            .builders
            .iter()
            .filter(|p| {
                !p.contains('.') && !graph.private.contains(*p) && workers.contains(p.as_str())
            })
            .cloned()
            .collect::<Vec<_>>();
        if names.is_empty() {
            return Ok(());
        }
        names.sort();
        let proofs: Vec<(String, String, usize, String)> = query(
            ast,
            &m.linking.marker_origin,
            "umsParkedWindows",
            serde_json::json!(names),
        )?;
        let mut questions = vec![];
        let mut selected = vec![];
        for (path, callback, step, ctor) in proofs {
            let Some(&slot) = graph.pending.get(&path) else {
                continue;
            };
            let Some(body) = m.inventory.dialogs["recipes"]["dialogs"][&path].as_str() else {
                continue;
            };
            if !names.contains(&path)
                || graph.imports.contains(&callback)
                || tokens(body)?.join("") != format!("{ctor};{path}=DialogLastCreated();")
            {
                continue;
            }
            let owners = graph
                .triggers
                .iter()
                .filter(|(_, name)| **name == callback)
                .map(|(key, _)| key)
                .collect::<Vec<_>>();
            let [trigger] = owners.as_slice() else {
                continue;
            };
            if graph.imports.contains(*trigger) || !startup(evidence, trigger, &callback) {
                continue;
            }
            questions.push((
                trigger.to_string(),
                step.to_string(),
                path.clone(),
                ctor.clone(),
            ));
            selected.push((slot, path, callback, trigger.to_string(), step, ctor));
        }
        if questions.is_empty() {
            return Ok(());
        }
        let owners = parked::workers(workers, questions)?;
        for ((slot, path, callback, trigger, step, ctor), owner) in selected.into_iter().zip(owners)
        {
            let Some(owner) = owner else { continue };
            if !self.retire(graph, result, &path, vec![]) {
                continue;
            }
            let key = binding_key(&path, "Dialog");
            self.modules.push(template!("ParkedLife50").into());
            self.checks.push(format!(
                r#"    if (!UMSF50_ParkedLife("{key}")) {{ return false; }}"#
            ));
            self.notes.push(format!(
                "ParkedWindow50\tDialog\t{path}\t{trigger}\t{callback}\t{owner}\t{step}\t{ctor}"
            ));
            self.edits.push((
                evidence[slot].clone(),
                format!("Supported\tDialog\t{path}\tParked startup window. Pending constructor, private retirement and visibility checked."),
            ));
            self.windows
                .get_mut(&path)
                .ok_or("Missing parked window")?
                .parked = true;
        }
        Ok(())
    }

    fn retire(
        &mut self,
        graph: &mut Graph,
        result: &mut builder_surfaces::Output,
        path: &str,
        children: Vec<String>,
    ) -> bool {
        if graph.private.contains(path) || !graph.pending.contains_key(path) {
            return false;
        }
        let members = children.iter().cloned().collect();
        let retirement = dialogs::retirement(
            vec![(path.into(), children)],
            &members,
            &graph.imports,
            &Routes::new(),
            false,
        );
        if !retirement.owners.contains(path) {
            return false;
        }
        graph.bind(&[path.into()], false, result);
        if !graph.surfaces.contains(path) {
            return false;
        }
        graph.private.insert(path.into());
        self.modules.extend(retirement.code);
        self.notes.extend(retirement.notes);
        self.windows.insert(
            path.into(),
            Dialog {
                builder: true,
                builder_surface: true,
                private: true,
                ..Default::default()
            },
        );
        true
    }

    // Only the non-yielding builder can recreate both a list and its panel.
    // The projected control retains its ordinary live-owner check.
    fn journals(
        &mut self,
        m: &Module,
        ast: &mut Analysis<'_>,
        ui: &ui::Routes,
        graph: &mut Graph,
        evidence: &[String],
        result: &mut builder_surfaces::Output,
    ) -> Result<(), String> {
        let d = &m.inventory.dialogs;
        let inputs = &d["recipes"]["inputs"];
        if inputs.as_object().is_none_or(|o| o.is_empty()) {
            return Ok(());
        }
        let mut plans = vec![];
        for link in d["live"]["links"]
            .as_array()
            .ok_or("Missing projected controls")?
        {
            let child = link[0].as_str().ok_or("Invalid list child")?;
            let parent = link[1].as_str().ok_or("Invalid list parent")?;
            let Some(helper) = inputs[parent][0].as_str() else {
                continue;
            };
            if !link[3].is_null()
                || child.contains('[')
                || ui.codec(m, child) != "projected"
                || !graph.builders.contains(parent)
                || graph.private.contains(parent)
                || [helper, root(parent), root(child)]
                    .iter()
                    .any(|k| graph.imports.contains(*k))
            {
                continue;
            }
            plans.push([parent.to_owned(), child.to_owned(), helper.to_owned()]);
        }
        if plans.is_empty() {
            return Ok(());
        }
        type Journal = (String, String, String, String, String, Vec<String>);
        let rows: Vec<Journal> = query(
            ast,
            &m.linking.marker_origin,
            "umsJournalLists",
            serde_json::json!(plans),
        )?;
        for (parent, child, helper, callback, kind, writers) in rows {
            if !plans.contains(&[parent.clone(), child.clone(), helper.clone()])
                || !graph
                    .triggers
                    .iter()
                    .any(|(t, c)| c == &callback && startup(evidence, t, c))
                || !matches!(
                    kind.as_str(),
                    "c_triggerControlTypeListBox" | "c_triggerControlTypePulldown"
                )
                || graph.imports.contains(&kind)
                || writers.iter().any(|w| graph.imports.contains(w))
            {
                continue;
            }
            let values: Vec<(String, String)> = read(&inputs[&parent][1])?;
            let args = values
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>();
            let prefix = args
                .iter()
                .map(|arg| format!("int {arg};"))
                .collect::<String>()
                + "if(DialogCreate(";
            let body = constructor(d, &parent)?;
            let created = [
                format!("DialogControlCreate({parent},{kind})"),
                format!("{child}=DialogControlLastCreated();"),
            ];
            if values.is_empty()
                || !created.iter().all(|pattern| {
                    tokens(pattern).is_ok_and(|words| {
                        body.windows(words.len()).filter(|w| *w == words).count() == 1
                    })
                })
                || !body.starts_with(&tokens(&prefix)?)
                || !self.retire(graph, result, &parent, vec![child.clone()])
            {
                continue;
            }
            self.modules.extend(
                [
                    template!("ForgetControl"),
                    template!("StockPosition"),
                    template!("GraphControl49"),
                    template!("RegisteredList50"),
                    template!("JournalList50"),
                ]
                .map(String::from),
            );
            let (owner, key) = (
                binding_key(&parent, "Dialog"),
                binding_key(&child, "Control"),
            );
            let call = format!(r#"UMSF50_JournalList("{owner}","{key}",{parent},{child},{kind},"#);
            self.lists.insert(child.clone(), call);
            self.notes.push(format!(
                "WindowInputs50\tDialog\t{parent}\t{helper}\t{}",
                args.join(",")
            ));
            self.notes.push(format!(
                "JournalList50\t{parent}\t{child}\t{helper}\t{callback}\t{kind}\t{}",
                writers.join(",")
            ));
            self.edits.push((
                evidence[graph.pending[&parent]].clone(),
                format!("Supported\tDialog\t{parent}\tJournal window. Atomic child, lifetime and visibility checked."),
            ));
            self.edits.push((
                format!("Partial\tControl\t{child}\tCheck parent {parent} on surviving handles. No independent control constructor proven."),
                format!("Supported\tControl\t{child}\tJournal list. Per-seat rows, selection, layout and ownership checked."),
            ));
        }
        Ok(())
    }

    pub fn child(&self, row: &Row, mut output: Output) -> Result<Output, String> {
        if let Some(head) = self.lists.get(&row.path) {
            if row.kind != "Control" || !row.axes.is_empty() {
                return Err(format!("Invalid journal control {}", row.path));
            }
            if row.phase == Phase::Save {
                output
                    .code
                    .insert_str(0, &format!("if (!{head}0)) {{ return; }} "));
                output
                    .checks
                    .push(format!("    if (!{head}1)) {{ return false; }}"));
                output
                    .readback
                    .push(format!("    if (!{head}2)) {{ return false; }}"));
            }
        }
        Ok(output)
    }

    fn history(
        &mut self,
        m: &mut Module,
        ast: &mut Analysis<'_>,
        art: Vec<String>,
        groups: art_order::Children,
        evidence: &[String],
        pairs: bool,
    ) -> Result<(), String> {
        let family = !groups.is_empty() || pairs;
        let paths = groups.keys().chain(&art).cloned().collect::<Vec<_>>();
        let workers = &m.output.runtime.frames.script;
        let source = format!("{}\n{workers}", m.output.code);
        if source.contains("UMSF49_ArtHandoff") || source.contains("UMSF50_Publish") != pairs {
            return Ok(());
        }
        // Prior worker and UI transformations may have moved every offset.
        // Query precisely the script pair that render() will receive.
        let tree = ast
            .project_tree(&source)
            .map_err(|e| format!("Dialog publication tree: {e:?}"))?;
        let duplicates = self.duplicate_sites.keys().cloned().collect();
        let Some(mut edits) = publication_edits(&tree, &paths, family, &duplicates)? else {
            // New scalar candidates must never displace a verified artwork plan.
            if !groups.is_empty() && !art.is_empty() && !pairs {
                return self.history(m, ast, art, Default::default(), evidence, false);
            }
            return Ok(());
        };
        let members = paths
            .iter()
            .map(|p| (p.clone(), binding_key(p, "Dialog"), None))
            .collect::<Vec<_>>();
        let mut digests = HashMap::new();
        for path in &paths {
            let body = constructor(&m.inventory.dialogs, path)?;
            if groups.contains_key(path) {
                if let Some((prefix, arg)) = art_order::early_owner(&body, path) {
                    if publications::early_handoff(&source, &mut edits, path, &prefix, arg)
                        .is_none()
                    {
                        return Ok(());
                    }
                }
            }
            digests.insert(path.clone(), art_order::fingerprint(&body));
        }
        let decl = publications::Declarations {
            family: family && !pairs,
            art: !family,
            ..Default::default()
        };
        let updated = publications::render_with_resets(
            &m.output.code,
            workers,
            edits,
            &decl,
            self.caption_resets
                .iter()
                .filter(|(p, _)| groups.contains_key(*p))
                .filter_map(|(_, r)| {
                    Some((
                        r.clear_at()?,
                        format!("{}=c_invalidDialogControlId; ", r.child),
                    ))
                })
                .collect(),
        )?;
        self.modules.extend([
            template!("WindowGraph49").into(),
            template!("FixedWindow49").into(),
        ]);
        if family {
            self.history_groups = groups;
            for (path, controls) in &self.history_groups {
                if let Some(reset) = self.caption_resets.get(path) {
                    let child = &reset.child;
                    let c = m
                        .linking
                        .widgets
                        .get_mut(child)
                        .ok_or("Missing caption control")?;
                    c.built = Some((
                        "c_triggerControlTypeLabel".into(),
                        path.clone(),
                        "Child".into(),
                    ));
                    c.inherited = true;
                    self.modules.push(template!("StagedInheritance49").into());
                    self.modules.push(template!("GraphControl49").into());
                    let (tag, visibility, detail) = if reset.clear_at().is_some() {
                        (
                            "RetiredCaption86",
                            "DialogControlSetVisible,",
                            "Retired with the window.",
                        )
                    } else {
                        (
                            "ClockCaption87",
                            "",
                            "Formatted caption restored from the seat journal.",
                        )
                    };
                    self.notes.push(format!("BuilderControl49\tControl\t{child}\t{path}\tc_triggerControlTypeLabel\tChild\t{visibility}libNtve_gf_SetDialogItemColor,libNtve_gf_SetDialogItemStyle,libNtve_gf_SetDialogItemText"));
                    self.notes
                        .push(format!("{tag}\tControl\t{child}\t{path}\t{}", reset.worker));
                    self.notes.push(format!("Supported\tControl\t{child}\tBuilder stock control. {detail} Inherited color, style and live parent checked. Localized text by presence."));
                }
                if let Some((name, digest)) = self.duplicate_sites.get(path) {
                    self.notes.push(format!(
                        "RepeatedFactory61\tDialog\t{path}\t{name}\t{digest}"
                    ));
                }
                let key = format!("Partial\tDialog\t{path}\tRetained dialog.");
                let update = self
                    .edits
                    .iter_mut()
                    .find(|(_, v)| v.starts_with(&key))
                    .ok_or_else(|| format!("Missing retained window {path}"))?;
                update.1 = format!("Supported\tDialog\t{path}\tRetained family history. Explicit absence, ordered generations, child identity, layout and mapped seat properties checked. Localized text by presence.");
                let names = controls
                    .iter()
                    .map(|(name, _, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(",");
                self.notes.push(format!(
                    "FamilyHistory50\tDialog\t{path}\t{names}\t{}",
                    digests[path]
                ));
                for (child, kind, _) in controls {
                    if kind == "c_triggerControlTypeProgressBar" {
                        let prior = format!("Partial\tControl\t{child}\tMeter properties checked. Generation history pending.");
                        if evidence.contains(&prior)
                            && evidence
                                .contains(&format!("RefreshMeter50\tControl\t{child}\t{path}"))
                        {
                            self.edits.push((
                                prior,
                                format!("Supported\tControl\t{child}\tRetained progress range. Generation, mapped range, value, tint and tooltip presence checked."),
                            ));
                        }
                    }
                }
            }
        }
        if !art.is_empty() {
            self.art_order = !family && art.len() > 1;
            self.modules.push(template!("PrivateWindow49").into());
            if !family {
                self.modules.push(art_order::history(art.len(), false));
            }
            for (i, path) in art.iter().enumerate() {
                let mut window = private_window(vec![]);
                if family {
                    self.history_groups.insert(path.clone(), vec![]);
                    self.notes.push(format!("ArtFamily50\tDialog\t{path}"));
                } else {
                    window.art = true;
                    window.first_art = self.art_order && i == 0;
                    self.modules.push(
                        template!("ArtPrepare49")
                            .replace("@key", &binding_key(path, "Dialog"))
                            .replace("@owner", path),
                    );
                    self.notes.push(format!("ArtHistory49\tDialog\t{path}"));
                }
                self.windows.insert(path.clone(), window);
                self.notes
                    .push(format!("ArtWindow49\tDialog\t{path}\t{}", digests[path]));
            }
            if self.art_order {
                self.modules.push(art_order::order(&members, false));
                self.checks
                    .push("    if (!UMSF49_ArtOrder(1)) { return false; }".into());
            }
            let pending = art
                .iter()
                .enumerate()
                .map(|(i, p)| (p.clone(), i))
                .collect();
            self.notes.extend(
                art_order::certify(pending, art.into_iter().collect())
                    .into_iter()
                    .map(|(_, r)| r),
            );
        }
        (m.output.code, m.output.runtime.frames.script) = updated;
        Ok(())
    }

    pub fn configure(&self, router: &mut super::Router) {
        router.widgets.dialogs.extend(self.windows.keys().cloned());
    }

    /// Check the final routed bodies, including renamed compiler locals.
    /// A declaration or source witness cannot substitute for a skipped phase.
    pub fn verify(&self, pipeline: &Pipeline<'_>, body: &Program) -> Result<(), String> {
        for (path, window) in &self.windows {
            for phase in [Phase::Save, Phase::Prepare, Phase::Restore] {
                let row = pipeline.plan.row(path, "Dialog", vec![], phase)?;
                let transfer = window.emit(pipeline.plan, &row)?;
                let (route, _) = pipeline.router.route(pipeline.plan, &row)?;
                if !matches!(route, Route::Prepare | Route::Window)
                    || !body.confirms(pipeline, &row, &transfer)?
                {
                    return Err(format!("Missing {phase:?} dialog transfer for {path}"));
                }
            }
        }
        for (path, head) in &self.lists {
            let call = names::rename(
                &format!("if (!{head}0)) {{ return; }}"),
                &pipeline.closing.labels,
            )?;
            if body.lines.iter().filter(|s| s.contains(&call)).count() != 1
                || !body
                    .checks
                    .contains(&format!("    if (!{head}1)) {{ return false; }}"))
                || !body
                    .readback
                    .contains(&format!("    if (!{head}2)) {{ return false; }}"))
            {
                return Err(format!("Incomplete list transfer for {path}"));
            }
        }
        Ok(())
    }

    pub fn get(&self, path: &str) -> Option<&Dialog> {
        self.windows.get(path)
    }
    pub(super) fn available_builder(&self, path: &str) -> bool {
        matches!(self.codec(path), None | Some("builder-surface50"))
            && !self
                .edits
                .iter()
                .any(|(old, _)| old.starts_with(&format!("Partial\tDialog\t{path}\t")))
    }
    pub fn codec(&self, path: &str) -> Option<&'static str> {
        if self.lists.contains_key(path) {
            return Some("list-journal50");
        }
        let w = self.windows.get(path)?;
        Some(if self.history_groups.contains_key(path) {
            "family-history50"
        } else if w.art {
            "art-history49"
        } else if w.staged.is_some() {
            "staged-window53"
        } else if w.parked {
            "parked50"
        } else if !w.conditional.is_empty() {
            "conditional50"
        } else if w.private_children.is_some() {
            "private49"
        } else if w.private {
            "journal-window50"
        } else {
            "builder-surface50"
        })
    }
    pub fn install(
        &self,
        setup: &mut Setup,
        pairs: &pair_history::Plans,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        let joint = setup.family_history || !self.history_groups.is_empty();
        if (self.art_order && setup.art_order) || (joint && (self.art_order || setup.art_order)) {
            return Err("Conflicting window history owners".into());
        }
        let mut edits = BTreeMap::new();
        for (old, new) in &self.edits {
            let mut ids = report
                .iter()
                .enumerate()
                .filter(|(_, r)| *r == old)
                .map(|(i, _)| i);
            let i = ids
                .next()
                .ok_or_else(|| format!("Missing pending UI verdict {old}"))?;
            if ids.next().is_some() || edits.insert(i, new).is_some() {
                return Err(format!("Ambiguous UI verdict {old}"));
            }
        }
        for (i, line) in edits {
            report[i] = line.clone();
        }
        for module in &self.modules {
            if !lines.iter().any(|line| line.trim() == module.trim()) {
                lines.push(module.clone());
            }
        }
        if joint {
            let plans = if setup.family_history {
                pairs.clone()
            } else {
                Default::default()
            };
            lines.extend(pair_history::render_with(
                plans,
                self.history_groups.clone(),
            )?);
            checks.push("    if (!UMSF50_FamilyHistory(1)) { return false; }".into());
            setup.family_history = true;
        }
        setup.art_order |= self.art_order;
        checks.extend_from_slice(&self.checks);
        report.extend_from_slice(&self.notes);
        Ok(())
    }
}

fn startup(report: &[String], trigger: &str, callback: &str) -> bool {
    let key = format!(
        "Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit."
    );
    report.iter().filter(|r| r.starts_with(&key)).count() == 1
}

fn private_window(children: Vec<String>) -> Dialog {
    Dialog {
        builder: true,
        private: true,
        private_children: Some(children),
        ..Default::default()
    }
}

fn publication_edits(
    tree: &Value,
    paths: &[String],
    family: bool,
    duplicates: &Names,
) -> Result<Option<publications::Edits>, String> {
    if tree["errors"].as_array().is_none_or(|v| !v.is_empty()) || paths.is_empty() {
        return Ok(None);
    }
    let mut sites = publications::Sites::default();
    let mut second = publications::Sites::default();
    for row in tree["calls"]
        .as_array()
        .ok_or("Missing publication calls")?
    {
        if row[3] == "DialogLastCreated" && row[4] == 0 {
            sites.call(read(&row[0])?, read(&row[1])?, false);
            if !duplicates.is_empty() {
                second.call(read(&row[0])?, read(&row[1])?, false);
            }
        }
    }
    let mut seen = Names::new();
    for row in tree["widgets"]["dialogPublications"]
        .as_array()
        .ok_or("Missing dialog publication sites")?
    {
        let name: String = read(&row[0])?;
        if family && duplicates.contains(&name) && !seen.insert(name.clone()) {
            second.window(name, read(&row[1])?);
        } else {
            sites.window(name, read(&row[1])?);
        }
    }
    if family {
        let Some(mut edits) = sites.windows(paths.to_vec(), true, &Default::default()) else {
            return Ok(None);
        };
        let extra: Vec<_> = paths
            .iter()
            .filter(|p| duplicates.contains(*p))
            .cloned()
            .collect();
        if !extra.is_empty() {
            let occupied = edits.keys().copied().collect();
            let Some(additions) = second.windows(extra, true, &occupied) else {
                return Ok(None);
            };
            edits.extend(additions);
        }
        return Ok(Some(edits));
    }
    let mut edits = publications::Edits::new();
    for path in paths {
        let occupied = edits.keys().copied().collect();
        let Some(item) = sites.windows(vec![path.clone()], false, &occupied) else {
            return Ok(None);
        };
        edits.extend(item);
    }
    Ok(Some(edits))
}

#[cfg(test)]
mod tests;
