//! Link a single immutable GUI snapshot with its executable Galaxy source.
//! Resolve all addresses before emitting either output. Detached definitions
//! still participate in observer analysis, but never keep a dependency alive.
use super::{children, identity, local, script, script_code, Scope};
use crate::gui::{
    actions, binding,
    transaction::{splice, Edits},
};
use crate::xml::escape;
use roxmltree::{Document, Node, NodeId};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use ums_galaxy::{
    effects::Effects,
    frames::CAPACITY,
    linker::{Scenario, BIND},
    observers::{self, API},
};
use ums_recovery::{analysis::Analysis, Failure};

pub struct Plan<'a> {
    pub scenario: Scenario<'a>,
    pub load: &'a str,
    pub required: HashSet<String>,
    pub inspect_scripts: bool,
    pub watcher: &'a str,
    pub external: Vec<(String, String)>,
    pub expanded: bool,
    pub films: bool,
}

fn edges(n: Node<'_, '_>, removed: &HashSet<NodeId>) -> Vec<actions::Edge> {
    n.descendants()
        .skip(1)
        .filter(|e| removed.is_empty() || !e.ancestors().any(|a| removed.contains(&a.id())))
        .filter(|e| e.attribute("Type").is_some_and(|s| !s.is_empty()))
        .map(|e| {
            let (kind, id) = identity(e);
            (e.attribute("Library").unwrap_or_default().into(), kind, id)
        })
        .collect()
}
fn stale(root: Node<'_, '_>) -> HashSet<NodeId> {
    stale_after(root, &HashSet::new())
}

pub(super) fn stale_after(root: Node<'_, '_>, removed: &HashSet<NodeId>) -> HashSet<NodeId> {
    let roots = children(root)
        .filter(|n| n.has_tag_name("Root"))
        .flat_map(|node| edges(node, removed))
        .collect::<Vec<_>>();
    let nodes = children(root)
        .filter(|n| n.has_tag_name("Element"))
        .collect::<Vec<_>>();
    let defs = nodes
        .iter()
        .map(|&n| (identity(n), edges(n, removed)))
        .collect::<Vec<_>>();
    actions::detached(root.attribute("Id").unwrap_or_default(), &roots, &defs)
        .into_iter()
        .map(|i| nodes[i].id())
        .collect()
}
fn snippets<'a, 's: 'a>(owner: Node<'a, 's>) -> Vec<Node<'a, 's>> {
    children(owner)
        .filter(|n| n.has_tag_name("Element"))
        .flat_map(children)
        .filter(|n| n.has_tag_name("ScriptCode") && n.text().is_some_and(|s| !s.is_empty()))
        .collect()
}

fn route(owner: Node<'_, '_>, drop: &HashSet<NodeId>, edits: &mut Edits) {
    if owner.attribute("Id") == Some(API) {
        return;
    }
    let by_id: HashMap<_, _> = observers::catalog::GUI
        .iter()
        .map(|&(name, id)| (id, name))
        .collect();
    for call in children(owner).filter(|n| {
        n.has_tag_name("Element")
            && n.attribute("Type") == Some("FunctionCall")
            && !drop.contains(&n.id())
    }) {
        for def in children(call)
            .filter(|n| n.has_tag_name("FunctionDef") && n.attribute("Library") == Some("Ntve"))
        {
            if let Some(name) = def.attribute("Id").and_then(|id| by_id.get(id)) {
                // Keep parameter definitions, anchors and presets in their original library.
                for (key, value) in [("Library", API.into()), ("Id", observers::adapter_id(name))] {
                    edits.push((def.attribute_node(key).unwrap().range_value(), value));
                }
            }
        }
    }
}

fn update(node: Node<'_, '_>, value: &str, edits: &mut Edits) -> Result<(), Failure> {
    if node.text() == Some(value) {
        return Ok(());
    }
    let mut parts = node.children();
    let text = parts
        .next()
        .filter(Node::is_text)
        .ok_or_else(|| Failure::InvalidPlan("Missing script text".into()))?;
    if parts.next().is_some() {
        return Err(Failure::InvalidPlan(
            "Cannot replace mixed ScriptCode content".into(),
        ));
    }
    edits.push((text.range(), escape(value)));
    Ok(())
}

struct Observed {
    code: String,
    adapter: String,
    report: String,
}
fn observe(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    root: Node<'_, '_>,
    plan: &Plan<'_>,
    source: &str,
    drop: &HashSet<NodeId>,
    edits: &mut Edits,
) -> Result<Observed, Failure> {
    let nodes = snippets(root);
    let texts = |ns: &[Node<'_, '_>]| ns.iter().map(|n| n.text().unwrap().to_owned()).collect();
    let (code, adapter, updates, report) = ast.observe_export(
        source,
        plan.scenario.adapter,
        plan.scenario.cinema,
        texts(&nodes),
    )?;
    if nodes.len() != updates.len() {
        return Err(Failure::InvalidPlan(
            "Incomplete editor observer plan".into(),
        ));
    }
    let mut custom = vec![];
    for (n, value) in nodes.into_iter().zip(updates) {
        let owner = n.parent().unwrap();
        if !drop.contains(&owner.id()) {
            update(n, &value, edits)?
        }
        if owner.attribute("Type") == Some("CustomScript") {
            custom.push(value)
        }
    }
    let mut ids = vec![];
    let mut library_nodes = vec![];
    route(root, drop, edits);
    for lib in
        children(root).filter(|n| n.has_tag_name("Library") && n.attribute("Id") != Some(API))
    {
        ids.push(lib.attribute("Id").unwrap_or_default().to_owned());
        library_nodes.extend(snippets(lib));
        route(lib, drop, edits);
    }
    let (code, changes) =
        ast.route_libraries(effects, &code, ids, custom, texts(&library_nodes))?;
    for (i, value) in changes {
        update(
            *library_nodes
                .get(i)
                .ok_or_else(|| Failure::InvalidPlan("Unknown library script".into()))?,
            &value,
            edits,
        )?;
    }
    Ok(Observed {
        code,
        adapter,
        report,
    })
}

fn append(xml: &str, n: Node<'_, '_>, fragment: String, edits: &mut Edits) -> Result<(), Failure> {
    let r = n.range();
    if xml[r.clone()].ends_with("/>") {
        edits.push((
            r.end - 2..r.end,
            format!(">{fragment}</{}>", n.tag_name().name()),
        ));
    } else {
        let at = r.start
            + xml[r]
                .rfind("</")
                .ok_or_else(|| Failure::InvalidPlan("Missing XML end tag".into()))?;
        edits.push((at..at, fragment));
    }
    Ok(())
}

fn install(
    xml: &str,
    root: Node<'_, '_>,
    plan: &mut Plan<'_>,
    edits: &mut Edits,
) -> Result<(), Failure> {
    let scope = Scope::new(root);
    let mut trees = children(root).filter(|n| n.has_tag_name("Root"));
    let tree = trees
        .next()
        .ok_or_else(|| Failure::InvalidPlan("Missing GUI Root".into()))?;
    if trees.next().is_some()
        || ["AB170000", "AB170001"]
            .iter()
            .any(|id| scope.used.contains(*id))
    {
        return Err(Failure::InvalidPlan(
            "Ambiguous GUI Root or existing UMS bindings".into(),
        ));
    }
    let mut actions = children(root)
        .filter(|n| n.has_tag_name("Element") && n.attribute("Type") == Some("Trigger"))
        .flat_map(children)
        .filter(|a| a.has_tag_name("Action") && local(*a) && a.attribute("Id") == Some(plan.load));
    let load = actions
        .next()
        .ok_or_else(|| Failure::InvalidPlan("Missing GUI startup action".into()))?;
    if plan.load.is_empty() || actions.next().is_some() {
        return Err(Failure::InvalidPlan("Ambiguous GUI startup action".into()));
    }
    let at = load.range().end;
    edits.push((
        at..at,
        r#"<Action Type="FunctionCall" Id="AB170001" />"#.into(),
    ));
    let mut custom = vec![];
    if plan.inspect_scripts {
        for n in children(root)
            .filter(|n| n.has_tag_name("Element") && n.attribute("Type") == Some("CustomScript"))
        {
            if let Some(id) = n.attribute("Id").filter(|s| !s.is_empty()) {
                let code = children(n)
                    .find(|n| n.has_tag_name("ScriptCode"))
                    .and_then(|n| n.text())
                    .unwrap_or_default();
                custom.push((id.into(), code.into()));
            }
        }
    }
    let position = binding::position(
        &scope.tree.0,
        &scope.tree.2,
        std::mem::take(&mut plan.required),
        custom,
        plan.watcher,
    )
    .map_err(Failure::InvalidPlan)?;
    let item = r#"<Item Type="CustomScript" Id="AB170000" />"#.to_owned();
    if let Some(next) = children(tree).nth(position) {
        let at = next.range().start;
        edits.push((at..at, item));
    } else {
        append(xml, tree, item, edits)?
    }
    Ok(())
}

fn dependencies(
    root: Node<'_, '_>,
    drop: &HashSet<NodeId>,
    plan: &Plan<'_>,
    report: &mut String,
) -> (String, String) {
    let mut headers = String::new();
    let mut starts = String::new();
    if !plan.external.is_empty() {
        let used: HashSet<_> = root
            .children()
            .filter(|n| !drop.contains(&n.id()))
            .flat_map(|n| n.descendants())
            .chain(std::iter::once(root))
            .filter_map(|n| n.attribute("Library"))
            .collect();
        let mut lost = vec![];
        for (id, file) in &plan.external {
            if !used.contains(id.as_str()) {
                writeln!(headers, "include \"{file}\"").unwrap();
                writeln!(starts, "lib{id}_InitLib();").unwrap();
                lost.push(id.as_str());
            }
        }
        if !lost.is_empty() {
            writeln!(
                report,
                "WorkerLibraries\t{}\t{}",
                lost.len(),
                lost.join(", ")
            )
            .unwrap()
        }
    }
    (headers, starts)
}

pub fn link(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    xml: &str,
    source: &str,
    mut plan: Plan<'_>,
) -> Result<(String, String, String), Failure> {
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let root = doc.root_element();
    let mut edits = vec![];
    install(xml, root, &mut plan, &mut edits)?;
    // The injected action has no arguments or references to author nodes.
    // Compute reachability on the original graph so no new edge masks an orphan.
    let cleanup = plan.expanded || plan.films;
    let drop = if cleanup { stale(root) } else { HashSet::new() };
    let Observed {
        code,
        adapter,
        mut report,
    } = if plan.expanded {
        observe(ast, effects, root, &plan, source, &drop, &mut edits)?
    } else {
        Observed {
            code: source.into(),
            adapter: plan.scenario.adapter.into(),
            report: String::new(),
        }
    };
    let adapter = if plan.expanded {
        ums_galaxy::transfer::phase_parts::split(&adapter).map_err(Failure::InvalidPlan)?
    } else {
        adapter
    };
    let linked = Scenario {
        adapter: &adapter,
        ..plan.scenario
    }
    .link(&code)
    .map_err(Failure::InvalidPlan)?;
    if cleanup {
        writeln!(report, "Cleanup\tDetached GUI nodes\t{}", drop.len()).unwrap();
        for n in children(root).filter(|n| drop.contains(&n.id())) {
            edits.push((n.range(), String::new()))
        }
    }
    writeln!(
        report,
        "WaitCapacity\t{CAPACITY}\tConcurrent frames, independent of site count"
    )
    .unwrap();
    let (headers, starts) = dependencies(root, &drop, &plan, &mut report);
    let gui = script_code(&(headers + &linked.editor));
    let call = script(&(starts + BIND));
    append(
        xml,
        root,
        format!(
            r#"<Element Type="CustomScript" Id="AB170000">{gui}</Element><Element Type="FunctionCall" Id="AB170001">{call}</Element>"#
        ),
        &mut edits,
    )?;
    let xml = splice(xml, edits).map_err(Failure::InvalidPlan)?;
    Ok((linked.game, xml, report))
}
