//! Project the original editor tree and stage member names by child ordinal.
//! IDs are scoped to this document. A library reference must never match
//! a same-numbered variable from the map.
use super::{pin, Bindings, Shape};
use crate::gui::transaction::{children, Transaction};
use roxmltree::{Document, Node};
use ums_recovery::{analysis::Analysis, Failure};

fn child<'a, 's: 'a>(node: Node<'a, 's>, tag: &str) -> Option<Node<'a, 's>> {
    children(node).find(|n| n.has_tag_name(tag))
}
fn attr(node: Node<'_, '_>, key: &str) -> String {
    node.attribute(key).unwrap_or_default().into()
}
fn shape(node: Node<'_, '_>) -> Shape {
    let Some(info) = child(node, "VariableType") else {
        return Shape::default();
    };
    let kind = child(info, "Type")
        .map(|n| attr(n, "Value"))
        .unwrap_or_default();
    let sizes = children(info)
        .filter(|n| n.has_tag_name("ArraySize"))
        .map(|n| attr(n, "Value"))
        .collect();
    let preset = children(info)
        .find(|n| {
            n.has_tag_name("TypeElement")
                && n.attribute("Type") == Some("Preset")
                && n.attribute("Library") == Some("Ntve")
        })
        .map(|n| attr(n, "Id"))
        .unwrap_or_default();
    (kind, sizes, preset)
}

pub fn prepare(
    ast: &mut Analysis<'_>,
    xml: &str,
    source: &str,
    reference: Option<&str>,
) -> Result<(Transaction, Bindings), Failure> {
    let empty = || Ok((Transaction::default(), Bindings::default()));
    if !source.contains("gs_") || !xml.contains("Structure") {
        return empty();
    }
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let mut records = vec![];
    let mut variables = vec![];
    let mut paths = vec![];
    for (index, n) in children(doc.root_element()).enumerate() {
        if !n.has_tag_name("Element") {
            continue;
        }
        match n.attribute("Type") {
            Some("Structure") => records.push(
                children(n)
                    .filter(|m| {
                        m.has_tag_name("Variable") && m.attribute("Type") == Some("Variable")
                    })
                    .map(|m| {
                        if m.attribute("Library").unwrap_or_default().is_empty() {
                            attr(m, "Id")
                        } else {
                            String::new()
                        }
                    })
                    .collect(),
            ),
            Some("Variable") => {
                let identifier =
                    child(n, "Identifier").map(|i| i.text().unwrap_or_default().to_owned());
                variables.push((
                    attr(n, "Id"),
                    child(n, "Disabled").is_some(),
                    identifier,
                    shape(n),
                ));
                paths.push(index);
            }
            _ => {}
        }
    }
    if records.is_empty() {
        return empty();
    }
    let Some(schema) = ast.schema(source)? else {
        return empty();
    };
    let other = if let Some(text) = reference {
        let Some(other) = ast.schema(text)? else {
            return empty();
        };
        Some(other)
    } else {
        None
    };
    let (edits, pins) =
        pin(&schema, other.as_ref(), &records, &variables).map_err(Failure::InvalidPlan)?;
    let mut tx = Transaction::default();
    for (index, name) in edits {
        // Only a member with a VariableType can pass the shape proof.
        tx.change(
            &[paths[index]],
            vec![],
            Some(0),
            format!("<Identifier>{name}</Identifier>"),
        )
        .map_err(Failure::InvalidPlan)?;
    }
    Ok((tx, pins))
}

/// Category membership establishes map ownership. Nested structure fields
/// and library objects can have the same identifier as a global.
fn objects(doc: &Document<'_>) -> Vec<super::Object> {
    let root = doc.root_element();
    let mut members = std::collections::HashSet::new();
    for scope in children(root).filter(|n| {
        n.has_tag_name("Root")
            || (n.has_tag_name("Element") && n.attribute("Type") == Some("Category"))
    }) {
        for item in children(scope).filter(|n| n.has_tag_name("Item")) {
            if item.attribute("Library").unwrap_or_default().is_empty() {
                members.insert((item.attribute("Type"), item.attribute("Id")));
            }
        }
    }
    let mut objects = vec![];
    for node in children(root).filter(|n| n.has_tag_name("Element")) {
        let (Some(kind @ ("Trigger" | "Variable")), Some(id)) =
            (node.attribute("Type"), node.attribute("Id"))
        else {
            continue;
        };
        if id.is_empty()
            || !members.contains(&(Some(kind), Some(id)))
            || child(node, "Disabled").is_some()
        {
            continue;
        }
        let name = child(node, "Identifier").map(|i| i.text().unwrap_or_default().to_owned());
        objects.push((kind.into(), id.into(), name, shape(node)));
    }
    objects
}

pub fn globals(
    ast: &mut Analysis<'_>,
    xml: &str,
    source: &str,
    locales: Vec<String>,
    revision: &str,
) -> Result<(Bindings, Bindings), Failure> {
    let Some(rows) = ast.declarations(source, vec![], false, false)? else {
        return Ok(Default::default());
    };
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    Ok(super::globals(&rows, &objects(&doc), locales, revision))
}

/// The editor can omit identifiers in one locale and provide them in another.
/// Consider all translations together so a conflicting label stays ambiguous.
fn labels(folder: &std::path::Path) -> std::io::Result<Vec<String>> {
    let mut locales = Vec::new();
    for item in std::fs::read_dir(folder)? {
        let item = item?;
        if !item
            .file_name()
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(".sc2data")
            || !item.file_type()?.is_dir()
        {
            continue;
        }
        let file = item.path().join("LocalizedData/TriggerStrings.txt");
        if file.try_exists()? {
            locales.push(crate::xml::read(&file)?);
        }
    }
    Ok(locales)
}

fn triggers(doc: &Document<'_>, inferred: &Bindings) -> Vec<(String, String)> {
    children(doc.root_element())
        .filter(|node| {
            node.has_tag_name("Element")
                && node.attribute("Type") == Some("Trigger")
                && child(*node, "Disabled").is_none()
        })
        .map(|node| {
            let id = attr(node, "Id");
            let name = child(node, "Identifier")
                .and_then(|n| n.text())
                .filter(|s| !s.is_empty())
                .or_else(|| inferred.get(&id).map(String::as_str))
                .unwrap_or_default();
            (name.to_owned(), id)
        })
        .collect()
}

/// Only record members receive XML edits. Resolve the map globals against the
/// export alone, but reject trigger identities invalidated in sibling includes.
pub fn bindings(
    ast: &mut Analysis<'_>,
    folder: &std::path::Path,
    xml: &str,
    code: &str,
    combined: &str,
    revision: &str,
) -> Result<(Transaction, Bindings), Failure> {
    let (edits, mut pins) = prepare(ast, xml, code, None)?;
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let locales = labels(folder).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let rows = ast.declarations(code, vec![], false, false)?;
    let (variables, inferred) = super::globals(
        rows.as_deref().unwrap_or_default(),
        &objects(&doc),
        locales,
        revision,
    );
    pins.extend(variables);
    let declarations = if revision.is_empty() || !combined.contains("gt_") {
        Vec::new()
    } else if combined.trim_end() == code.trim_end() {
        rows.unwrap_or_default()
    } else {
        ast.declarations(combined, vec![], false, false)?
            .unwrap_or_default()
    };
    pins.extend(
        ums_galaxy::inventory::identity::trigger_ids(
            combined,
            triggers(&doc, &inferred),
            &declarations,
            revision,
        )
        .map_err(Failure::InvalidPlan)?,
    );
    Ok((edits, pins))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_category_and_root_without_crossing_library_or_record_boundaries() {
        let doc=Document::parse(r#"<TriggerData>
        <Root><Item Type="Trigger" Id="A"/><Item Type="Variable" Id="B" Library="Other"/></Root>
        <Element Type="Category"><Item Type="Variable" Id="C"/><Item Type="Variable" Id="D"/></Element>
        <Element Type="Trigger" Id="A"><Identifier>Pay</Identifier></Element>
        <Element Type="Variable" Id="A"/><Element Type="Variable" Id="B"/>
        <Element Type="Variable" Id="C"><Disabled/></Element>
        <Element Type="Variable" Id="D"><VariableType><Type Value="control"/><ArraySize Value="4"/></VariableType></Element>
        <Library><Element Type="Trigger" Id="A"/></Library>
        </TriggerData>"#).unwrap();
        let nodes = objects(&doc);
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].2.as_deref(), Some("Pay"));
        assert_eq!(nodes[1].1, "D");
        assert_eq!(
            nodes[1].3,
            ("control".into(), vec!["4".into()], String::new())
        );
    }
}
