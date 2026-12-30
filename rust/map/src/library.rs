//! Resolve external component roots and bind GUI metadata to library-owned
//! globals. Local variables and struct fields share the editor's ID table.
use crate::{
    components::{invalid, key},
    xml,
};
use roxmltree::Node;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use unicode_casefold::UnicodeCaseFold;

pub mod bindings;
pub mod closure;
pub mod fields;
pub mod layout;
pub mod loops;
pub mod lower;
pub mod projection;
pub mod provider;
pub mod reader;
pub mod startup;
pub mod surfaces;
pub mod widgets;
pub type Types = BTreeMap<String, Option<String>>;
pub type Members = Vec<(String, Option<String>)>;
pub type Records = BTreeMap<String, Members>;
pub const MAX_SCRIPT: u64 = 16_777_216;

fn component(root: &Path, name: &str) -> Option<PathBuf> {
    key(name).ok()?;
    let path = root.join(name);
    if path
        .canonicalize()
        .ok()?
        .starts_with(root.canonicalize().ok()?)
    {
        Some(path)
    } else {
        None
    }
}

pub fn dependencies(info: &str, roots: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let doc = xml::parse(info, "DocumentInfo")?;
    let mut mods = vec![];
    for value in doc.descendants().filter(|n| {
        n.has_tag_name("Value") && n.parent().is_some_and(|p| p.has_tag_name("Dependencies"))
    }) {
        let path = value.text().unwrap_or("").replace('\\', "/");
        let relative = path.rsplit("file:").next().unwrap();
        let lower = relative.to_ascii_lowercase();
        if !lower.starts_with("mods/") || !lower.ends_with(".sc2mod") {
            continue;
        }
        if let Some(p) = roots.iter().find_map(|r| component(r, relative)) {
            mods.push(p);
        }
    }
    Ok(mods)
}

pub fn read_component(root: &Path, name: &str) -> io::Result<String> {
    let Some(path) = component(root, &name.replace('\\', "/")).filter(|p| p.is_file()) else {
        return Ok(String::new());
    };
    let mut buf = Vec::new();
    fs::File::open(path)?
        .take(MAX_SCRIPT + 1)
        .read_to_end(&mut buf)?;
    decode_component(&buf)
}

fn decode_component(buf: &[u8]) -> io::Result<String> {
    if buf.len() as u64 > MAX_SCRIPT {
        return Err(invalid("Oversized library script"));
    }
    let s = std::str::from_utf8(buf).map_err(|_| invalid("Invalid UTF-8 library script"))?;
    Ok(s.trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

fn field(n: Node<'_, '_>) -> bool {
    n.has_tag_name("Variable") && n.attribute("Type") == Some("Variable")
}
fn kind<'a, 'b>(n: Node<'a, 'b>) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name("VariableType"))
}
fn folded(s: &str) -> String {
    s.case_fold().collect()
}

pub fn metadata(triggers: &str, strings: &str, library: &str) -> io::Result<(Types, Records)> {
    let doc = xml::parse(triggers, "TriggerData")?;
    let mut libraries = doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("Library") && n.attribute("Id") == Some(library));
    let mut types = Types::new();
    let mut records = Records::new();
    let Some(lib) = libraries.next() else {
        return Ok((types, records));
    };
    if libraries.next().is_some() {
        return Ok((types, records));
    }
    let prefix = format!("Variable/Name/lib_{library}_");
    let mut labels = HashMap::new();
    for row in strings.lines() {
        if let Some((id, name)) = row.strip_prefix(&prefix).and_then(|s| s.split_once('=')) {
            if !id.is_empty()
                && !name.is_empty()
                && id.chars().all(|c| c == '_' || c.is_alphanumeric())
            {
                labels.insert(id, name);
            }
        }
    }
    let mut vars = HashMap::new();
    let mut structs = HashMap::new();
    let mut scoped = HashSet::new();
    let local = |n: Node<'_, '_>| n.attribute("Library").unwrap_or(library) == library;
    let enabled = |n: Node<'_, '_>| !n.children().any(|x| x.has_tag_name("Disabled"));
    for node in lib.children().filter(|n| n.has_tag_name("Element")) {
        let ty = node.attribute("Type").unwrap_or("");
        if matches!(ty, "FunctionDef" | "Trigger" | "Structure") {
            scoped.extend(
                node.children()
                    .filter(|&v| field(v) && local(v))
                    .filter_map(|v| v.attribute("Id")),
            );
        }
        let Some(id) = node.attribute("Id") else {
            continue;
        };
        let duplicate = match ty {
            "Variable" => vars.insert(id, node).is_some(),
            "Structure" if enabled(node) => structs.insert(id, node).is_some(),
            _ => false,
        };
        // A duplicate ID can change the meaning of any record pointing at it.
        if duplicate {
            return Ok((Types::new(), Records::new()));
        }
    }
    let label = |n: Node<'_, '_>| {
        n.children()
            .find(|c| c.has_tag_name("Identifier"))
            .and_then(|c| c.text())
            .filter(|s| !s.is_empty())
            .or_else(|| labels.get(n.attribute("Id")?).copied())
            .unwrap_or("")
            .replace(' ', "")
    };
    let semantic = |n: Node<'_, '_>| {
        n.children()
            .find(|c| c.has_tag_name("Type"))
            .map(|t| t.attribute("Value").map(str::to_owned))
    };
    for (id, node) in &vars {
        if scoped.contains(id) || !enabled(*node) {
            continue;
        }
        let Some(info) = kind(*node) else {
            continue;
        };
        let Some(ty) = semantic(info) else {
            continue;
        };
        let name = label(*node);
        if !name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            || !name.chars().all(|c| c == '_' || c.is_alphanumeric())
        {
            continue;
        }
        let key = folded(&name);
        if types.contains_key(&key) || info.children().any(|c| c.has_tag_name("Constant")) {
            records.remove(&key);
            types.insert(key, None);
            continue;
        }
        types.insert(key.clone(), ty);
        let Some(record) = info
            .children()
            .find(|n| {
                n.has_tag_name("TypeElement")
                    && n.attribute("Type") == Some("Structure")
                    && local(*n)
            })
            .and_then(|link| structs.get(link.attribute("Id")?))
        else {
            continue;
        };
        let mut members = vec![];
        for item in record.children().filter(|&v| field(v)) {
            let Some(member) = item
                .attribute("Id")
                .and_then(|id| vars.get(id))
                .filter(|_| local(item))
            else {
                members.clear();
                break;
            };
            let Some(ty) = kind(*member).and_then(semantic) else {
                members.clear();
                break;
            };
            if enabled(*member) {
                members.push((label(*member), ty));
            }
        }
        if !members.is_empty() {
            records.insert(key, members);
        }
    }
    Ok((types, records))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_scope_is_not_global_and_collisions_are_ambiguous() {
        let src = r#"<TriggerData><Library Id="A">
        <Element Type="Structure" Id="R"><Variable Type="Variable" Id="M"/></Element>
        <Element Type="Variable" Id="M"><Identifier>Bar</Identifier><VariableType><Type Value="control"/></VariableType></Element>
        <Element Type="Variable" Id="G"><VariableType><Type Value="struct"/><TypeElement Type="Structure" Id="R"/></VariableType></Element>
        </Library></TriggerData>"#;
        let labels = "Variable/Name/lib_A_G=Foo Bar";
        let (types, records) = metadata(src, labels, "A").unwrap();
        assert_eq!(types.len(), 1);
        assert_eq!(records["foobar"], [("Bar".into(), Some("control".into()))]);
        let bad=src.replace("</Library>",r#"<Element Type="Variable" Id="X"><Identifier>FooBar</Identifier><VariableType><Type Value="int"/></VariableType></Element></Library>"#);
        let (types, records) = metadata(&bad, labels, "A").unwrap();
        assert_eq!(types["foobar"], None);
        assert!(records.is_empty());
    }
    #[test]
    fn declared_roots_and_bounded_reads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Mods/Example.SC2Mod");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("Triggers"), "\u{feff}test\r\n").unwrap();
        let doc = r#"<Doc><Dependencies><Value>file:Mods\Example.SC2Mod</Value><Value>file:Mods/../Mods/Example.SC2Mod</Value></Dependencies></Doc>"#;
        assert_eq!(
            dependencies(doc, &[dir.path().into()]).unwrap(),
            std::slice::from_ref(&p)
        );
        assert_eq!(read_component(&p, "Triggers").unwrap(), "test\n");
        assert_eq!(
            read_component(&p, "../Example.SC2Mod/Triggers").unwrap(),
            ""
        );
        fs::File::create(p.join("Large"))
            .unwrap()
            .set_len(MAX_SCRIPT + 1)
            .unwrap();
        assert!(read_component(&p, "Large").is_err());
    }
}
