//! Pair native event registration with its map-owned XML reference. Computed
//! durations get a fresh parameter so other actions keep their original input.
use super::{children, local, script_code, Analysis, Failure, Scope};
use crate::gui::{bindings, transaction::splice, walk};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use ums_galaxy::events::clocks::{self, Editor, EventRef, Plan};

fn relevant(code: &str) -> bool {
    code.contains(clocks::PERIODIC) || code.contains(clocks::ELAPSED)
}

fn id<'a>(node: Node<'a, '_>) -> &'a str {
    node.attribute("Id").unwrap_or_default()
}

pub struct Projection {
    pub plan: Plan,
    pub updates: Vec<(usize, usize, Option<String>)>,
    pub additions: String,
    edits: crate::gui::transaction::Edits,
}

/// Identical changes for a retained editor document and a serialized map.
/// The host addresses children by ordinal, native builds use source ranges.
pub fn project(xml: &str, source: &str, ast: &mut Analysis) -> Result<Projection, Failure> {
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let root = doc.root_element();
    let scope = Scope::new(root);
    let names = clocks::names(source).map_err(Failure::InvalidPlan)?;
    let tree = &scope.tree;
    let order = walk(&tree.0, tree.1, &tree.2, &HashSet::new()).map_err(Failure::InvalidPlan)?;
    let mut editor = Editor::default();
    let mut uses = HashMap::new();
    for event in root.descendants().filter(|n| n.has_tag_name("Event")) {
        *uses.entry(id(event)).or_insert(0usize) += 1;
    }
    let mut calls = HashMap::new();
    for &node in &scope.nodes {
        if !node.has_tag_name("Element") || id(node).is_empty() {
            continue;
        }
        match node.attribute("Type") {
            Some("FunctionCall") => {
                calls
                    .entry(id(node))
                    .and_modify(|v| *v = None)
                    .or_insert(Some(node));
            }
            Some("Param") => {
                editor.params.insert(id(node).to_owned());
            }
            _ => {}
        }
    }
    let mut refs = HashMap::new();
    for (name, i) in bindings(&order.triggers, &tree.2, &names, "") {
        let node = scope.nodes[scope.definitions[i]];
        let mut events = vec![];
        for (index, event) in children(node)
            .filter(|n| n.has_tag_name("Event"))
            .enumerate()
        {
            let key = id(event);
            let call = calls.get(key).copied().flatten().filter(|_| local(event));
            let native = call.and_then(|n| {
                children(n).find(|d| {
                    d.has_tag_name("FunctionDef") && d.attribute("Library") == Some("Ntve")
                })
            });
            let args = call
                .into_iter()
                .flat_map(children)
                .filter(|n| n.has_tag_name("Parameter"))
                .collect::<Vec<_>>();
            events.push(EventRef {
                native: native.map(id).unwrap_or_default().into(),
                unique: uses.get(key) == Some(&1),
                parameter_count: args.len(),
                imported: args.iter().any(|a| !local(*a)),
            });
            refs.insert((name.clone(), index), (event, native, args));
        }
        editor.triggers.insert(name, events);
    }
    let plan = ast.project_clocks(source, editor, None)?;
    let mut edits = vec![];
    let mut add = String::new();
    let mut updates = vec![];
    let indices = scope
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id(), i))
        .collect::<HashMap<_, _>>();
    let bad = || Failure::InvalidPlan("Missing timer event reference".into());
    let mut update = |node: Node<'_, '_>, value: Option<String>| -> Result<(), Failure> {
        let parent = node.parent().ok_or_else(bad)?;
        let owner = *indices.get(&parent.id()).ok_or_else(bad)?;
        let index = children(parent).position(|n| n == node).ok_or_else(bad)?;
        let range = if value.is_some() {
            node.attribute_node("Id").ok_or_else(bad)?.range_value()
        } else {
            node.range()
        };
        edits.push((range, value.clone().unwrap_or_default()));
        updates.push((owner, index, value));
        Ok(())
    };
    for (name, index, change) in &plan.changes {
        let (event, native, args) = refs.get(&(name.clone(), *index)).ok_or_else(bad)?;
        if let Some((pid, expression)) = change {
            let [first, second] = args.as_slice() else {
                return Err(bad());
            };
            let def = native.ok_or_else(bad)?;
            update(def, Some("00000049".into()))?;
            update(*first, Some(pid.clone()))?;
            update(*second, None)?;
            add.push_str(&format!(r#"<Element Type="Param" Id="{pid}"><ParameterDef Type="ParamDef" Library="Ntve" Id="00000086"/><CustomType Type="timer"/>{}</Element>"#,script_code(expression)));
        } else {
            update(*event, None)?;
        }
    }
    if !add.is_empty() {
        let end = scope.nodes.last().ok_or_else(bad)?.range().end;
        edits.push((end..end, add.clone()));
    }
    Ok(Projection {
        plan,
        updates,
        additions: add,
        edits,
    })
}

pub fn bind(
    ast: &mut Analysis,
    xml: String,
    source: String,
    paths: &[String],
    bodies: &mut [String],
) -> Result<(String, Plan), Failure> {
    let (xml, mut plan) = if relevant(&source) {
        let patch = project(&xml, &source, ast)?;
        let xml = if patch.edits.is_empty() {
            xml
        } else {
            splice(&xml, patch.edits).map_err(Failure::InvalidPlan)?
        };
        (xml, patch.plan)
    } else {
        let mut plan = Plan::default();
        plan.output.code = source;
        (xml, plan)
    };
    if plan.output.runtime.is_empty() && xml.contains("umsSourceInit") {
        let doc = Document::parse(&xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
        let owns = children(doc.root_element()).any(|n| {
            n.has_tag_name("Element")
                && n.attribute("Type") == Some("CustomScript")
                && children(n)
                    .any(|x| x.has_tag_name("InitFunc") && x.text() == Some("umsSourceInit"))
        });
        if owns {
            if let Some(i) = paths.iter().position(|p| {
                p.rsplit(['/', '\\'])
                    .next()
                    .is_some_and(|p| p.eq_ignore_ascii_case("UMSMapSource.galaxy"))
            }) {
                let body = bodies
                    .get_mut(i)
                    .ok_or_else(|| Failure::InvalidPlan("Missing clock include".into()))?;
                if relevant(body) {
                    let local =
                        ast.project_clocks(body, Editor::default(), Some("umsSourceInit".into()))?;
                    *body = local.output.code;
                    plan.keys.extend(local.keys);
                    plan.output.runtime = local.output.runtime;
                    plan.output.diagnostics.push_str(&local.output.diagnostics);
                }
            }
        }
    }
    Ok((xml, plan))
}
