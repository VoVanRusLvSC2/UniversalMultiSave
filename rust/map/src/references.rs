//! Project references are ordinals into an ordered, compiler-owned list.
//! A bank may select an entry, but may never supply a filename or object id.
use crate::xml;
use std::collections::BTreeSet;
use std::path::Path;

use crate::anchors;
use ums_recovery::{analysis::Analysis, Failure};

#[derive(Default)]
pub struct Manifest {
    pub banks: Vec<String>,
    pub doodads: Vec<i32>,
    pub regions: anchors::Regions,
    pub points: Vec<i32>,
    pub units: Vec<i32>,
    pub moving: Vec<i64>,
}

impl Manifest {
    /// Keep editor IDs separate from the dense runtime reference ordinals.
    /// Only a literal with a matching placed object may enter a doodad frame.
    pub fn collect(
        ast: &mut Analysis<'_>,
        sources: &[String],
        folder: Option<&Path>,
    ) -> Result<Self, Failure> {
        let (banks, doodads) = resolve(folder, ast.identity_literals(sources)?);
        let mut result = Self {
            banks,
            doodads,
            ..Default::default()
        };
        if let Some(dir) = folder {
            result.regions = anchors::placed_regions(dir);
            [result.points, result.units] =
                anchors::placed_objects(dir, ["ObjectPoint", "ObjectUnit"]);
            if !result.regions.ids.is_empty() {
                result.moving = ast.motion_ids(
                    sources,
                    result.regions.ids.iter().copied().map(i64::from).collect(),
                )?;
            }
        }
        Ok(result)
    }
}

pub type Literal = (String, String, String);

fn valid_name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !s.to_ascii_lowercase().starts_with("ums")
}

fn doodad(s: &str) -> Option<i32> {
    if s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|n| *n > 0)
}

pub fn declared(folder: &Path) -> BTreeSet<String> {
    let file = folder.join("BankList.xml");
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 4_194_304)
    {
        return BTreeSet::new();
    }
    let Ok(data) = xml::read(&file) else {
        return BTreeSet::new();
    };
    let Ok(document) = xml::parse(&data, "BankList") else {
        return BTreeSet::new();
    };
    let root = document.root_element();
    if root.tag_name().namespace().is_some() || !root.has_tag_name("BankList") {
        return BTreeSet::new();
    }
    root.children()
        .filter(|n| n.has_tag_name("Bank") && n.tag_name().namespace().is_none())
        .filter_map(|n| n.attribute("Name"))
        .filter(|s| valid_name(s))
        .map(String::from)
        .collect()
}

fn placed(folder: &Path, candidates: &BTreeSet<i32>) -> Vec<i32> {
    let Ok(data) = xml::read(&folder.join("Objects")) else {
        return vec![];
    };
    let Ok(doc) = xml::parse(&data, "Objects") else {
        return vec![];
    };
    doc.descendants()
        .filter(|n| n.has_tag_name("ObjectDoodad") && n.tag_name().namespace().is_none())
        .filter_map(|n| n.attribute("Id")?.parse::<i32>().ok())
        .filter(|id| candidates.contains(id))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub fn resolve(folder: Option<&Path>, literals: Vec<Literal>) -> (Vec<String>, Vec<i32>) {
    let mut names = folder.map(declared).unwrap_or_default();
    let mut ids = BTreeSet::new();
    for (owner, call, literal) in literals {
        if ["UMS", "libA55E0401_", "ums_"]
            .iter()
            .any(|prefix| owner.starts_with(prefix))
        {
            continue;
        }
        match call.as_str() {
            "BankLoad" => {
                if let Some(name) = literal
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .filter(|s| valid_name(s))
                {
                    names.insert(name.to_owned());
                }
            }
            "DoodadFromId" => {
                if let Some(id) = doodad(&literal) {
                    ids.insert(id);
                }
            }
            _ => (),
        }
    }
    let valid = folder
        .filter(|_| !ids.is_empty())
        .map(|dir| placed(dir, &ids))
        .unwrap_or_default();
    (names.into_iter().collect(), valid)
}

pub fn definition(template: &str, kind: &str, keys: &[String]) -> Result<String, String> {
    let mut save = Vec::new();
    let mut restore = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let n = i + 1;
        match kind {
            "bank" if valid_name(key) => {
                save.push(format!("    if (name==\"{key}\") {{ return {n}; }}"));
                restore.push(format!(
                    "    if (key=={n}) {{ return BankLoad(\"{key}\",player); }}"
                ));
            }
            "doodad" if doodad(key).is_some() => {
                save.push(format!(
                    "    if (value==DoodadFromId({key})) {{ return {n}; }}"
                ));
                restore.push(format!(
                    "    if (key=={n}) {{ return DoodadFromId({key}); }}"
                ));
            }
            _ => return Err(format!("Invalid {kind} reference at ordinal {n}")),
        }
    }
    Ok(template
        .replace("@encode", &save.join("\n"))
        .replace("@decode", &restore.join("\n"))
        .replace("@last", &keys.len().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intersect_and_sort() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(
            dir.join("BankList.xml"),
            r#"<BankList><Bank Name="Z"/><Bank Name="../x"/><Bank Name="uMs12X"/></BankList>"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("Objects"),
            r#"<Objects><ObjectDoodad Id="5"/><ObjectUnit Id="6"/></Objects>"#,
        )
        .unwrap();
        let literals = [
            ("f", "BankLoad", "\"A\""),
            ("UMS_Init", "BankLoad", "\"B\""),
            ("", "DoodadFromId", "5"),
            ("", "DoodadFromId", "6"),
        ]
        .map(|(a, b, c)| (a.into(), b.into(), c.into()));
        assert_eq!(
            resolve(Some(dir), literals.to_vec()),
            (vec!["A".into(), "Z".into()], vec![5])
        );
        assert!(definition("@decode", "bank", &["../a".into()]).is_err());
        assert!(definition("@decode", "doodad", &["0".into()]).is_err());
    }
}
