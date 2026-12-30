//! Match map-local custom event scripts to Recovery call sites. Compute
//! every replacement before returning either half of the edited pair.
use super::{children, Analysis, Failure};
use roxmltree::Document;
use ums_galaxy::events::Output;

pub fn bind(ast: &mut Analysis, xml: String, source: String) -> Result<(String, Output), Failure> {
    let unchanged = |source| Output {
        code: source,
        ..Default::default()
    };
    if !xml.contains("TriggerAddEvent") {
        return Ok((xml, unchanged(source)));
    }
    let doc = Document::parse(&xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let mut spans = vec![];
    let mut texts = vec![];
    for call in children(doc.root_element())
        .filter(|n| n.has_tag_name("Element") && n.attribute("Type") == Some("FunctionCall"))
    {
        for node in children(call).filter(|n| n.has_tag_name("ScriptCode")) {
            let text = node.text().unwrap_or_default();
            if !text.contains("TriggerAddEvent") {
                continue;
            }
            if node.children().count() != 1 || !node.first_child().is_some_and(|n| n.is_text()) {
                return Err(Failure::InvalidPlan(
                    "Mixed event ScriptCode content".into(),
                ));
            }
            spans.push(node.first_child().unwrap().range());
            texts.push(text.to_owned());
        }
    }
    if texts.is_empty() {
        return Ok((xml, unchanged(source)));
    }
    let (output, edits) = ast.bind_events(&source, texts)?;
    if edits.is_empty() {
        return Ok((xml, output));
    }
    let changes = edits
        .into_iter()
        .map(|(index, body)| {
            let span = spans
                .get(index)
                .ok_or_else(|| Failure::InvalidPlan("Missing event editor patch".into()))?;
            Ok((span.clone(), crate::xml::escape(&body)))
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let result = crate::gui::transaction::splice(&xml, changes).map_err(Failure::InvalidPlan)?;
    Ok((result, output))
}
