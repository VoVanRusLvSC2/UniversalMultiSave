//! SC2 text I/O and deterministic serialization of generated, namespace-free XML.
//! Map-authored TriggerData is spliced at the root and never reserialized here.
use crate::components::invalid;
use roxmltree::{Document, Node};
use std::fs;
use std::io;
use std::path::Path;

pub const HEADER: &str = "<?xml version='1.0' encoding='utf-8'?>\n";

pub fn read(file: &Path) -> io::Result<String> {
    let text = fs::read_to_string(file)?;
    Ok(text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

pub fn write(path: &Path, text: &str) -> io::Result<()> {
    #[cfg(windows)]
    return fs::write(path, text.replace('\n', "\r\n"));
    #[cfg(not(windows))]
    fs::write(path, text)
}

pub fn parse<'a>(input: &'a str, label: &str) -> io::Result<Document<'a>> {
    Document::parse(input).map_err(|e| invalid(format!("{label}: {e}")))
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) fn tag(out: &mut String, node: Node<'_, '_>, depth: usize) -> io::Result<()> {
    if depth > 256 || node.tag_name().namespace().is_some() || node.namespaces().next().is_some() {
        return Err(invalid("Unsupported XML depth or namespace"));
    }
    out.push('<');
    out.push_str(node.tag_name().name());
    for attr in node.attributes() {
        if attr.namespace().is_some() {
            return Err(invalid("Unsupported XML namespace"));
        }
        out.push(' ');
        out.push_str(attr.name());
        out.push_str("=\"");
        out.push_str(
            &escape(attr.value())
                .replace('"', "&quot;")
                .replace('\n', "&#10;")
                .replace('\r', "&#13;")
                .replace('\t', "&#09;"),
        );
        out.push('"');
    }
    Ok(())
}

pub fn serialize(root: Node<'_, '_>, append: &str) -> io::Result<String> {
    fn emit(out: &mut String, node: Node<'_, '_>, append: &str, depth: usize) -> io::Result<()> {
        tag(out, node, depth)?;
        let at = out.len();
        out.push('>');
        for child in node.children() {
            if child.is_text() {
                out.push_str(&escape(child.text().unwrap_or_default()));
            } else if child.is_element() {
                emit(out, child, "", depth + 1)?;
            }
        }
        out.push_str(append);
        if out.len() == at + 1 {
            out.truncate(at);
            out.push_str(" />");
        } else {
            out.push_str("</");
            out.push_str(node.tag_name().name());
            out.push('>');
        }
        Ok(())
    }
    let mut out = String::new();
    emit(&mut out, root, append, 0)?;
    Ok(out)
}

/// Insert before the closing tag while preserving comments, declarations,
/// attributes and author whitespace, including a self-closing root.
pub fn insert(input: &str, node: Node<'_, '_>, content: &str) -> io::Result<String> {
    let range = node.range();
    let mut result = String::with_capacity(input.len() + content.len() + 20);
    if input[range.clone()].ends_with("/>") {
        result.push_str(&input[..range.end - 2]);
        result.push('>');
        result.push_str(content);
        result.push_str("</");
        result.push_str(node.tag_name().name());
        result.push('>');
        result.push_str(&input[range.end..]);
    } else {
        let i = range.start
            + input[range]
                .rfind("</")
                .ok_or_else(|| invalid("Invalid XML insertion point"))?;
        result.push_str(&input[..i]);
        result.push_str(content);
        result.push_str(&input[i..]);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_xml() {
        let s = r#"<Doc a="1 &amp; 2"><B/>mix &lt;<![CDATA[x>]]></Doc>"#;
        let doc = parse(s, "test").unwrap();
        assert_eq!(
            serialize(doc.root_element(), "<C />").unwrap(),
            r#"<Doc a="1 &amp; 2"><B />mix &lt;x&gt;<C /></Doc>"#
        );
        let s = r#"<!--test--><Doc a="1"/>"#;
        let doc = parse(s, "test").unwrap();
        assert_eq!(
            insert(s, doc.root_element(), "<B/>").unwrap(),
            r#"<!--test--><Doc a="1"><B/></Doc>"#
        );
    }
}
