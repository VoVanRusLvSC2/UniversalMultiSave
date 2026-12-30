//! Match map-local custom event scripts to Recovery call sites. Compute
//! every replacement before returning either half of the edited pair.
use super::{children, Analysis, Failure};
use roxmltree::Document;
use ums_galaxy::events::Output;

use super::scripts::TextEdit;

pub struct Projection {
    pub output: Output,
    pub scripts: Vec<TextEdit>,
    edits: crate::gui::transaction::Edits,
}

pub fn bind(ast: &mut Analysis, xml: String, source: String) -> Result<(String, Output), Failure> {
    let patch = project(ast, &xml, source)?;
    let xml = if patch.edits.is_empty() {
        xml
    } else {
        crate::gui::transaction::splice(&xml, patch.edits).map_err(Failure::InvalidPlan)?
    };
    Ok((xml, patch.output))
}

pub fn project(ast: &mut Analysis, xml: &str, source: String) -> Result<Projection, Failure> {
    let unchanged = |source| Projection {
        output: Output {
            code: source,
            ..Default::default()
        },
        scripts: vec![],
        edits: vec![],
    };
    if !xml.contains("TriggerAddEvent") {
        return Ok(unchanged(source));
    }
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let mut spans = vec![];
    let mut texts = vec![];
    for (i, call) in children(doc.root_element())
        .enumerate()
        .filter(|(_, n)| n.has_tag_name("Element") && n.attribute("Type") == Some("FunctionCall"))
    {
        for (j, node) in children(call)
            .enumerate()
            .filter(|(_, n)| n.has_tag_name("ScriptCode"))
        {
            let text = node.text().unwrap_or_default();
            if !text.contains("TriggerAddEvent") {
                continue;
            }
            if node.children().count() != 1 || !node.first_child().is_some_and(|n| n.is_text()) {
                return Err(Failure::InvalidPlan(
                    "Mixed event ScriptCode content".into(),
                ));
            }
            spans.push((i, j, text, node.first_child().unwrap().range()));
            texts.push(text.to_owned());
        }
    }
    if texts.is_empty() {
        return Ok(unchanged(source));
    }
    let (output, edits) = ast.bind_events(&source, texts)?;
    let mut scripts = vec![];
    let mut changes = vec![];
    for (index, body) in edits {
        let (i, j, original, range) = spans
            .get(index)
            .ok_or_else(|| Failure::InvalidPlan("Missing event editor patch".into()))?;
        changes.push((range.clone(), crate::xml::escape(&body)));
        scripts.push((*i, *j, (*original).to_owned(), body));
    }
    Ok(Projection {
        output,
        scripts,
        edits: changes,
    })
}
