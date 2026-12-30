//! Dynamic UserData selectors can reach writable cells without ever naming
//! one of them literally. Restrict the projection to the map's own GameData.
use crate::components;
use roxmltree::{Document, Node};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use ums_galaxy::transfer::user_selectors::Manifest;

pub type Selection = (Vec<ums_galaxy::transfer::user_fields::Field>, Vec<String>);

pub fn select(
    ast: &mut ums_recovery::analysis::Analysis,
    source: &str,
    folder: Option<&Path>,
) -> Result<Selection, ums_recovery::Failure> {
    if !["UserDataSet", "UserDataLoad", "UserDataReset"]
        .iter()
        .any(|prefix| source.contains(prefix))
    {
        return Ok(Default::default());
    }
    let (manifest, mut notes) = folder
        .map(catalog)
        .transpose()
        .map_err(|e| ums_recovery::Failure::InvalidPlan(e.to_string()))?
        .unwrap_or_default();
    let fields = ast.user_fields(source, &manifest, &mut notes)?;
    Ok((fields, notes))
}

fn value<'a>(node: Node<'a, '_>, key: &str) -> Option<&'a str> {
    node.attribute(key).filter(|s| !s.is_empty()).or_else(|| {
        node.children()
            .find(|c| c.has_tag_name(key))?
            .attribute("value")
    })
}

fn read_document(out: &mut Manifest, document: &Document<'_>) {
    for item in document
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("CUser"))
    {
        let Some(id) = item.attribute("id").filter(|s| !s.is_empty()) else {
            continue;
        };
        for field in item.children().filter(|n| n.has_tag_name("Fields")) {
            let Some(name) = value(field, "Id").filter(|s| !s.is_empty()) else {
                continue;
            };
            let writable = field
                .children()
                .find(|n| n.has_tag_name("Flags") && n.attribute("index") == Some("Modifiable"));
            if writable.and_then(|flag| flag.attribute("value")) == Some("1") {
                let key = (
                    serde_json::Value::from(id).to_string(),
                    serde_json::Value::from(name).to_string(),
                );
                out.insert(key, value(field, "Type").unwrap_or_default().into());
            }
        }
    }
}

pub fn catalog(root: &Path) -> io::Result<(Manifest, Vec<String>)> {
    let mut fields = BTreeMap::new();
    let mut notices = Vec::new();
    let data_root = root
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("GameData"));
    for (name, file) in components::index(root)? {
        if !name.ends_with(".xml") || !(data_root || name.split('/').any(|p| p == "gamedata")) {
            continue;
        }
        let raw = fs::read(file)?;
        if !raw.windows(6).any(|s| s == b"<CUser") {
            continue;
        }
        let parsed = std::str::from_utf8(&raw)
            .ok()
            .and_then(|s| Document::parse(s).ok());
        if let Some(doc) = parsed {
            read_document(&mut fields, &doc);
        } else {
            notices.push(format!(
                "UserDataReview\t{name}\tCannot parse local CUser declarations"
            ));
        }
    }
    Ok((fields, notices))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_xml_encodings_and_multiline_declarations() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("Base.SC2Data").join("GameData");
        fs::create_dir_all(&data).unwrap();
        let xml = r#"<Catalog><CUser
          id="Phase">
          <Fields Id="Level" Type="Int"><Flags index="Modifiable" value="1"/></Fields>
          <Fields><Id value="Distance"/><Type value="Fixed"/><Flags index="Modifiable" value="1"/></Fields>
          <Fields Id="ReadOnly" Type="Int"/>
        </CUser></Catalog>"#;
        fs::write(data.join("User.XML"), xml).unwrap();
        fs::write(data.join("Malformed.xml"), "<CUser").unwrap();
        fs::write(root.path().join("Unrelated.xml"), "<CUser").unwrap();
        let (fields, notices) = catalog(root.path()).unwrap();
        assert_eq!(notices.len(), 1);
        assert_eq!(fields.len(), 2);
        assert_eq!(
            fields[&("\"Phase\"".into(), "\"Distance\"".into())],
            "Fixed"
        );
    }
}
