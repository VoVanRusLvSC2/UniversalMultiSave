//! Match the editor startup action to the executable Galaxy call.
//! The same hexadecimal ID can belong to a parameter, a call and a library
//! definition. Only direct, map-local references identify our startup.
use super::transaction::{children, Transaction};
use crate::startup::{bank_plan, preloads};
use roxmltree::{Document, Node};
use std::collections::{BTreeSet, HashMap, HashSet};
use ums_galaxy::linker::load_site;

pub struct Prepared {
    pub trigger: usize,
    pub action: usize,
    /// Ordinal after inserting the optional preload immediately before load.
    pub installed_action: usize,
    pub map_id: String,
    pub review: String,
    pub changes: Transaction,
}

type Index<'a, 's> = HashMap<&'a str, Vec<Node<'a, 's>>>;

fn local_id<'a>(n: Node<'a, '_>, kind: &str) -> Option<&'a str> {
    if n.attribute("Library").is_some_and(|s| !s.is_empty())
        || n.attribute("Type").is_some_and(|s| s != kind)
    {
        return None;
    }
    n.attribute("Id").filter(|s| !s.is_empty())
}
fn calls(n: Node<'_, '_>, library: &str, id: &str) -> bool {
    children(n).any(|f| {
        f.has_tag_name("FunctionDef")
            && f.attribute("Library") == Some(library)
            && f.attribute("Id") == Some(id)
    })
}
fn literal<'a>(params: &Index<'a, '_>, reference: Node<'_, '_>) -> Option<&'a str> {
    let [param] = params.get(local_id(reference, "Param")?)?.as_slice() else {
        return None;
    };
    let mut values = children(*param).filter(|n| n.has_tag_name("Value"));
    let value = values.next()?.text()?;
    values.next().is_none().then_some(value)
}

fn existing(
    trigger: Node<'_, '_>,
    functions: &Index<'_, '_>,
    params: &Index<'_, '_>,
    names: &[String],
    slots: &[u8],
) -> Result<bool, String> {
    let mut found = HashSet::new();
    let incomplete = "Remove partial or duplicate map bank preloads before generating the copy.";
    for action in children(trigger).filter(|n| n.has_tag_name("Action")) {
        let Some(candidates) = local_id(action, "FunctionCall").and_then(|id| functions.get(id))
        else {
            continue;
        };
        for &call in candidates.iter().filter(|n| calls(**n, "Ntve", "7D278C76")) {
            let mut args = children(call).filter(|n| n.has_tag_name("Parameter"));
            let Some(name) = args.next().and_then(|n| literal(params, n)) else {
                continue;
            };
            if !names.iter().any(|s| s == name) {
                continue;
            }
            let slot = args
                .next()
                .and_then(|n| literal(params, n))
                .and_then(|s| s.parse::<u8>().ok())
                .ok_or(incomplete)?;
            if candidates.len() != 1
                || args.next().is_some()
                || !slots.contains(&slot)
                || !found.insert((name, slot))
            {
                return Err(incomplete.into());
            }
        }
    }
    if found.is_empty() {
        return Ok(false);
    }
    if found.len() != names.len() * slots.len() {
        return Err(incomplete.into());
    }
    Ok(true)
}

pub fn prepare(xml: &str, source: &str, slots: &[u8]) -> Result<Prepared, String> {
    let site = load_site(source, None)?;
    plan(xml, site.id, slots)
}

/// Positions refer to the unmodified element list. The standalone compiler
/// applies the transaction directly. Hosts may instead retain element handles.
pub fn plan(xml: &str, id: &str, slots: &[u8]) -> Result<Prepared, String> {
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let mut functions = Index::new();
    let mut params = Index::new();
    let mut used = BTreeSet::new();
    let mut tree = None;
    let mut loads = HashSet::new();
    for (i, node) in children(root).enumerate() {
        if node.has_tag_name("Root") && tree.replace((i, node)).is_some() {
            return Err("Ambiguous GUI Root.".into());
        }
        if !node.has_tag_name("Element") {
            continue;
        }
        let Some(key) = node.attribute("Id") else {
            continue;
        };
        used.insert(key.to_ascii_uppercase());
        match node.attribute("Type") {
            Some("Param") => params.entry(key).or_default().push(node),
            Some("FunctionCall") => {
                functions.entry(key).or_default().push(node);
                if calls(node, "A55E0401", "40E86460") {
                    loads.insert(key);
                }
            }
            _ => {}
        }
    }
    let (tree_index, tree) = tree.ok_or("Missing GUI Root.")?;
    if root
        .descendants()
        .any(|n| matches!(n.attribute("Id"), Some("AB170000" | "AB170001")))
    {
        return Err("Adapter already present or ID collision.".into());
    }
    let missing =
        "Expected one direct GUI load_UMS action in a map trigger. Save and export again.";
    let mut selected = None;
    for (i, trigger) in children(root)
        .enumerate()
        .filter(|(_, n)| n.has_tag_name("Element") && n.attribute("Type") == Some("Trigger"))
    {
        for (j, a) in children(trigger)
            .enumerate()
            .filter(|(_, n)| n.has_tag_name("Action"))
        {
            let Some(key) = local_id(a, "FunctionCall").filter(|s| loads.contains(s)) else {
                continue;
            };
            if selected.replace((i, j, trigger, key)).is_some() {
                return Err(missing.into());
            }
        }
    }
    let (trigger, action, node, key) = selected.ok_or(missing)?;
    let [call] = functions[key].as_slice() else {
        return Err("Ambiguous GUI startup call ID.".into());
    };
    if children(*call)
        .filter(|n| n.has_tag_name("FunctionDef"))
        .count()
        != 1
        || children(*call)
            .find(|n| n.has_tag_name("Parameter"))
            .and_then(|n| literal(&params, n))
            != Some(id)
    {
        return Err(
            "GUI map ID differs from MapScript. Save the original in the editor again.".into(),
        );
    }
    let (names, review) = bank_plan(id, slots).map_err(|e| e.to_string())?;
    let mut changes = Transaction::default();
    let insert = !existing(node, &functions, &params, &names, slots)?;
    if insert {
        let helper = preloads(id, slots, &used).map_err(|e| e.to_string())?;
        let first = children(tree).next().map(|_| 0);
        changes.change(
            &[tree_index],
            vec![],
            first,
            r#"<Item Type="FunctionDef" Id="AB220000" />"#.into(),
        )?;
        changes.append(&[], &helper.elements);
        changes.change(&[trigger], vec![], Some(action), helper.action)?;
    }
    Ok(Prepared {
        trigger,
        action,
        installed_action: action + usize::from(insert),
        map_id: id.into(),
        review,
        changes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const CODE: &str = r#"void Start(){libA55E0401_gf_LoadUMS("Case_0","test",1);}"#;
    fn tree(before: &str, more: &str) -> String {
        let body = crate::startup::start_actions("Case_0", "test", before);
        format!(r#"<TriggerData><!-- root --><Root/>{body}{more}</TriggerData>"#)
    }
    #[test]
    fn native_preloads_preserve_library_scope_and_editor_metadata() {
        let xml = tree(
            r#"<Action Type="FunctionCall" Library="Other" Id="AB260002" />"#,
            r#"<Library Id="Other"><Element Type="Param" Id="AB260003"><Value>other</Value></Element></Library>
            <Element Type="FunctionCall" Id="AB260003"/>"#,
        );
        let prepared = prepare(&xml, CODE, &[1, 3]).unwrap();
        assert_eq!(prepared.map_id, "Case_0");
        assert!(prepared.review.contains("HumanSlots\t1,3\t"));
        let output = prepared.changes.apply(&xml).unwrap();
        assert!(output.contains("<!-- root -->"));
        assert!(output.contains("<Value>other</Value>"));
        assert_eq!(output.matches("7D278C76").count(), 128);
        let doc = Document::parse(&output).unwrap();
        let trigger = children(doc.root_element()).nth(prepared.trigger).unwrap();
        let actions = children(trigger)
            .filter(|n| n.has_tag_name("Action"))
            .collect::<Vec<_>>();
        assert_eq!(actions.len(), 3);
        assert_eq!(actions[0].attribute("Library"), Some("Other"));
        assert_eq!(actions[2].attribute("Id"), Some("AB260002"));
    }
    #[test]
    fn literal_set_is_all_or_nothing() {
        let p = preloads("Case_0", &[2], &BTreeSet::new()).unwrap();
        let input = format!("<Elements>{}</Elements>", p.elements);
        let doc = Document::parse(&input).unwrap();
        let mut actions = String::new();
        let mut calls = String::new();
        for n in children(doc.root_element()) {
            if n.attribute("Type") == Some("FunctionDef") {
                for edge in children(n).filter(|e| e.has_tag_name("FunctionCall")) {
                    actions += &format!(
                        r#"<Action Type="FunctionCall" Id="{}"/>"#,
                        edge.attribute("Id").unwrap()
                    );
                }
            } else if !calls_helper(n) {
                calls += &doc.input_text()[n.range()];
            }
        }
        let xml = tree(&actions, &calls);
        assert!(prepare(&xml, CODE, &[2])
            .unwrap()
            .changes
            .patches()
            .is_empty());
        assert!(prepare(&xml, CODE, &[2, 3]).is_err());
        let duplicate = tree(&actions.repeat(2), &calls);
        assert!(prepare(&duplicate, CODE, &[2]).is_err());
    }
    fn calls_helper(n: Node<'_, '_>) -> bool {
        children(n).any(|e| e.has_tag_name("FunctionDef") && e.attribute("Id") == Some("AB220000"))
    }
    #[test]
    fn ambiguous_load_and_foreign_parameters_are_rejected() {
        let xml = tree("", "");
        for bad in [
            tree(
                "",
                r#"<Element Type="Param" Id="AB260003"><Value>Case_0</Value></Element>"#,
            ),
            tree("", r#"<Element Type="FunctionCall" Id="AB260002"/>"#),
            xml.replace("Case_0", "Another"),
            xml.replace("<Parameter Type=", r#"<Parameter Library="Other" Type="#),
            tree(r#"<Action Type="FunctionCall" Id="AB260002"/>"#, ""),
        ] {
            assert!(prepare(&bad, CODE, &[1]).is_err());
        }
    }
}
