//! Pair GUI destroy actions with a verified Galaxy lifetime rewrite.
//! Keep the input document untouched until both representations agree.
use crate::{components::invalid, xml};
use roxmltree::Node;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    io,
    ops::Range,
};
use ums_galaxy::inventory::retention::{Counts, Target};

struct Schema {
    target: Target,
    destroy: &'static str,
    visible: &'static str,
    handle: &'static str,
    players: &'static str,
    value: &'static str,
}

const ACTIONS: [Schema; 2] = [
    Schema {
        target: Target::Dialog,
        destroy: "F4B5BEE7",
        visible: "72C1FB76",
        handle: "CB9F19F9",
        players: "FF091149",
        value: "25A88BC6",
    },
    Schema {
        target: Target::Control,
        destroy: "6BA3F195",
        visible: "E37ACA0E",
        handle: "21F36F40",
        players: "0EAACCBD",
        value: "3A302059",
    },
];

pub struct Plan {
    pub xml: Option<String>,
    pub changes: Vec<(usize, String)>,
    pub append: String,
    pub libraries: Vec<String>,
    pub checks: Vec<(Target, Counts)>,
}

fn function<'a, 'b>(node: Node<'a, 'b>, id: &str) -> Option<Node<'a, 'b>> {
    node.children().find(|c| {
        c.has_tag_name("FunctionDef")
            && c.attribute("Library") == Some("Ntve")
            && c.attribute("Id") == Some(id)
    })
}

fn id_range(node: Node<'_, '_>) -> io::Result<Range<usize>> {
    node.attribute_node("Id")
        .map(|a| a.range_value())
        .ok_or_else(|| invalid("Missing GUI action identifier"))
}

fn insert(input: &str, node: Node<'_, '_>) -> io::Result<usize> {
    let part = &input[node.range()];
    part.rfind("</")
        .map(|start| start + node.range().start)
        .ok_or_else(|| invalid("Missing closing element for UI action"))
}

/// The native writer consumes Plan.xml. The editor bridge uses the same
/// changes by ordinal so existing references to the startup node survive.
pub fn paired(
    ast: &ums_recovery::analysis::Analysis<'_>,
    input: &str,
    source: &str,
) -> Result<(Plan, String), ums_recovery::Failure> {
    let plan =
        plan(input, source).map_err(|e| ums_recovery::Failure::InvalidPlan(e.to_string()))?;
    let code = ast.guard_lifetimes(source, &plan.checks, &plan.libraries)?;
    Ok((plan, code))
}

pub fn plan(input: &str, source: &str) -> io::Result<Plan> {
    let doc = xml::parse(input, "Triggers")?;
    let root = doc.root_element();
    let mut libraries = Vec::new();
    let mut elements = HashMap::new();
    let mut ordered = Vec::new();
    for node in root.children().filter(Node::is_element) {
        if node.has_tag_name("Library") {
            if let Some(id) = node.attribute("Id").filter(|id| !id.is_empty()) {
                libraries.push(id.to_owned());
            }
        } else if node.has_tag_name("Element") {
            let id = node.attribute("Id");
            if elements.insert(id, node).is_none() {
                ordered.push(id);
            }
        }
    }
    let locals: HashSet<_> = elements
        .values()
        .filter(|node| matches!(node.attribute("Type"), Some("Trigger" | "FunctionDef")))
        .flat_map(|node| {
            node.children()
                .filter(|n| n.has_tag_name("Variable") && n.attribute("Type") == Some("Variable"))
                .map(|n| n.attribute("Id"))
        })
        .collect();
    let mut checks = vec![];
    let mut edits = vec![];
    let mut append = String::new();
    let mut used = None;
    for schema in ACTIONS {
        let mut counts = Counts::default();
        for key in &ordered {
            let action = elements[key];
            let Some(call) = function(action, schema.destroy) else {
                continue;
            };
            let arg = action
                .children()
                .find(|n| n.has_tag_name("Parameter"))
                .and_then(|n| n.attribute("Id"))
                .and_then(|id| elements.get(&Some(id)))
                .ok_or_else(|| invalid("Missing GUI destroy argument"))?;
            // Local IDs have invocation lifetime. Keeping their controls
            // alive across calls would leak a fresh object on every run.
            if arg.children().any(|n| {
                n.has_tag_name("Parameter") && n.attribute("Type") == Some("ParamDef")
                    || n.has_tag_name("Variable")
                        && n.attribute("Library").unwrap_or("").is_empty()
                        && locals.contains(&n.attribute("Id"))
            }) {
                counts.local += 1;
                continue;
            }
            if schema.target == Target::Control
                && arg
                    .children()
                    .find(|n| n.has_tag_name("FunctionCall"))
                    .and_then(|n| elements.get(&n.attribute("Id")))
                    .is_some_and(|n| function(*n, "E6F8D690").is_some())
            {
                counts.scenes += 1;
            }
            let param = arg
                .children()
                .find(|n| n.has_tag_name("ParameterDef"))
                .ok_or_else(|| invalid("Missing GUI parameter definition"))?;
            edits.push((id_range(call)?, schema.visible.to_string()));
            edits.push((id_range(param)?, schema.handle.to_string()));
            let names = used.get_or_insert_with(|| {
                root.descendants()
                    .filter(Node::is_element)
                    .map(|n| n.attribute("Id").map(str::to_string))
                    .collect::<HashSet<_>>()
            });
            let mut next = || {
                let mut n = 0xAB170010usize + names.len();
                loop {
                    let id = format!("{n:08X}");
                    if names.insert(Some(id.clone())) {
                        return id;
                    }
                    n += 1;
                }
            };
            let players = next();
            let all = next();
            let visible = next();
            let at = insert(input, action)?;
            edits.push((at..at,format!(r#"<Parameter Type="Param" Id="{players}" /><Parameter Type="Param" Id="{visible}" />"#)));
            write!(append,r#"<Element Type="Param" Id="{players}"><ParameterDef Type="ParamDef" Library="Ntve" Id="{}" /><FunctionCall Type="FunctionCall" Id="{all}" /></Element>"#,schema.players).unwrap();
            write!(append,r#"<Element Type="FunctionCall" Id="{all}"><FunctionDef Type="FunctionDef" Library="Ntve" Id="00000192" /></Element>"#).unwrap();
            write!(append,r#"<Element Type="Param" Id="{visible}"><ParameterDef Type="ParamDef" Library="Ntve" Id="{}" /><Value>false</Value><ValueType Type="bool" /></Element>"#,schema.value).unwrap();
            counts.kept += 1;
        }
        if counts.kept + counts.local > 0 || source.contains(schema.target.native()) {
            checks.push((schema.target, counts));
        }
    }
    if edits.is_empty() {
        return Ok(Plan {
            xml: None,
            changes: Vec::new(),
            append,
            libraries,
            checks,
        });
    }
    let at = insert(input, root)?;
    edits.sort_by_key(|e| e.0.start);
    let mut changes = vec![];
    let mut xml = String::with_capacity(input.len());
    let mut previous = 0;
    let mut pending = edits.into_iter().peekable();
    // The host may already hold a reference to the startup trigger or a
    // sibling library. Emit only the elements containing actual edits.
    for (index, node) in root.children().filter(Node::is_element).enumerate() {
        let span = node.range();
        if pending
            .peek()
            .is_none_or(|(edit, _)| edit.start >= span.end)
        {
            continue;
        }
        xml.push_str(&input[previous..span.start]);
        previous = span.start;
        let begin = xml.len();
        while pending
            .peek()
            .is_some_and(|(edit, _)| edit.start < span.end)
        {
            let (edit, replacement) = pending.next().unwrap();
            if edit.start < previous || edit.end > span.end {
                return Err(invalid("Ambiguous shared GUI destroy parameter"));
            }
            xml.push_str(&input[previous..edit.start]);
            xml.push_str(&replacement);
            previous = edit.end;
        }
        xml.push_str(&input[previous..span.end]);
        previous = span.end;
        changes.push((index, xml[begin..].to_string()));
    }
    if pending.next().is_some() || previous > at {
        return Err(invalid("GUI edit falls outside its owner"));
    }
    xml.push_str(&input[previous..at]);
    xml.push_str(&append);
    xml.push_str(&input[at..]);
    Ok(Plan {
        xml: Some(xml),
        changes,
        append,
        libraries,
        checks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const DOC: &str = r#"<TriggerData><!-- Keep authored text -->
    <Element Type="Trigger" Id="T"><Variable Type="Variable" Id="V" /></Element>
    <Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="F4B5BEE7" /><Parameter Id="P" /></Element>
    <Element Type="Param" Id="P"><ParameterDef Id="P0" /><Variable Id="V" /></Element>
    <Library Id="L"><Element Id="A" /></Library></TriggerData>"#;
    #[test]
    fn local_stays_local_and_foreign_handles_use_the_player_group() {
        let local = plan(DOC, "").unwrap();
        assert_eq!(local.libraries, ["L"]);
        assert_eq!(
            local.checks,
            [(
                Target::Dialog,
                Counts {
                    local: 1,
                    ..Default::default()
                }
            )]
        );
        assert!(local.xml.is_none());
        let input = DOC.replace("<Variable Id=\"V\"", "<Variable Library=\"L\" Id=\"V\"");
        let change = plan(&input, "").unwrap();
        assert_eq!(
            change.checks,
            [(
                Target::Dialog,
                Counts {
                    kept: 1,
                    ..Default::default()
                }
            )]
        );
        let xml = change.xml.unwrap();
        assert!(xml.contains("<!-- Keep authored text -->"));
        assert!(xml.contains("<Value>false</Value>"));
        assert!(xml.contains("Id=\"00000192\""));
        assert!(plan(&xml, "").unwrap().xml.is_none());
    }
    #[test]
    fn unresolved_argument_does_not_produce_a_partial_document() {
        assert!(plan(
            &DOC.replace("Parameter Id=\"P\"", "Parameter Id=\"absent\""),
            ""
        )
        .is_err());
    }
}
