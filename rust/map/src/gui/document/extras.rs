//! Compile library delays and map action definitions against the original
//! editor ordering. Only materialize the transaction after Galaxy planning
//! succeeds, so a failed worker cannot detach an event or its parameters.
use super::{
    active, children, export::stale_after, handlers::Owners, identity, script, Scope, Transaction,
};
use crate::gui::{
    actions::Calls,
    walk,
    workers::{Editor, Inputs, Library, Plan, Worker},
};
use roxmltree::{Document, Node, NodeId};
use std::collections::{BTreeMap, HashSet};
use ums_recovery::{analysis::Analysis, Failure};

fn has(node: Node<'_, '_>, tag: &str) -> bool {
    children(node).any(|n| n.has_tag_name(tag))
}
pub(super) fn owned(node: Node<'_, '_>, owner: &str) -> bool {
    node.attribute("Library")
        .is_none_or(|s| s.is_empty() || s == owner)
}
fn references(node: Node<'_, '_>, tag: &str, owner: &str) -> Vec<String> {
    // Preserve foreign positions. Omitting a foreign first action could
    // turn the second action into a spurious leading wait.
    children(node)
        .filter(|n| n.has_tag_name(tag))
        .map(|n| {
            if owned(n, owner) {
                identity(n).1
            } else {
                String::new()
            }
        })
        .collect()
}
pub(super) fn call_rows(scope: &Scope<'_, '_>, owner: &str) -> Vec<crate::gui::actions::Call> {
    scope
        .calls
        .iter()
        .map(|&i| {
            let node = scope.nodes[i];
            let natives = children(node)
                .filter(|n| n.has_tag_name("FunctionDef") && n.attribute("Library") == Some("Ntve"))
                .map(|n| identity(n).1)
                .collect();
            let refs = children(node)
                .filter(|n| n.attribute("Type") == Some("FunctionCall") && owned(*n, owner))
                .map(|n| identity(n).1)
                .collect();
            (identity(node).1, !active(node), natives, refs)
        })
        .collect()
}

#[derive(Default)]
struct Addresses {
    libraries: Vec<(usize, Vec<usize>)>,
    actions: Vec<usize>,
}

fn project(root: Node<'_, '_>, names: Vec<String>) -> Result<(Editor, Addresses, Owners), String> {
    let mut editor = Editor::default();
    let mut addresses = Addresses::default();
    for (i, node) in children(root).enumerate() {
        if !node.has_tag_name("Library")
            || !has(node, "Root")
            || node.attribute("Id") == Some("A55E0401")
        {
            continue;
        }
        let scope = Scope::new(node);
        let id = identity(node).1;
        let order = walk(&scope.tree.0, scope.tree.1, &scope.tree.2, &HashSet::new())?;
        let mut positions = vec![];
        let mut triggers = vec![];
        for j in order.triggers {
            let at = scope.definitions[j];
            let t = scope.nodes[at];
            positions.push(at);
            triggers.push((
                has(t, "InitiallyOff"),
                has(t, "Condition"),
                references(t, "Event", &id),
                references(t, "Action", &id),
            ));
        }
        editor.libraries.push(Library {
            calls: Calls::new(call_rows(&scope, &id)),
            id,
            triggers,
        });
        addresses.libraries.push((i, positions));
    }
    let scope = Scope::new(root);
    let order = walk(&scope.tree.0, scope.tree.1, &scope.tree.2, &HashSet::new())?;
    let id = identity(root).1;
    let owners = Owners::from_order(names, &order.triggers, &scope.tree.2)?;
    for j in order.actions {
        let at = scope.definitions[j];
        let n = scope.nodes[at];
        addresses.actions.push(at);
        editor.actions.push((
            children(n).filter(|c| c.has_tag_name("Parameter")).count(),
            has(n, "FlagAction"),
            references(n, "FunctionCall", &id),
        ));
    }
    if !editor.actions.is_empty() {
        editor.calls = Calls::new(call_rows(&scope, &id));
        editor.ids = scope.used;
    }
    Ok((editor, addresses, owners))
}

impl Addresses {
    fn edits(&self, root: Node<'_, '_>, plan: &Plan) -> Result<Transaction, String> {
        let mut tx = Transaction::default();
        let nodes: Vec<_> = children(root).collect();
        let mut retired = BTreeMap::<usize, HashSet<NodeId>>::new();
        for &(lib, index) in &plan.detached {
            let (at, positions) = self.libraries.get(lib).ok_or("Unknown library scope")?;
            let pos = *positions.get(index).ok_or("Unknown library trigger")?;
            let trigger = children(nodes[*at])
                .nth(pos)
                .ok_or("Missing library trigger")?;
            let mut drop = vec![];
            for tag in ["Event", "Action"] {
                let (i, node) = children(trigger)
                    .enumerate()
                    .find(|(_, n)| n.has_tag_name(tag))
                    .ok_or("Missing delay reference")?;
                retired.entry(*at).or_default().insert(node.id());
                drop.push(i);
            }
            tx.change(&[*at, pos], drop, None, String::new())?;
        }
        for (at, removed) in retired {
            let stale = stale_after(nodes[at], &removed);
            let drop = children(nodes[at])
                .enumerate()
                .filter_map(|(i, n)| stale.contains(&n.id()).then_some(i))
                .collect();
            tx.change(&[at], drop, None, String::new())?;
        }
        for (index, id, invoke) in &plan.bindings {
            let pos = *self
                .actions
                .get(*index)
                .ok_or("Unknown action definition")?;
            let drop = children(nodes[pos])
                .enumerate()
                .filter_map(|(i, n)| n.has_tag_name("FunctionCall").then_some(i))
                .collect();
            tx.change(
                &[pos],
                drop,
                None,
                format!(r#"<FunctionCall Type="FunctionCall" Id="{id}" />"#),
            )?;
            tx.append(
                &[],
                &format!(
                    r#"<Element Type="FunctionCall" Id="{id}">{}</Element>"#,
                    script(invoke)
                ),
            );
        }
        Ok(tx)
    }
}

pub fn compile(
    ast: &mut Analysis<'_>,
    input: Inputs<'_>,
    xml: &str,
    source: String,
) -> Result<(String, Transaction, Vec<Worker>, Owners), Failure> {
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let root = doc.root_element();
    let names = ums_galaxy::frames::handlers::names(&source).map_err(Failure::InvalidPlan)?;
    let (editor, addresses, owners) = project(root, names).map_err(Failure::InvalidPlan)?;
    let plan = editor.plan(ast, input, source, owners.first_free())?;
    let tx = addresses.edits(root, &plan).map_err(Failure::InvalidPlan)?;
    Ok((plan.source, tx, plan.workers, owners))
}

#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<TriggerData>
        <Root><Item Type="FunctionDef" Id="F"/></Root>
        <Element Type="FunctionDef" Id="F"><FlagAction/><FunctionCall Type="FunctionCall" Id="X"/></Element>
        <Library Id="A55E0401"><Root/></Library>
        <!-- library IDs are local -->
        <Library Id="L">
          <Root><Item Type="Category" Id="C"/></Root>
          <Element Type="Category" Id="C"><Item Type="Trigger" Id="T"/></Element>
          <Element Type="Trigger" Id="T"><Event Type="FunctionCall" Id="E"/>
            <Action Type="FunctionCall" Library="L" Id="X"/>
            <Action Type="FunctionCall" Id="A"/></Element>
          <Element Type="Trigger" Id="U"><Action Type="FunctionCall" Id="X"/></Element>
          <Element Type="FunctionCall" Id="E"><FunctionDef Library="Ntve" Id="00000120"/></Element>
          <Element Type="FunctionCall" Id="X"><FunctionDef Library="Ntve" Id="00000242"/>
            <Parameter Type="Param" Id="P"/></Element>
          <Element Type="Param" Id="P"><Value>2</Value></Element>
          <Element Type="FunctionCall" Id="A"/>
        </Library>
    </TriggerData>"#;

    #[test]
    fn only_detached_and_unshared_wait_definitions_are_retired() {
        for shared in [true, false] {
            let xml = if shared {
                XML.to_owned()
            } else {
                XML.replace(r#"<Action Type="FunctionCall" Id="X"/>"#, "")
            };
            let doc = Document::parse(&xml).unwrap();
            let root = doc.root_element();
            let (editor, addresses, _) = project(root, vec![]).unwrap();
            assert_eq!(editor.libraries.len(), 1);
            let lib = &editor.libraries[0];
            let trigger = &lib.triggers[0];
            assert!(lib.calls.delayed(&trigger.2, &trigger.3));
            let plan = Plan {
                detached: vec![(0, 0)],
                bindings: vec![(0, "UID".into(), "if (a < b) { f(); }".into())],
                ..Default::default()
            };
            let result = addresses.edits(root, &plan).unwrap().apply(&xml).unwrap();
            assert!(!result.contains(r#"Id="E""#));
            assert_eq!(result.contains(r#"Id="X""#), shared);
            assert_eq!(result.contains(r#"Id="P""#), shared);
            assert!(result.contains(r#"Id="A""#));
            assert_eq!(result.matches(r#"Id="UID""#).count(), 2);
            assert!(result.contains("a &lt; b"));
            assert!(result.contains("<!-- library IDs are local -->"));
        }
    }

    #[test]
    fn foreign_wait_does_not_match_local_call() {
        let xml = XML.replace(r#"Library="L""#, r#"Library="Other""#);
        let doc = Document::parse(&xml).unwrap();
        let (editor, _, _) = project(doc.root_element(), vec![]).unwrap();
        let lib = &editor.libraries[0];
        let trigger = &lib.triggers[0];
        assert!(!lib.calls.delayed(&trigger.2, &trigger.3));
    }
}
