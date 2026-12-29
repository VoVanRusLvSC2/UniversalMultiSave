//! Write deterministic editor XML after all GUI edits are complete.
//! Whitespace in leaf values (especially ScriptCode) is authored content.
//! Only replace whitespace separating child elements, comments or PIs.
use crate::xml::{self, HEADER};
use roxmltree::Node;
use std::io;

fn newline(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("    ")
    }
}

fn element(out: &mut String, n: Node<'_, '_>, depth: usize) -> io::Result<()> {
    xml::tag(out, n, depth)?;
    if !n.has_children() {
        out.push_str(" />");
        return Ok(());
    }
    out.push('>');
    let structured = n.children().any(|c| !c.is_text());
    let mut indent = structured;
    for child in n.children() {
        if child.is_text() {
            let value = child.text().unwrap_or_default();
            if !structured || !value.trim().is_empty() {
                out.push_str(&xml::escape(value));
                indent = false;
            }
        } else {
            if indent {
                newline(out, depth + 1)
            }
            if child.is_element() {
                element(out, child, depth + 1)?;
            } else {
                out.push_str(&child.document().input_text()[child.range()]);
            }
            indent = true;
        }
    }
    if indent {
        newline(out, depth)
    }
    out.push_str("</");
    out.push_str(n.tag_name().name());
    out.push('>');
    Ok(())
}

pub fn triggers(input: &str) -> io::Result<(String, bool)> {
    let doc = xml::parse(input, "Linked Triggers")?;
    let root = doc.root_element();
    if !root.has_tag_name("TriggerData") {
        return Err(crate::components::invalid("Expected editor TriggerData."));
    }
    let helper = root.children().any(|n| {
        n.has_tag_name("Element")
            && n.attribute("Type") == Some("FunctionDef")
            && n.attribute("Id") == Some("AB220000")
    });
    let mut out = String::with_capacity(input.len());
    out.push_str(HEADER);
    element(&mut out, root, 0)?;
    Ok((out, helper))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_script_spaces_metadata_and_text_tails() {
        let input = r#"<TriggerData><Root/><!-- keep --><?probe ok?><Element Id="a" Type="CustomScript"><ScriptCode>  a &lt; b
    c &amp; d  </ScriptCode><Value>  </Value></Element><Library><Element Type="FunctionDef" Id="AB220000"/></Library><Mixed>X<Y/> tail</Mixed></TriggerData>"#;
        let (xml, helper) = triggers(input).unwrap();
        assert!(!helper);
        assert!(xml.contains("\n    <Root />\n    <!-- keep -->\n    <?probe ok?>"));
        assert!(xml.contains("<ScriptCode>  a &lt; b\n    c &amp; d  </ScriptCode>"));
        assert!(xml.contains("<Value>  </Value>"));
        assert!(xml.contains("<Mixed>X<Y /> tail</Mixed>"));
        assert_eq!(triggers(&xml).unwrap().0, xml);
        assert!(
            triggers(&input.replace("<Library>", "").replace("</Library>", ""))
                .unwrap()
                .1
        );
    }
}
