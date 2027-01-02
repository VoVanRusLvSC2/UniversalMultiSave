//! Link the same Recovery owner projections used for inspection to the phase
//! router. A surviving-only link can check its owner but cannot allocate.
mod ordered;
pub(super) use ordered::PlayerRows;
#[path = "panel_proofs.rs"]
mod panel_proofs;
#[path = "persistent_controls.rs"]
mod persistent_controls;
use super::{strings, surface, Output};
use crate::coverage::handlers::live_properties;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::inventory::dialog_projection::Preset;
use ums_galaxy::transfer::{
    contracts::{self, Change},
    order::Order,
    owners::{self, Owner},
    projection::{Graph, Patch},
    router::Router,
    Names, Phase, Plan, Routes, Row,
};

#[derive(Default)]
pub(super) struct Projected {
    players: Vec<PlayerRows>,
    controls: BTreeMap<String, (Owner, surface::Control)>,
    windows: BTreeMap<String, surface::Dialog>,
    pages: BTreeMap<String, ums_galaxy::frames::panel_children::grids::pages::Pages>,
    retained: BTreeMap<String, super::existing::Window>,
    persistent: BTreeMap<String, String>,
    links: BTreeMap<String, (String, usize)>,
    dependencies: Vec<(String, Vec<String>)>,
    presets: Vec<Vec<String>>,
    layout_runs: Vec<Vec<String>>,
    modules: Vec<String>,
    checks: Vec<String>,
    notes: Vec<String>,
}

fn read<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid projected UI facts: {e}"))
}
fn rows(v: &Value) -> Result<&[Value], String> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "Missing UI projection list".into())
}

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

impl Projected {
    pub(super) fn collect(dialogs: &Value) -> Result<Self, String> {
        let live = &dialogs["live"];
        let selected = &live["selected"];
        let props = &live["properties"];
        let startup = &live["startup"];
        let mut out = Self::default();
        // A preset constructs its children in separate functions. Only the
        // approved roster has the original order of those calls. Raw recipes
        // also contain deferred families and must not schedule them.
        for note in rows(&dialogs["report"])? {
            let Some(tail) = note.as_str().and_then(|s| s.strip_prefix("WindowPreset\t")) else {
                continue;
            };
            let (owner, _) = tail.split_once('\t').ok_or("Malformed window preset")?;
            let preset = Preset::from_value(&dialogs["recipes"]["presets"][owner])?;
            if preset.note(owner) != note.as_str().unwrap_or_default() {
                return Err(format!("Conflicting startup child order for {owner}"));
            }
            out.presets.push(preset.members);
        }
        let mut graph = Graph {
            fixed: read(&props["meters"])?,
            ..Default::default()
        };
        let patch = Patch {
            profiles: read(&props["profiles"])?,
            panels: read(&props["panels"])?,
            samples: read(&props["samples"])?,
            named: read(&props["named"])?,
            ..Default::default()
        };
        let mut split = Names::new();
        let mut displaced = HashMap::new();
        let mut hosts = Routes::new();
        let mut runs = Vec::new();
        for section in [live, selected, props, startup] {
            out.notes.extend(strings(&section["report"])?);
        }
        for line in &out.notes {
            let cols = line.split('\t').collect::<Vec<_>>();
            match cols.as_slice() {
                ["SplitChild48" | "ProjectedChild48", "Control", path, _] => {
                    split.insert(path.to_string());
                }
                ["Displaced48", "Control", path, _, count] => {
                    graph.displaced.insert(path.to_string());
                    displaced.insert(
                        path.to_string(),
                        count
                            .parse()
                            .map_err(|_| format!("Invalid displacement for {path}"))?,
                    );
                }
                ["LayoutGroup50", "Control", host, items] => {
                    runs.push((*host, *items));
                    for child in items.split(',') {
                        if hosts.insert(child.into(), host.to_string()).is_some() {
                            return Err(format!("Repeated layout child {child}"));
                        }
                    }
                }
                _ => {}
            }
        }
        let mut owners = Routes::new();
        for link in rows(&live["links"])? {
            let path: String = read(&link[0])?;
            if owners.insert(path.clone(), read(&link[1])?).is_some() {
                return Err(format!("Duplicate live control {path}"));
            }
            if let Some(native) = link[3].as_str() {
                graph.native.insert(path, native.into());
            }
        }
        // Join consecutive runs on the same live window. The host was
        // created after its peers even though they are positioned against it.
        let mut siblings = BTreeMap::<_, Vec<String>>::new();
        let mut seen = Names::new();
        for (host, items) in runs {
            let owner = owners
                .get(host)
                .ok_or_else(|| format!("Missing layout host {host}"))?;
            let sequence = siblings.entry(owner).or_default();
            for path in items.split(',').chain([host]) {
                if owners.get(path) != Some(owner)
                    || !patch.profiles.contains(path)
                    || path.contains('[')
                    || !seen.insert(path.into())
                {
                    return Err(format!("Invalid layout sibling {path}"));
                }
                sequence.push(path.into());
            }
        }
        out.layout_runs = siblings.into_values().collect();
        let mut roots = Names::new();
        let mut edges = BTreeMap::new();
        for edge in rows(&selected["edges"])? {
            let path: String = read(&edge[0])?;
            let parent: String = read(&edge[1])?;
            roots.insert(parent.clone());
            // Use the owning declaration, not the live expression, which can
            // substitute a constant index or project only some child axes.
            out.dependencies.push((path.clone(), vec![parent.clone()]));
            if !graph.native.contains_key(&path)
                || split.contains(&path)
                || edges
                    .insert(path.clone(), (parent, strings(&edge[2])?))
                    .is_some()
            {
                return Err(format!("Invalid window edge for {path}"));
            }
        }
        let mut approved = Names::new();
        for section in [props, startup] {
            for line in strings(&section["approvals"])? {
                let path = line.split('\t').nth(2).ok_or("Malformed UI approval")?;
                if !approved.insert(path.to_owned()) {
                    return Err(format!("Conflicting UI approval for {path}"));
                }
                out.notes.push(line);
            }
        }
        for link in rows(&live["links"])? {
            let path = link[0].as_str().ok_or("Missing projected field")?;
            if split.contains(path) {
                continue;
            }
            let expr = &owners[path];
            let native = graph.native.get(path);
            let proof = patch.profiles.contains(path);
            if proof != approved.contains(path) || (proof && !edges.contains_key(path)) {
                return Err(format!("Incomplete control profile for {path}"));
            }
            let binding = if let Some((parent, axes)) = edges.remove(path) {
                live_properties::binding(
                    path,
                    &parent,
                    expr,
                    &axes,
                    &graph,
                    &patch,
                    hosts.remove(path),
                )?
            } else {
                let owner = Owner {
                    parent: expr.clone(),
                    kind: native.cloned(),
                    displaced: graph.displaced.contains(path),
                    ..Default::default()
                };
                let position = native.map(|_| surface::Position {
                    displaced: owner.displaced,
                    ..Default::default()
                });
                (
                    owner,
                    surface::Control {
                        position,
                        ..Default::default()
                    },
                )
            };
            out.controls.insert(path.into(), binding);
            out.notes
                .push(format!("LiveOwnerCheck\tControl\t{path}\t{expr}"));
            if let Some(kind) = native {
                out.notes
                    .push(format!("LiveControl48\tControl\t{path}\t{expr}\t{kind}"));
                out.notes.push(format!("StockPosition\tControl\t{path}"));
            }
            if !proof {
                let line = format!("Partial\tControl\t{path}\tExisting control");
                let verdict = contracts::Row::parse(&line)
                    .and_then(|r| r.live(&owners, &graph.native, &displaced));
                out.notes.push(match verdict {
                    Some(Change::Text(line)) => line,
                    Some(Change::Surviving(_, detail)) => {
                        format!("Partial\tControl\t{path}\t{detail}")
                    }
                    _ => return Err(format!("Missing lifetime verdict for {path}")),
                });
            }
        }
        if !edges.is_empty()
            || !hosts.is_empty()
            || !patch.profiles.iter().all(|p| out.controls.contains_key(p))
        {
            return Err("Incomplete projected control inventory".into());
        }
        let fixed: Names = rows(&startup["fixed"])?
            .iter()
            .map(|r| read(&r[0]))
            .collect::<Result<_, _>>()?;
        let builders: Names = rows(&dialogs["helpers"])?
            .iter()
            .filter(|r| r[1] == "Dialog")
            .map(|r| read(&r[0]))
            .collect::<Result<_, _>>()?;
        let mut cells = HashMap::new();
        for (path, index, width) in read::<Vec<(String, usize, usize)>>(&startup["cells"])? {
            cells.insert(path, (index.to_string(), width.to_string()));
        }
        let mut groups = HashMap::new();
        let mut members = HashMap::new();
        for (path, children, once) in
            read::<Vec<(String, Vec<String>, Option<String>)>>(&startup["atomic"])?
        {
            if children.is_empty() || groups.contains_key(&path) {
                return Err(format!("Invalid startup family for {path}"));
            }
            for (i, child) in children.iter().enumerate() {
                if members.insert(child.clone(), (path.clone(), i)).is_some() {
                    return Err(format!("Duplicate startup child {child}"));
                }
            }
            groups.insert(path, (children, once));
        }
        // Each atomic child depends on its window and its immediate predecessor.
        // Leave unrelated declarations alone when their order is already valid.
        for (child, parents) in &mut out.dependencies {
            let parent = &parents[0];
            if let Some((children, _)) = groups.get(parent) {
                let (_, i) = members
                    .remove(child)
                    .filter(|(owner, _)| owner == parent)
                    .ok_or_else(|| format!("Missing startup child {child} under {parent}"))?;
                if i > 0 {
                    parents.push(children[i - 1].clone());
                }
            }
        }
        if !members.is_empty() {
            return Err("Missing startup child projection".into());
        }
        for step in rows(&startup["steps"])? {
            let path: String = read(&step[0])?;
            let group = groups.get(&path);
            let dialog = surface::Dialog {
                window: roots.contains(&path),
                builder: builders.contains(&path),
                fixed: fixed.contains(&path),
                fixed_cell: cells.get(&path).cloned(),
                atomic: group.map(|x| x.0.clone()),
                once: group.and_then(|x| x.1.clone()),
                ..Default::default()
            };
            if !(dialog.window || dialog.fixed && dialog.builder)
                || (dialog.fixed || group.is_some()) != approved.contains(&path)
                || out.controls.contains_key(&path)
                || out.windows.insert(path.clone(), dialog).is_some()
            {
                return Err(format!("Invalid startup ownership for {path}"));
            }
            if !approved.contains(&path) {
                out.notes
                    .push(format!("Partial\tDialog\t{path}\tExisting window"));
            }
        }
        if !roots
            .iter()
            .chain(&fixed)
            .all(|p| out.windows.contains_key(p))
        {
            return Err("Incomplete startup window inventory".into());
        }
        // The bank preflight validates each bounded roster before its window slots.
        out.checks.extend(strings(&startup["guards"])?);
        out.checks.extend(strings(&startup["slots"])?);
        let mut add = |required: bool, source: &str| {
            if required {
                out.modules.push(source.into())
            }
        };
        add(!owners.is_empty(), template!("LiveOwner"));
        let raw = !graph.native.is_empty();
        add(raw, template!("ForgetControl"));
        add(raw, template!("LiveControl48"));
        add(raw, template!("StockPosition"));
        add(!out.windows.is_empty(), template!("WindowGraph49"));
        add(!groups.is_empty(), template!("AtomicWindow50"));
        add(
            !fixed.is_empty() || !groups.is_empty(),
            template!("FixedWindow49"),
        );
        add(
            !cells.is_empty() || !groups.is_empty(),
            template!("FixedCell49"),
        );
        add(!patch.profiles.is_empty(), template!("GraphControl49"));
        add(!patch.panels.is_empty(), template!("PanelAnchor49"));
        add(!patch.samples.is_empty(), template!("StockSample49"));
        add(!displaced.is_empty(), template!("DisplacedControls48"));
        add(
            !graph.displaced.is_disjoint(&patch.profiles),
            template!("GraphHistory49"),
        );
        out.modules.extend(strings(&live["modules"])?);
        out.modules.extend(strings(&startup["helpers"])?);
        Ok(out)
    }

    pub(super) fn kind(&self, path: &str) -> Option<&'static str> {
        if self.controls.contains_key(path) {
            Some("Control")
        } else if self.windows.contains_key(path) {
            Some("Dialog")
        } else {
            None
        }
    }

    /// An owner check on a surviving control alone cannot rebind a click.
    pub(super) fn button_parent(&self, path: &str) -> Option<&str> {
        let (owner, control) = self.controls.get(path)?;
        let position = control.position.as_ref()?;
        let axes = if owner.parent.contains('[') {
            vec!["i0".into()]
        } else {
            vec![]
        };
        (owner.profile
            && !owner.displaced
            && owner.edge.as_ref() == Some(&owners::indexed(&owner.parent, "Dialog", &axes))
            && owner.kind.as_deref() == Some(ums_galaxy::transfer::selectors::BUTTON)
            && position.profile
            && position.owner == owner.parent
            && self.windows.contains_key(&owner.parent))
        .then_some(owner.parent.as_str())
    }

    pub(super) fn edge_records(&self) -> Vec<String> {
        self.dependencies
            .iter()
            .filter_map(|(child, parents)| {
                let [path] = parents.as_slice() else {
                    return None;
                };
                let (owner, _) = self.controls.get(child)?;
                Some(format!(
                    "WindowEdge49\tControl\t{child}\t{path}\t{}",
                    owner.parent
                ))
            })
            .collect()
    }

    pub(super) fn fixed_drawings(&self, path: &str) -> Option<Vec<(String, String, usize)>> {
        if !self.pending_window(path) {
            return None;
        }
        let root = path.strip_suffix("[i0]")?;
        let mut cells = Vec::new();
        for (f, parents) in &self.dependencies {
            if parents.first().is_none_or(|p| p != path) {
                continue;
            }
            let (o, _) = self.controls.get(f)?;
            let slot = o
                .parent
                .strip_prefix(root)?
                .strip_prefix('[')?
                .strip_suffix(']')?
                .parse()
                .ok()?;
            if f.contains('[') && (!f.ends_with("[i0]") || f.matches('[').count() != 1)
                || o.displaced
                || !self.notes.iter().any(|r| {
                    r.starts_with(&format!(
                        "Supported\tControl\t{f}\tProjected stock control with window factory."
                    ))
                })
            {
                return None;
            }
            cells.push((f.clone(), o.kind.clone()?, slot));
        }
        (!cells.is_empty()).then_some(cells)
    }

    pub(super) fn retained_owner(&self, path: &str) -> bool {
        self.retained.contains_key(path) || self.fixed_loop_owner(path)
    }
    pub(super) fn pinned_portraits(
        &mut self,
        source: &str,
        map: &str,
        frames: &mut String,
    ) -> Result<Vec<ums_galaxy::transfer::seat_windows::stream::portrait::Portrait>, String> {
        let mut candidates = BTreeMap::new();
        for field in self.controls.keys() {
            let Some(parent) = self.persistent_parent(field) else {
                continue;
            };
            let Some((base, _)) = parent.split_once('[') else {
                continue;
            };
            if self.retained_owner(&format!("{base}[i0]"))
                && self.notes.iter().any(|s| {
                    s.starts_with(&format!(
                        "Partial\tControl\t{field}\tCheck parent {parent} on surviving handles."
                    ))
                })
            {
                candidates.insert(field.clone(), parent.to_owned());
            }
        }
        let list = ums_galaxy::transfer::seat_windows::stream::portrait::install(
            frames,
            source,
            map,
            &candidates,
        )?;
        for p in &list {
            let row = self
                .notes
                .iter_mut()
                .find(|r| {
                    r.starts_with(&format!(
                        "Partial\tControl\t{}\tCheck parent {} on surviving handles.",
                        p.path, p.owner
                    ))
                })
                .ok_or("Missing portrait proof")?;
            *row = p.verdict();
        }
        Ok(list)
    }

    pub(super) fn bind_drawings(&mut self, path: &str, verdict: String) -> Result<(), String> {
        let entry = self
            .notes
            .iter_mut()
            .find(|r| **r == format!("Partial\tDialog\t{path}\tExisting window"))
            .ok_or("Missing projected draw parent")?;
        *entry = verdict;
        Ok(())
    }

    pub(super) fn bind_pages(
        &mut self,
        pages: &ums_galaxy::frames::panel_children::grids::pages::Pages,
    ) -> Result<(), String> {
        let path = &pages.window;
        if !self.pending_window(path) || self.pages.insert(path.clone(), pages.clone()).is_some() {
            return Err(format!("Conflicting projected pages {path}"));
        }
        let before = self.notes.len();
        self.notes
            .retain(|l| l != &format!("Partial\tDialog\t{path}\tExisting window"));
        if before != self.notes.len() + 1 {
            return Err(format!("Missing projected pages {path}"));
        }
        Ok(())
    }

    pub(super) fn order(&self, order: &mut Order) {
        order.presets.extend_from_slice(&self.presets);
        order.groups.extend_from_slice(&self.layout_runs);
        order.owners.extend_from_slice(&self.dependencies);
    }

    pub(super) fn configure(&self, router: &mut Router) {
        router.widgets.dialogs.extend(self.windows.keys().cloned());
    }

    // WindowSlot50 preflight is compiled before the worker projections
    // exist. Apply the same exclusion as the four ordinary row phases.
    pub(super) fn bind_mirrors(&mut self, plan: &Plan) -> Result<(), String> {
        for (alias, slots) in &plan.dialog_mirrors {
            let key = owners::indexed(alias, "Dialog", &["i0".to_owned()]);
            let address = format!("k={key};");
            let mut found = self.checks.iter_mut().filter(|s| s.trim() == address);
            let line = found
                .next()
                .ok_or_else(|| format!("Missing menu preflight {alias}"))?;
            if found.next().is_some() {
                return Err(format!("Ambiguous menu preflight {alias}"));
            }
            *line = format!(
                "    {}{address}",
                ums_galaxy::transfer::window_slots::skip_mirrors(slots)
            );
        }
        Ok(())
    }

    pub(super) fn install(
        &self,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        report: &mut Vec<String>,
    ) -> Result<(), String> {
        for body in &self.modules {
            if !lines.iter().any(|line| line.trim() == body.trim()) {
                lines.push(body.clone());
            }
        }
        checks.extend_from_slice(&self.checks);
        report.extend_from_slice(&self.notes);
        Ok(())
    }

    pub(super) fn step(&self, plan: &Plan, row: &Row, index: bool) -> Result<Output, String> {
        if let Some(window) = self.windows.get(&row.path) {
            if row.phase == Phase::Refresh {
                return Ok(Output {
                    code: surface::refresh(row, index),
                    ..Default::default()
                });
            }
            let mut out = window.emit(plan, row)?;
            if let Some(pages) = self.pages.get(&row.path) {
                match row.phase {
                    Phase::Save => {
                        out.code = pages.call(0);
                        out.checks.extend(row.begin());
                        out.checks.extend(row.finish(&pages.call(1))?);
                        out.readback.extend(row.begin());
                        out.readback.extend(row.finish(&pages.call(2))?);
                        out.report.push(format!("Supported\tDialog\t{}\tIndexed pages. Ordered prefix, delayed controls and active click bindings checked. Fade timing approximate.",row.path));
                    }
                    Phase::Prepare => out.code = pages.call(3),
                    _ => (),
                }
            }
            if let Some(proof) = self.retained.get(&row.path) {
                match row.phase {
                    Phase::Save => proof.capture(row, &mut out)?,
                    Phase::Restore => out.code = proof.restore(row),
                    Phase::Prepare | Phase::Refresh => {}
                }
            }
            return Ok(out);
        }
        let (owner, control) = self
            .controls
            .get(&row.path)
            .ok_or("Missing projected control")?;
        match row.phase {
            Phase::Save => {
                let mut out = control.capture(plan, row, &row.key_line)?;
                out.code = owner.guard(row, &out.code);
                out.checks.extend(owner.preflight(row, &row.key_line)?);
                if let Some(selector) = self.persistent.get(&row.path) {
                    Self::require_child(row, &owner.parent, selector, &mut out);
                    if let Some((target, delta)) = self.links.get(&row.path) {
                        Self::require_anchor(row, selector, target, *delta, &mut out);
                    }
                }
                Ok(out)
            }
            Phase::Prepare => {
                let mut out = control.prepare(plan, row);
                out.code = owner.guard(row, &out.code);
                Ok(out)
            }
            Phase::Refresh => Ok(Output {
                code: surface::refresh(row, index),
                ..Default::default()
            }),
            Phase::Restore => Ok(Output::default()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        json!({"helpers":[],"report":[],"live":{
            "links":[["icons[i0]","menus[2]",[],"c_triggerControlTypeImage"],["label","menus[2]",[],null]],
            "report":[], "modules":[],
            "selected":{"edges":[["icons[i0]","menus[i0]",["2"],null]],"report":[]},
            "properties":{"meters":{},"profiles":["icons[i0]"],"panels":{},"samples":{"icons[i0]":3},"named":{},
                "approvals":["Supported\tControl\ticons[i0]\tProjected stock control"],"report":[]},
            "startup":{"steps":[["menus[i0]"]],"approvals":[],"cells":[],"atomic":[],"slots":[],"guards":[],"helpers":[],"report":[],"fixed":[]}
        }})
    }

    #[test]
    fn delayed_buttons_require_the_profile_and_matching_parent_axis() {
        let mut input = fixture();
        let live = &mut input["live"];
        live["links"][0][1] = json!("menus[i0]");
        live["links"][0][3] = json!("c_triggerControlTypeButton");
        let parent = |data: &Value| {
            Projected::collect(data)
                .unwrap()
                .button_parent("icons[i0]")
                .map(str::to_owned)
        };
        assert!(parent(&input).is_none());
        input["live"]["selected"]["edges"][0][2] = json!(["i0"]);
        assert_eq!(parent(&input).as_deref(), Some("menus[i0]"));
        input["live"]["properties"]["profiles"] = json!([]);
        input["live"]["properties"]["approvals"] = json!([]);
        assert!(parent(&input).is_none());
    }

    #[test]
    fn bounded_roster_guards_precede_window_slots_in_preflight() {
        let mut input = fixture();
        let startup = &mut input["live"]["startup"];
        startup["guards"] = json!(["check_first();", "check_second();"]);
        startup["slots"] = json!(["check_window();"]);
        let linked = Projected::collect(&input).unwrap();
        let mut checks = vec![];
        linked
            .install(&mut vec![], &mut checks, &mut vec![])
            .unwrap();
        assert_eq!(
            checks,
            ["check_first();", "check_second();", "check_window();"]
        );
    }

    #[test]
    fn parent_key_uses_proven_slot_instead_of_child_axis() {
        let linked = Projected::collect(&fixture()).unwrap();
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let emit = |phase| {
            let row = plan
                .row(
                    "icons[i0]",
                    "Control",
                    vec![("i0".into(), "8".into())],
                    phase,
                )
                .unwrap();
            linked.step(&plan, &row, true).unwrap()
        };
        let save = emit(Phase::Save);
        assert!(save
            .code
            .contains("UMSF48_LiveOwner(k,icons[i0],menus[2],true)"));
        assert!(save.code.contains("UMSF49_SampleLive"));
        assert!(save.checks.join("\n").contains("IntToString(2)"));
        assert!(save
            .readback
            .join("\n")
            .contains("UMSF49_GraphControl(k,icons[i0],menus[2]"));
        let prepare = emit(Phase::Prepare);
        assert!(
            prepare.code.find("UMSF48_PrepareRaw").unwrap()
                < prepare.code.find("UMSX_Control").unwrap()
        );
        assert!(emit(Phase::Refresh).code.contains("UMSW_Track"));
        let mut router = Router::default();
        linked.configure(&mut router);
        assert!(router.widgets.dialogs.contains("menus[i0]"));
    }

    #[test]
    fn layout_peers_and_hosts_replay_in_authored_order_only_during_prepare() {
        let mut data = fixture();
        let live = &mut data["live"];
        for name in ["frame", "a", "b", "title", "x", "y"] {
            live["links"].as_array_mut().unwrap().push(json!([
                name,
                "menus[2]",
                [],
                "c_triggerControlTypeImage"
            ]));
            live["selected"]["edges"]
                .as_array_mut()
                .unwrap()
                .push(json!([name, "menus[i0]", ["2"], null]));
            live["properties"]["profiles"]
                .as_array_mut()
                .unwrap()
                .push(json!(name));
            live["properties"]["approvals"]
                .as_array_mut()
                .unwrap()
                .push(json!(format!(
                    "Supported\tControl\t{name}\tProjected stock control"
                )));
        }
        live["properties"]["report"] = json!([
            "LayoutGroup50\tControl\ttitle\tx,y",
            "LayoutGroup50\tControl\tframe\ta,b"
        ]);
        let mut order = Order {
            rows: [
                "menus[i0]",
                "icons[i0]",
                "frame",
                "a",
                "unrelated",
                "y",
                "b",
                "x",
                "title",
            ]
            .into_iter()
            .map(|name| {
                (
                    name.into(),
                    if name == "menus[i0]" {
                        "Dialog".into()
                    } else {
                        "Control".into()
                    },
                )
            })
            .collect(),
            ..Default::default()
        };
        Projected::collect(&data).unwrap().order(&mut order);
        assert_eq!(order.indices(false).unwrap().0, (0..9).collect::<Vec<_>>());
        assert_eq!(order.indices(true).unwrap().0, [0, 1, 7, 5, 4, 8, 3, 6, 2]);
        data["live"]["links"][2][1] = json!("menus[3]");
        assert!(Projected::collect(&data).is_err());
        data["live"]["links"][2][1] = json!("menus[2]");
        data["live"]["properties"]["report"][1] = json!("LayoutGroup50\tControl\tframe\ta,x");
        assert!(Projected::collect(&data).is_err());
    }

    #[test]
    fn approved_preset_reorders_only_its_own_prepare_slots() {
        let mut input = fixture();
        input["recipes"] = json!({"presets":{
            "menu":["make",["background","title","border"],[["title","border"]]],
            "deferred":["other",["unavailable"],[]]
        }});
        input["report"] =
            json!(["WindowPreset\tmenu\tmake\tbackground,title,border\ttitle>border"]);
        let mut order = Order {
            rows: vec![
                ("menu".into(), "Dialog".into()),
                ("title".into(), "Control".into()),
                ("unrelated".into(), "Control".into()),
                ("border".into(), "Control".into()),
                ("background".into(), "Control".into()),
                ("menus[i0]".into(), "Dialog".into()),
                ("icons[i0]".into(), "Control".into()),
            ],
            ..Default::default()
        };
        Projected::collect(&input).unwrap().order(&mut order);
        assert_eq!(order.indices(false).unwrap().0, vec![0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(order.indices(true).unwrap().0, vec![0, 5, 4, 2, 1, 3, 6]);
        input["recipes"]["presets"]["menu"][1] = json!(["border", "title", "background"]);
        assert!(Projected::collect(&input).is_err());
    }

    #[test]
    fn atomic_window_uses_constructor_order_only_for_prepare() {
        let mut input = fixture();
        let live = &mut input["live"];
        live["links"] = json!([
            ["first", "menu", [], "c_triggerControlTypeLabel"],
            ["last", "menu", [], "c_triggerControlTypeLabel"]
        ]);
        live["selected"]["edges"] =
            json!([["last", "menu", [], null], ["first", "menu", [], null]]);
        live["properties"]["approvals"] = json!([]);
        live["properties"]["profiles"] = json!([]);
        live["properties"]["samples"] = json!({});
        live["startup"]["steps"] = json!([["menu"]]);
        live["startup"]["approvals"] = json!(["Supported\tDialog\tmenu\tAtomic window"]);
        live["startup"]["atomic"] = json!([["menu", ["first", "last"], null]]);
        let mut order = Order {
            rows: vec![
                ("menu".into(), "Dialog".into()),
                ("last".into(), "Control".into()),
                ("other".into(), "Control".into()),
                ("first".into(), "Control".into()),
            ],
            ..Default::default()
        };
        Projected::collect(&input).unwrap().order(&mut order);
        assert_eq!(order.indices(false).unwrap().0, vec![0, 1, 2, 3]);
        assert_eq!(order.indices(true).unwrap().0, vec![0, 3, 2, 1]);
        input["live"]["startup"]["atomic"] = json!([["menu", ["first", "foreign"], null]]);
        assert!(Projected::collect(&input).is_err());
    }

    #[test]
    fn surviving_only_links_do_not_gain_a_constructor_or_approval() {
        let linked = Projected::collect(&fixture()).unwrap();
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let row = plan
            .row("label", "Control", vec![], Phase::Prepare)
            .unwrap();
        let code = linked.step(&plan, &row, false).unwrap().code;
        assert!(code.contains("UMSF48_LiveOwner"));
        assert!(!code.contains("PrepareRaw"));
        assert!(linked
            .notes
            .iter()
            .any(|r| r.starts_with("Partial\tControl\tlabel\t")));
    }

    #[test]
    fn incomplete_or_conflicting_projections_are_rejected() {
        let mut input = fixture();
        input["live"]["startup"]["steps"] = json!([]);
        assert!(Projected::collect(&input).is_err());
        let mut input = fixture();
        input["live"]["properties"]["approvals"] = json!([]);
        assert!(Projected::collect(&input).is_err());
        let mut input = fixture();
        input["live"]["report"] = json!(["SplitChild48\tControl\ticons[i0]\tmenus[2]"]);
        assert!(Projected::collect(&input).is_err());
    }
}
