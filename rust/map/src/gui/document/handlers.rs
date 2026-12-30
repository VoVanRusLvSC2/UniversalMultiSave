//! Bind dispatch edits and fallback guards to original element ordinals.
//! A shared wait stays untouched even if another worker replaces its owner.
use super::{
    children,
    extras::{call_rows, owned},
    identity, script, script_code, Scope, Transaction,
};
use crate::gui::{bindings, guards::Guards, walk};
use roxmltree::Document;
use std::collections::{HashMap, HashSet};

/// Keep the original map trigger identity even when a later transaction
/// inserts or removes XML siblings. The numeric position alone is unstable.
#[derive(Debug, PartialEq)]
pub struct Owners {
    pub names: Vec<String>,
    ordered: Vec<(String, String)>,
}

impl Owners {
    pub(super) fn from_order(
        names: Vec<String>,
        indices: &[usize],
        definitions: &[crate::gui::Definition],
    ) -> Result<Self, String> {
        if indices.len() != names.len() || names.iter().collect::<HashSet<_>>().len() != names.len()
        {
            return Err(
                "GUI order differs from generated trigger declarations. Re-export a clean map."
                    .into(),
            );
        }
        let limit = ums_galaxy::frames::MAX_OWNERS;
        if names.len() > limit as usize {
            return Err(format!("Expanded supports {limit} map triggers."));
        }
        let ordered = indices
            .iter()
            .map(|&i| {
                let ((_, id), _, identifier, _) = &definitions[i];
                (id.clone(), format!("gt_{identifier}"))
            })
            .collect();
        Ok(Self { names, ordered })
    }

    pub fn identifiers(&self) -> HashSet<String> {
        self.ordered.iter().map(|(_, key)| key.clone()).collect()
    }
    pub fn first_free(&self) -> u32 {
        self.names.len() as u32 + 1
    }
}

struct Target {
    position: usize,
    actions: Vec<usize>,
    roots: Vec<String>,
}

pub struct Handlers {
    targets: HashMap<String, Target>,
    guards: Guards,
    calls: Vec<(usize, Vec<usize>, String)>,
    used: HashSet<String>,
    edits: Transaction,
}

impl Handlers {
    pub fn new(xml: &str, names: &[String], single: Option<usize>) -> Result<Self, String> {
        Self::project(xml, names, single, None)
    }

    pub fn checked(xml: &str, owners: &Owners) -> Result<Self, String> {
        Self::project(xml, &owners.names, None, Some(owners))
    }

    fn project(
        xml: &str,
        names: &[String],
        single: Option<usize>,
        expected: Option<&Owners>,
    ) -> Result<Self, String> {
        let doc = Document::parse(xml).map_err(|e| e.to_string())?;
        let root = doc.root_element();
        let scope = Scope::new(root);
        let id = identity(root).1;
        let local = |n: &roxmltree::Node<'_, '_>| {
            n.attribute("Type") == Some("FunctionCall") && owned(*n, &id)
        };
        let uses = scope
            .nodes
            .iter()
            .filter(|n| n.has_tag_name("Element"))
            .flat_map(|n| n.descendants().skip(1))
            .filter(local)
            .map(|n| identity(n).1)
            .collect();
        let guards = Guards::new(call_rows(&scope, &id), uses);
        let positions = if let Some(index) = single {
            vec![(String::new(), index)]
        } else {
            let tree = &scope.tree;
            let order = walk(&tree.0, tree.1, &tree.2, &HashSet::new())?;
            let actual = Owners::from_order(names.to_vec(), &order.triggers, &tree.2)?;
            if expected.is_some_and(|prior| prior != &actual) {
                return Err("Map trigger identity changed during editor compilation".into());
            }
            bindings(&order.triggers, &tree.2, names, "")
                .into_iter()
                .map(|(name, i)| (name, scope.definitions[i]))
                .collect()
        };
        let mut targets = HashMap::new();
        for (name, position) in positions {
            let node = *scope.nodes.get(position).ok_or("Missing GUI trigger")?;
            let actions = children(node)
                .enumerate()
                .filter_map(|(i, n)| n.has_tag_name("Action").then_some(i))
                .collect();
            let roots = children(node)
                .filter(local)
                .map(|n| identity(n).1)
                .collect();
            targets.insert(
                name,
                Target {
                    position,
                    actions,
                    roots,
                },
            );
        }
        let calls = scope
            .calls
            .iter()
            .map(|&i| {
                let node = scope.nodes[i];
                let branch = children(node)
                    .find(|n| n.has_tag_name("SubFunctionType"))
                    .map(|n| xml[n.range()].to_owned())
                    .unwrap_or_default();
                (i, (0..children(node).count()).collect(), branch)
            })
            .collect();
        Ok(Self {
            targets,
            guards,
            calls,
            used: scope.used,
            edits: Transaction::default(),
        })
    }

    pub fn guard(&mut self, name: &str, body: &str) -> Result<(String, usize), String> {
        let target = self.targets.get(name).ok_or("Unknown trigger guard")?;
        let (body, edits) = self.guards.apply(&target.roots, body)?;
        let count = edits.len();
        for (index, statement) in edits {
            let (pos, drop, branch) = &self.calls[index];
            self.edits.change(
                &[*pos],
                drop.clone(),
                None,
                format!(
                    r#"<FunctionDef Type="FunctionDef" Library="Ntve" Id="00000123" />{branch}{}"#,
                    script_code(&statement)
                ),
            )?;
        }
        Ok((body, count))
    }

    pub fn publish(&mut self, name: &str, uid: &str, invoke: &str) -> Result<(), String> {
        let target = self.targets.get(name).ok_or("Unknown trigger dispatch")?;
        if uid.len() != 8
            || !uid.bytes().all(|c| c.is_ascii_hexdigit())
            || !self.used.insert(uid.to_owned())
        {
            return Err("Wait action ID collision.".into());
        }
        self.edits.change(
            &[target.position],
            target.actions.clone(),
            None,
            format!(r#"<Action Type="FunctionCall" Id="{uid}" />"#),
        )?;
        self.edits.append(
            &[],
            &format!(
                r#"<Element Type="FunctionCall" Id="{uid}">{}</Element>"#,
                script(invoke)
            ),
        );
        Ok(())
    }

    pub fn finish(&mut self) -> Transaction {
        std::mem::take(&mut self.edits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<TriggerData>
        <Root><Item Type="Trigger" Id="A"/><Item Type="Trigger" Id="B"/></Root>
        <Element Type="Trigger" Id="A"><Identifier>First</Identifier>
          <Condition Type="FunctionCall" Id="C"/>
          <Action Type="FunctionCall" Id="WA"/></Element>
        <Element Type="Trigger" Id="B"><Identifier>Second</Identifier>
          <Action Type="FunctionCall" Id="WB"/></Element>
        <Element Type="FunctionCall" Id="WA"><FunctionDef Library="Ntve" Id="00000242"/>
          <SubFunctionType Type="Preset" Id="branch"/></Element>
        <Element Type="FunctionCall" Id="WB"/>
    </TriggerData>"#;

    #[test]
    fn editor_ownership_survives_sibling_edits_but_rejects_replaced_triggers() {
        let doc = Document::parse(XML).unwrap();
        let tree = Scope::new(doc.root_element()).tree;
        let order = walk(&tree.0, tree.1, &tree.2, &HashSet::new()).unwrap();
        let names = vec!["gt_Second".into(), "gt_First".into()];
        let owners = Owners::from_order(names, &order.triggers, &tree.2).unwrap();
        assert_eq!(owners.first_free(), 3);
        assert!(owners.identifiers().contains("gt_First"));
        let added = XML.replace("<Root>", "<Metadata/><Root>");
        assert!(Handlers::checked(&added, &owners).is_ok());
        let replaced = XML.replace(r#"Id="A""#, r#"Id="C""#);
        assert!(Handlers::checked(&replaced, &owners).is_err());
        assert!(Handlers::checked(&XML.replace("First", "Other"), &owners).is_err());
        assert!(Owners::from_order(vec!["gt_A".into(); 2], &order.triggers, &tree.2).is_err());
    }

    #[test]
    fn reversed_handlers_keep_their_own_branch_and_dispatch() {
        let xml = XML.replace(r#"Type="FunctionCall" Id="C""#, r#"Type="Param" Id="C""#);
        let mut handlers =
            Handlers::new(&xml, &["gt_Second".into(), "gt_First".into()], None).unwrap();
        handlers
            .publish("gt_Second", "A1234567", "Next();")
            .unwrap();
        let (_, n) = handlers
            .guard("gt_First", "Wait(4.0, c_timeGame);")
            .unwrap();
        assert_eq!(n, 1);
        let result = handlers.finish().apply(&xml).unwrap();
        let doc = Document::parse(&result).unwrap();
        let nodes: Vec<_> = children(doc.root_element()).collect();
        assert!(children(nodes[1]).any(|n| n.has_tag_name("Condition")));
        assert!(children(nodes[1]).any(|n| n.attribute("Id") == Some("WA")));
        assert!(children(nodes[2]).any(|n| n.attribute("Id") == Some("A1234567")));
        assert!(children(nodes[3]).any(|n| n.attribute("Id") == Some("branch")));
        assert!(nodes[3]
            .descendants()
            .any(|n| n.text().is_some_and(|s| s.contains("UMSW_Guard"))));
    }

    #[test]
    fn duplicate_dispatch_ids_and_unmatched_triggers_fail() {
        assert!(Handlers::new(XML, &["gt_Second".into()], None).is_err());
        let mut plan = Handlers::new(XML, &["gt_First".into(), "gt_Second".into()], None).unwrap();
        plan.publish("gt_First", "A1234567", "First();").unwrap();
        assert!(plan.publish("gt_Second", "A1234567", "Second();").is_err());
    }
}
