//! Cross-check emitted worker dispatches in the two components read from a
//! packed map. Author IDs are unrestricted. A prefix alone proves nothing.
use super::{bindings, walk, Item};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use ums_galaxy::frames::gui::Dispatch;
use ums_galaxy::{calls::Syntax, effects::Effects, frames::MAX_OWNERS};

fn identity(n: Node<'_, '_>) -> Item {
    (
        n.attribute("Type").unwrap_or_default().into(),
        n.attribute("Id").unwrap_or_default().into(),
    )
}

fn active(n: Node<'_, '_>) -> bool {
    !n.children().any(|c| c.has_tag_name("Disabled"))
}

fn run(name: &str) -> Option<u32> {
    let s = name.strip_prefix("UMSW_Run")?;
    let owner = s.parse().ok()?;
    ((1..=MAX_OWNERS).contains(&owner) && owner.to_string() == s).then_some(owner)
}

fn verify_call(
    owner: u32,
    parent: Node<'_, '_>,
    definitions: &HashMap<&str, Vec<Node<'_, '_>>>,
    body: &[ums_galaxy::Token<'_>],
) -> Result<(), String> {
    let kind = if parent.attribute("Type") == Some("Trigger") {
        Dispatch::Trigger
    } else {
        Dispatch::Action
    };
    let id = kind.id(owner);
    let fail = |reason: &str| format!("Worker {owner}, editor call {id}: {reason}");
    let tag = match kind {
        Dispatch::Trigger => "Action",
        Dispatch::Action => "FunctionCall",
    };
    let mut refs = parent.children().filter(|n| n.has_tag_name(tag));
    let r = refs.next().ok_or_else(|| fail("missing reference"))?;
    if refs.next().is_some()
        || r.attribute("Id") != Some(&id)
        || r.attribute("Type") != Some("FunctionCall")
        || !r.attribute("Library").unwrap_or_default().is_empty()
    {
        return Err(fail("ambiguous or misdirected reference"));
    }
    let Some([node]) = definitions.get(id.as_str()).map(Vec::as_slice) else {
        return Err(fail("missing or duplicate declaration"));
    };
    let mut f = node.children().filter(|n| n.has_tag_name("FunctionDef"));
    let custom = f.next().is_some_and(|n| {
        n.attribute("Library") == Some("Ntve")
            && n.attribute("Id") == Some("00000123")
            && n.attribute("Type") == Some("FunctionDef")
    });
    if !custom || f.next().is_some() || !active(*node) {
        return Err(fail("expected enabled custom script"));
    }
    let mut fragments = node.children().filter(|n| n.has_tag_name("ScriptCode"));
    let script = fragments
        .next()
        .and_then(|n| n.text())
        .ok_or_else(|| fail("missing call text"))?;
    let xml = Syntax::parse(script).map_err(|e| fail(&e))?;
    let calls = xml
        .calls("UMSW_Run")
        .filter(|c| run(c.name).is_some())
        .collect::<Vec<_>>();
    if fragments.next().is_some()
        || calls.len() != 1
        || run(calls[0].name) != Some(owner)
        || xml.items.get(calls[0].after).map(|t| t.text) != Some(";")
        || calls[0].after + 1 != xml.items.len()
    {
        return Err(fail("unexpected worker invocation"));
    }
    // Compare the entire generated tail. A bare call must not match when
    // the editor copy has lost the preceding argument captures.
    let wrapper;
    let expected = if tag == "Action" {
        wrapper = ums_galaxy::frames::entry::action(script);
        Syntax::parse(&wrapper).map_err(|e| fail(&e))?
    } else {
        xml
    };
    let start = if tag == "Action" {
        body.len().saturating_sub(expected.items.len())
    } else {
        0
    };
    if !body[start..]
        .iter()
        .map(|t| t.text)
        .eq(expected.items.iter().map(|t| t.text))
    {
        return Err(fail("Galaxy invocation differs from editor"));
    }
    Ok(())
}

fn implementation<'a, 's>(
    syntax: &'a Syntax<'s>,
    f: &ums_galaxy::effects::Function,
) -> impl Iterator<Item = &'s str> + 'a {
    let ts = &syntax.items;
    ts[ts.partition_point(|t| t.start < f.start)..ts.partition_point(|t| t.start <= f.body.1)]
        .iter()
        .map(|t| t.text)
}

/// The generated custom script holds workers even on source-only maps.
/// Checking just the trigger actions would give those maps an empty audit.
fn verify_runtime(
    root: Node<'_, '_>,
    tree: Node<'_, '_>,
    syntax: &Syntax<'_>,
    functions: &[ums_galaxy::effects::Function],
) -> Result<usize, String> {
    let generated = |n: &Node<'_, '_>| {
        n.attribute("Type") == Some("CustomScript") && n.attribute("Id") == Some("AB170000")
    };
    let mut defs = root
        .children()
        .filter(|n| n.has_tag_name("Element"))
        .filter(generated);
    let count = tree
        .children()
        .filter(|n| n.has_tag_name("Item"))
        .filter(generated)
        .count();
    let node = defs.next().ok_or("Missing UMS editor runtime")?;
    if defs.next().is_some() || !active(node) || !active(tree) || count != 1 {
        return Err("Missing, disabled or duplicate UMS editor runtime binding".into());
    }
    let mut scripts = node.children().filter(|n| n.has_tag_name("ScriptCode"));
    let code = scripts
        .next()
        .and_then(|n| n.text())
        .ok_or("Missing UMS editor runtime source")?;
    if scripts.next().is_some() {
        return Err("Duplicate UMS editor runtime source".into());
    }
    let editor = Syntax::parse(code)?;
    let mut entries = HashMap::new();
    for f in Effects::catalog().fragments(&editor)? {
        if let Some(owner) = run(&f.name) {
            if entries.insert(owner, f).is_some() {
                return Err(format!(
                    "Duplicate editor implementation for UMSW_Run{owner}"
                ));
            }
        }
    }
    let workers = entries.len();
    for f in functions {
        let Some(id) = run(&f.name) else { continue };
        let candidate = entries
            .remove(&id)
            .ok_or_else(|| format!("Missing editor implementation for {}", f.name))?;
        if !implementation(syntax, f).eq(implementation(&editor, &candidate)) {
            return Err(format!(
                "Worker {} differs between MapScript.galaxy line {} and the editor runtime line {}",
                f.name, f.line, candidate.line
            ));
        }
    }
    if let Some(id) = entries.keys().min() {
        return Err(format!("Missing Galaxy implementation for UMSW_Run{id}"));
    }
    Ok(workers)
}

/// Check the author-owned dispatch sites in the map root. Library startup and
/// generated recursive entries dispatch through a different path.
pub fn verify(source: &str, xml: &str) -> Result<(usize, usize), String> {
    let doc = Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let mut calls: HashMap<&str, Vec<Node<'_, '_>>> = HashMap::new();
    let mut nodes = vec![];
    let mut definitions = vec![];
    for n in root.children().filter(|n| n.has_tag_name("Element")) {
        match n.attribute("Type") {
            Some("FunctionCall") => calls
                .entry(n.attribute("Id").unwrap_or_default())
                .or_default()
                .push(n),
            Some("Trigger" | "FunctionDef" | "Category") => {
                let name = n
                    .children()
                    .find(|c| c.has_tag_name("Identifier"))
                    .and_then(|c| c.text())
                    .unwrap_or_default();
                let items = n
                    .children()
                    .filter(|c| c.has_tag_name("Item"))
                    .map(identity)
                    .collect();
                definitions.push((identity(n), active(n), name.to_owned(), items));
                nodes.push(n);
            }
            _ => {}
        }
    }
    let tree = root
        .children()
        .find(|n| n.has_tag_name("Root"))
        .ok_or("Missing editor root")?;
    let items = tree
        .children()
        .filter(|c| c.has_tag_name("Item"))
        .map(identity)
        .collect::<Vec<_>>();
    let order = walk(&items, active(tree), &definitions, &HashSet::new())?;
    let syntax = Syntax::parse(source)?;
    let names = ums_galaxy::frames::handlers::map_names(&syntax);
    let ordinals = names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.as_str(), i as u32 + 1))
        .collect::<HashMap<_, _>>();
    let triggers = bindings(&order.triggers, &definitions, &names, "")
        .into_iter()
        .collect::<HashMap<_, _>>();
    let functions = Effects::catalog().fragments(&syntax)?;
    let mut compiled = HashSet::new();
    let mut linked = HashSet::new();
    let mut action = 0;
    for f in &functions {
        if let Some(id) = run(&f.name) {
            if !compiled.insert(id) {
                return Err(format!("Duplicate UMSW_Run{id} implementation"));
            }
        }
        let parent = if f.name.starts_with("gf_") {
            let index = order.actions.get(action);
            action += 1;
            index
        } else if f.name.starts_with("gt_") {
            f.name
                .strip_suffix("_Func")
                .and_then(|name| triggers.get(name))
        } else {
            continue;
        };
        let mut dispatches = f.calls.iter().filter_map(|(name, _)| run(name));
        let Some(id) = dispatches.next() else {
            continue;
        };
        let Some(&index) = parent else {
            return Err(format!("Missing editor parent for {}", f.name));
        };
        if dispatches.next().is_some() || !linked.insert(id) {
            return Err(format!("Duplicate dispatch for UMSW_Run{id}"));
        }
        if let Some(name) = f
            .name
            .strip_suffix("_Func")
            .filter(|n| n.starts_with("gt_"))
        {
            if ordinals.get(name) != Some(&id) {
                return Err(format!("Wrong worker owner for {name}"));
            }
        }
        let ts = &syntax.items;
        let body = &ts[ts.partition_point(|t| t.start < f.body.0)
            ..ts.partition_point(|t| t.start < f.body.1)];
        verify_call(id, nodes[index], &calls, body)?;
    }
    if let Some(id) = linked.difference(&compiled).min() {
        return Err(format!("Missing UMSW_Run{id} implementation"));
    }
    // A surviving XML call with no matching Galaxy dispatch is also broken.
    // Parse only plausible generated IDs and require an actual call to the
    // corresponding worker. An author's unrelated custom script is harmless.
    for (id, defs) in &calls {
        let Some(owner) = Dispatch::owner(id) else {
            continue;
        };
        if linked.contains(&owner) {
            continue;
        }
        for node in defs {
            for script in node
                .children()
                .filter(|n| n.has_tag_name("ScriptCode"))
                .filter_map(|n| n.text())
            {
                if script.contains("UMSW_Run")
                    && Syntax::parse(script)?
                        .calls("UMSW_Run")
                        .any(|c| run(c.name) == Some(owner))
                {
                    return Err(format!("Missing Galaxy dispatch for editor call {id}"));
                }
            }
        }
    }
    Ok((
        linked.len(),
        verify_runtime(root, tree, &syntax, &functions)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CODE: &str = r#"
trigger gt_A;
bool UMSW_Run1(){ return true; }
bool gt_A_Func(bool testConds,bool runActions){
    if (!runActions){return true;}
    uwEntry1=x; UMSW_Run1();
    return true;
}"#;
    const XML: &str = r#"<TriggerData>
        <Root><Item Type="Trigger" Id="A"/><Item Type="CustomScript" Id="AB170000"/></Root>
        <Element Type="CustomScript" Id="AB170000"><ScriptCode>
            bool UMSW_Run1(){ /* editor formatting */ return true;}
        </ScriptCode></Element>
        <Element Type="Trigger" Id="A">
            <Identifier>A</Identifier><Action Type="FunctionCall" Id="AB180001"/>
        </Element>
        <Element Type="FunctionCall" Id="AB180001">
            <FunctionDef Type="FunctionDef" Library="Ntve" Id="00000123"/>
            <ScriptCode>uwEntry1 = x; UMSW_Run1();</ScriptCode>
        </Element>
        <Element Type="FunctionCall" Id="AB180002"><ScriptCode>Other();</ScriptCode></Element>
        </TriggerData>"#;
    #[test]
    fn compares_executable_tokens_and_reference_ownership() {
        assert_eq!(verify(CODE, XML).unwrap(), (1, 1));
        for bad in [
            XML.replace(" = x", " = y"),
            XML.replace("uwEntry1 = x;", ""),
            XML.replace("return true", "return false"),
            XML.replacen("AB170000", "D00D0000", 1),
            XML.replace("UMSW_Run1", "UMSW_Run2"),
            XML.replacen("AB180001", "AB180002", 1),
            XML.replace("AB180002", "AB180001"),
            XML.replace("00000123", "00000124"),
            XML.replace("Library=\"Ntve\"", "Library=\"X\""),
        ] {
            assert!(verify(CODE, &bad).is_err());
        }
        assert!(verify(&CODE.replace("bool UMSW_Run1", "bool Other"), XML).is_err());
        assert!(verify(&CODE.replace("uwEntry1=x; UMSW_Run1();", "Other();"), XML).is_err());
        assert!(verify(
            &CODE.replace("uwEntry1=x; UMSW_Run1();", "UMSW_Run1();"),
            XML
        )
        .is_err());
    }
}
