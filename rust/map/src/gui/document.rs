//! Project the editable triggers for each pass from the same XML scope.
//! Library and map IDs are independent. Never follow a foreign reference
//! into a local function call just because the two identifiers coincide.
pub mod cinema;
pub mod cleanup;
pub mod clocks;
pub mod events;
pub mod export;
pub mod extras;
pub mod handlers;
pub mod menu;
pub mod oneshot;
pub mod scripts;
use super::{
    placed, presentation as edit,
    transaction::{children, Transaction},
    Definition, Item,
};
use crate::xml::escape;
use roxmltree::{Document, Node};
use std::collections::HashSet;
use ums_galaxy::{events::conditions, observers::API};
use ums_recovery::{analysis::Analysis, Failure};

pub(super) fn identity(node: Node<'_, '_>) -> Item {
    (
        node.attribute("Type").unwrap_or_default().into(),
        node.attribute("Id").unwrap_or_default().into(),
    )
}
pub(super) fn active(node: Node<'_, '_>) -> bool {
    !children(node).any(|n| n.has_tag_name("Disabled"))
}
pub(super) fn definition(node: Node<'_, '_>) -> Definition {
    let name = children(node)
        .find(|n| n.has_tag_name("Identifier"))
        .and_then(|n| n.text())
        .unwrap_or_default();
    let items = children(node)
        .filter(|n| n.has_tag_name("Item"))
        .map(identity)
        .collect();
    (identity(node), active(node), name.into(), items)
}
fn local(node: Node<'_, '_>) -> bool {
    node.attribute("Library").unwrap_or_default().is_empty()
}
fn references(nodes: impl Iterator<Item = Item>) -> Vec<Item> {
    nodes
        .filter(|(kind, id)| matches!(kind.as_str(), "FunctionCall" | "Param") && !id.is_empty())
        .collect()
}
struct Scope<'a, 's> {
    nodes: Vec<Node<'a, 's>>,
    definitions: Vec<usize>,
    calls: Vec<usize>,
    tree: edit::Tree,
    used: HashSet<String>,
}
impl<'a, 's: 'a> Scope<'a, 's> {
    fn new(parent: Node<'a, 's>) -> Self {
        let nodes: Vec<_> = children(parent).collect();
        let root = nodes.iter().find(|n| n.has_tag_name("Root")).copied();
        let mut tree = edit::Tree::default();
        if let Some(r) = root {
            tree.0 = children(r)
                .map(|n| {
                    if n.has_tag_name("Item") {
                        identity(n)
                    } else {
                        Item::default()
                    }
                })
                .collect();
            tree.1 = active(r);
        }
        let mut definitions = vec![];
        let mut calls = vec![];
        let mut used = HashSet::new();
        for (i, &n) in nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.has_tag_name("Element"))
        {
            used.insert(n.attribute("Id").unwrap_or_default().into());
            match n.attribute("Type") {
                Some("Category" | "Trigger" | "FunctionDef") if root.is_some() => {
                    definitions.push(i);
                    tree.2.push(definition(n));
                }
                Some("FunctionCall") => calls.push(i),
                _ => {}
            }
        }
        Self {
            nodes,
            definitions,
            calls,
            tree,
            used,
        }
    }
    fn actions(&self, index: usize) -> impl Iterator<Item = Node<'a, 's>> {
        children(self.nodes[self.definitions[index]]).filter(|n| n.has_tag_name("Action"))
    }
    fn pause(&mut self, library: String) -> edit::PauseInput {
        let active = (0..self.definitions.len())
            .filter(|&i| self.actions(i).next().is_some())
            .collect();
        (
            library,
            std::mem::take(&mut self.tree),
            active,
            std::mem::take(&mut self.used),
        )
    }
    fn project(&mut self) -> edit::Document {
        let mut actions = edit::Actions::new();
        for (i, &pos) in self.definitions.iter().enumerate() {
            if self.nodes[pos].attribute("Type") == Some("Trigger") {
                actions.insert(
                    i,
                    self.actions(i)
                        .map(|a| {
                            if local(a) {
                                identity(a)
                            } else {
                                Item::default()
                            }
                        })
                        .collect(),
                );
            }
        }
        let calls = self
            .calls
            .iter()
            .map(|&i| {
                let n = self.nodes[i];
                let mut native = vec![];
                let mut params = HashSet::new();
                for c in children(n) {
                    let id = c.attribute("Id").unwrap_or_default().to_owned();
                    if c.has_tag_name("FunctionDef") && c.attribute("Library") == Some("Ntve") {
                        native.push(id);
                    } else if c.has_tag_name("Parameter") {
                        params.insert(id);
                    }
                }
                (identity(n).1, native, params)
            })
            .collect();
        let references = self
            .nodes
            .iter()
            .filter(|n| n.has_tag_name("Element"))
            .flat_map(|&n| {
                children(n)
                    .filter(|c| c.has_tag_name("Action"))
                    .map(|c| identity(c).1)
            })
            .collect();
        edit::Document {
            tree: std::mem::take(&mut self.tree),
            used: std::mem::take(&mut self.used),
            actions,
            calls,
            references,
        }
    }
    fn placed(
        &self,
        roots: Vec<Vec<Item>>,
        reserved: HashSet<String>,
    ) -> Result<Vec<Vec<placed::Change>>, String> {
        if roots.iter().all(Vec::is_empty) {
            return Ok(vec![vec![]; roots.len()]);
        }
        let mut positions = vec![];
        let mut rows = vec![];
        for (i, &n) in self.nodes.iter().enumerate() {
            if !n.has_tag_name("Element")
                || !matches!(n.attribute("Type"), Some("FunctionCall" | "Param"))
            {
                continue;
            }
            let key = identity(n);
            if key.1.is_empty() {
                continue;
            }
            let mut value = None;
            let mut unit = false;
            let mut refs = vec![];
            for c in children(n) {
                if c.has_tag_name("ValueId") {
                    value = c.attribute("Id").map(str::to_owned);
                }
                if c.has_tag_name("ValueType") && c.attribute("Type") == Some("unit") {
                    unit = true;
                }
                if local(c) && matches!(c.attribute("Type"), Some("FunctionCall" | "Param")) {
                    refs.push(identity(c));
                }
            }
            positions.push(i);
            rows.push((key, if unit { value } else { None }, refs));
        }
        let mut groups = placed::groups(&rows, roots, reserved)?;
        for (pos, ..) in groups.iter_mut().flatten() {
            *pos = positions[*pos];
        }
        Ok(groups)
    }
    fn parameters(&self, tx: &mut Transaction, changes: Vec<placed::Change>) -> Result<(), String> {
        for (i, unit, call, arg) in changes {
            let mut values = vec![];
            let mut types = vec![];
            for (index, n) in children(self.nodes[i]).enumerate() {
                if n.has_tag_name("ValueId") {
                    values.push(index);
                }
                if n.has_tag_name("ValueType") {
                    types.push(index);
                }
            }
            let ([value], [kind]) = (values.as_slice(), types.as_slice()) else {
                return Err("Ambiguous placed unit parameter".into());
            };
            tx.change(
                &[i],
                vec![*value, *kind],
                None,
                format!(r#"<FunctionCall Type="FunctionCall" Id="{call}" />"#),
            )?;
            tx.append(&[],&format!(concat!(
                r#"<Element Type="FunctionCall" Id="{call}"><FunctionDef Type="FunctionDef" Library="{api}" Id="FA2B9D19" />"#,
                r#"<Parameter Type="Param" Id="{arg}" /></Element><Element Type="Param" Id="{arg}">"#,
                r#"<ParameterDef Type="ParamDef" Library="{api}" Id="B399C6E1" /><ValueType Type="int" /><Value>{unit}</Value></Element>"#),
                api=API,call=call,arg=arg,unit=unit));
        }
        Ok(())
    }
}
fn script(body: &str) -> String {
    format!(
        r#"<FunctionDef Type="FunctionDef" Library="Ntve" Id="00000123" />{}"#,
        script_code(body)
    )
}
fn script_text(body: &str) -> String {
    let mut text = String::from("\n");
    for line in body.lines() {
        text.push_str("            ");
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("        ");
    text
}
fn script_code(body: &str) -> String {
    format!("<ScriptCode>{}</ScriptCode>", escape(&script_text(body)))
}
fn action(id: &str, library: &str) -> String {
    let attr = if library.is_empty() {
        String::new()
    } else {
        format!(r#" Library="{}""#, escape(library).replace('"', "&quot;"))
    };
    format!(r#"<Action Type="FunctionCall" Id="{id}"{attr} />"#)
}
fn wrapper(id: &str, body: &str) -> String {
    format!(
        r#"<Element Type="FunctionCall" Id="{id}">{}</Element>"#,
        script(body)
    )
}

pub fn conditions(xml: &str, code: &str) -> Result<(String, usize, Transaction), String> {
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let scope = Scope::new(doc.root_element());
    let roots = references(
        scope
            .nodes
            .iter()
            .filter(|n| n.has_tag_name("Element") && n.attribute("Type") == Some("Trigger"))
            .flat_map(|&n| {
                children(n)
                    .filter(|c| c.has_tag_name("Condition") && local(*c))
                    .map(identity)
            }),
    );
    let params = scope
        .placed(vec![roots], HashSet::new())?
        .pop()
        .unwrap_or_default();
    let count = params.len();
    let mut tx = Transaction::default();
    let result = if count == 0 {
        code.into()
    } else {
        conditions::rewrite(code)?
    };
    scope.parameters(&mut tx, params)?;
    Ok((result, count, tx))
}

pub fn pause(xml: &str, code: &str, library: &str) -> Result<(String, usize, Transaction), String> {
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let mut scopes = vec![(vec![], library, Scope::new(root))];
    if library.is_empty() {
        for (index, n) in children(root)
            .enumerate()
            .filter(|(_, n)| n.has_tag_name("Library"))
        {
            if let Some(id) = n.attribute("Id").filter(|s| !s.is_empty() && *s != API) {
                if children(n).any(|c| c.has_tag_name("Root")) {
                    scopes.push((vec![index], id, Scope::new(n)));
                }
            }
        }
    }
    let inputs = scopes
        .iter_mut()
        .map(|(_, id, s)| s.pause((*id).into()))
        .collect();
    let (patched, guard, plans) = edit::pause(code, inputs)?;
    let count = plans.len();
    let mut tx = Transaction::default();
    for (i, j, id) in plans {
        let (path, lib, s) = &scopes[i];
        let index = s.definitions[j];
        let before = children(s.nodes[index])
            .position(|n| n.has_tag_name("Action"))
            .ok_or("Missing pause action")?;
        let mut target = path.clone();
        target.push(index);
        tx.change(&target, vec![], Some(before), action(&id, lib))?;
        tx.append(path, &wrapper(&id, &guard));
    }
    Ok((patched, count, tx))
}

pub fn visual(
    ast: &mut Analysis<'_>,
    xml: &str,
    code: &str,
    runtime: &str,
    options: edit::Options,
) -> Result<(edit::Output, Transaction), Failure> {
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let mut scope = Scope::new(doc.root_element());
    let mut result = edit::plan(ast, scope.project(), code, runtime, options)?;
    let roots = result
        .changes
        .iter()
        .map(|&(i, placed, ..)| {
            if placed {
                references(scope.actions(i).filter(|a| local(*a)).map(identity))
            } else {
                vec![]
            }
        })
        .collect();
    let reserved = result
        .changes
        .iter()
        .filter_map(|row| row.3.as_ref().map(|a| a.1.clone()))
        .collect();
    let parameters = scope
        .placed(roots, reserved)
        .map_err(Failure::InvalidPlan)?;
    let mut tx = Transaction::default();
    for ((i, _, leaves, addition), params) in result.changes.drain(..).zip(parameters) {
        scope
            .parameters(&mut tx, params)
            .map_err(Failure::InvalidPlan)?;
        for (call, body) in leaves {
            let pos = scope.calls[call];
            let remove = (0..children(scope.nodes[pos]).count()).collect();
            tx.change(&[pos], remove, None, script(&body))
                .map_err(Failure::InvalidPlan)?;
        }
        if let Some((replace, id, body)) = addition {
            let pos = scope.definitions[i];
            let remove = children(scope.nodes[pos])
                .enumerate()
                .filter_map(|(j, n)| (replace && n.has_tag_name("Action")).then_some(j))
                .collect();
            tx.change(&[pos], remove, None, action(&id, ""))
                .map_err(Failure::InvalidPlan)?;
            tx.append(&[], &wrapper(&id, &body));
        }
    }
    Ok((result, tx))
}

#[cfg(test)]
mod tests {
    use super::*;
    const TREE: &str = r#"<TriggerData>
<!-- 🔧 keep -->
<Element Type="Trigger" Id="T"><Condition Type="FunctionCall" Id="F"/></Element>
<Element Type="FunctionCall" Id="F"><Parameter Type="Param" Id="p"/><Parameter Type="Param" Id="foreign" Library="Other"/></Element>
<Element Type="Param" Id="p" metadata="é"><ValueType Type="unit"/><Hint>keep</Hint><ValueId Id="23"/></Element>
<Element Type="Param" Id="foreign"><ValueType Type="unit"/><ValueId Id="41"/></Element>
</TriggerData>"#;
    const CODE:&str="bool gt_Start_Func(bool testConds,bool runActions){\n if(testConds){Check(UnitFromId(23));}\n // Actions\n Use(UnitFromId(41)); return true;\n}";
    #[test]
    fn conditions_preserve_foreign_ids_and_editor_metadata() {
        let (script, count, edits) = conditions(TREE, CODE).unwrap();
        assert_eq!(count, 1);
        assert!(script.contains("Check(UMS_Placed(23))"));
        assert!(script.contains("Use(UnitFromId(41))"));
        let xml = edits.apply(TREE).unwrap();
        assert!(xml.contains("<!-- 🔧 keep -->"));
        assert!(xml.contains("metadata=\"é\"><Hint>keep</Hint><FunctionCall"));
        assert!(xml.contains("<ValueId Id=\"41\"/>"));
        assert!(xml.contains("<Value>23</Value>"));
        let (same, count, again) = conditions(&xml, &script).unwrap();
        assert_eq!(count, 0);
        assert_eq!(script, same);
        assert_eq!(again.apply(&xml).unwrap(), xml);
    }

    #[test]
    fn duplicate_local_key_fails_only_on_a_reachable_path() {
        let duplicate = |id: &str| {
            TREE.replace(
                "</TriggerData>",
                &format!("<Element Type=\"Param\" Id=\"{id}\"/></TriggerData>"),
            )
        };
        assert!(conditions(&duplicate("p"), CODE).is_err());
        assert_eq!(conditions(&duplicate("foreign"), CODE).unwrap().1, 1);
    }

    #[test]
    fn pause_inserts_before_the_original_action_in_the_correct_scope() {
        let tree = r#"<TriggerData><Library Id="Z"><Root><Item Type="Trigger" Id="1"/></Root>
<Element Type="Trigger" Id="1"><Identifier>Start</Identifier><Action Type="FunctionCall" Id="Old"/></Element>
</Library></TriggerData>"#;
        let script="trigger libZ_gt_Start;\nbool libZ_gt_Start_Func(bool testConds,bool runActions){\n // Actions\n if(!runActions){return true;}\n Use();\n return true;\n}";
        let (code, n, change) = pause(tree, script, "").unwrap();
        assert_eq!(n, 1);
        let xml = change.apply(tree).unwrap();
        assert!(xml.contains("Library=\"Z\" /><Action Type=\"FunctionCall\" Id=\"Old\"/>"));
        assert_eq!(xml.matches("UMSX_Held()").count(), 1);
        assert_eq!(code.matches("UMSX_Held()").count(), 1);
        assert_eq!(pause(&xml, &code, "").unwrap().1, 0);
    }
}
