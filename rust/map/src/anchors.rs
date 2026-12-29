//! Identities from the editor components are authoritative only if complete.
//! A broken point set must not invalidate an independent set of placed units.
use crate::xml;
use std::{collections::HashMap, fs, path::Path};
use unicode_casefold::UnicodeCaseFold;

#[derive(Default, Debug, PartialEq)]
pub struct Regions {
    pub ids: Vec<i32>,
    pub labels: Vec<String>,
}

fn read(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    // Editor extensions may use UTF-16 for component XML.
    let little = bytes.starts_with(&[0xff, 0xfe]);
    if little || bytes.starts_with(&[0xfe, 0xff]) {
        let (pairs, remainder) = bytes[2..].as_chunks::<2>();
        if !remainder.is_empty() {
            return None;
        }
        let units = pairs.iter().copied().map(if little {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        });
        return char::decode_utf16(units).collect::<Result<_, _>>().ok();
    }
    String::from_utf8(bytes).ok()
}

fn id(value: Option<&str>, max: i32) -> Option<i32> {
    value?
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|n| (0..=max).contains(n))
}

fn complete(mut values: Vec<i32>) -> Option<Vec<i32>> {
    values.sort_unstable();
    (!values.windows(2).any(|p| p[0] == p[1])).then_some(values)
}

fn folded(s: &str) -> String {
    s.trim().case_fold().collect()
}

fn regions(source: &str) -> Option<Regions> {
    let doc = xml::parse(source, "Regions").ok()?;
    let mut ids = vec![];
    let mut labels = vec![];
    let mut counts = HashMap::<String, usize>::new();
    for row in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("region") && n.tag_name().namespace().is_none())
    {
        // Keys 0 and 1 belong to the region codec.
        ids.push(id(row.attribute("id"), i32::MAX - 2)?);
        if let Some(label) = row
            .children()
            .find(|n| n.has_tag_name("name") && n.tag_name().namespace().is_none())
            .and_then(|n| n.attribute("value"))
        {
            *counts.entry(folded(label)).or_default() += 1;
            if !label.is_empty() && label.trim() == label {
                labels.push(label.to_owned());
            }
        }
    }
    labels.retain(|label| counts[&folded(label)] == 1);
    labels.sort();
    Some(Regions {
        ids: complete(ids)?,
        labels,
    })
}

pub fn placed_regions(folder: &Path) -> Regions {
    read(&folder.join("Regions"))
        .and_then(|text| regions(&text))
        .unwrap_or_default()
}

fn objects<const N: usize>(source: &str, tags: [&str; N]) -> [Vec<i32>; N] {
    let mut values: [Option<Vec<i32>>; N] = std::array::from_fn(|_| Some(vec![]));
    if let Ok(doc) = xml::parse(source, "Objects") {
        for row in doc
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().namespace().is_none())
        {
            let Some(slot) = tags.iter().position(|name| *name == row.tag_name().name()) else {
                continue;
            };
            if let Some(entries) = &mut values[slot] {
                if let Some(value) = id(row.attribute("Id"), i32::MAX) {
                    entries.push(value);
                } else {
                    values[slot] = None;
                }
            }
        }
    }
    values.map(|v| v.and_then(complete).unwrap_or_default())
}

pub fn placed_objects<const N: usize>(folder: &Path, tags: [&str; N]) -> [Vec<i32>; N] {
    read(&folder.join("Objects"))
        .map(|text| objects(&text, tags))
        .unwrap_or_else(|| std::array::from_fn(|_| vec![]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_labels_are_not_runtime_identities() {
        let text = r#"<Regions><region id="1"><name value="Straße"/></region>
            <region id="0"><name value=" STRASSE "/></region><region id="13"><name value="Север"/></region></Regions>"#;
        let result = regions(text).unwrap();
        assert_eq!(result.ids, [0, 1, 13]);
        assert_eq!(result.labels, ["Север"]);
        for id in ["0", "-1", "2147483646", "oops"] {
            assert!(regions(&text.replace("13", id)).is_none());
        }
    }
    #[test]
    fn validate_complete_independent_id_sets() {
        let source = r#"<Objects><ObjectPoint Id="1"/><Nested><ObjectUnit Id="2"/><ObjectPoint Id="1"/></Nested></Objects>"#;
        let tags = ["ObjectPoint", "ObjectUnit"];
        assert_eq!(objects(source, tags), [vec![], vec![2]]);
        assert_eq!(
            objects(&source.replace("Id=\"1\"", ""), tags),
            [vec![], vec![2]]
        );
        assert_eq!(
            objects(&source.replace("</Objects>", ""), tags),
            [Vec::<i32>::new(), vec![]]
        );
    }
    #[test]
    fn accept_utf16_editor_components_with_a_bom() {
        let dir = tempfile::tempdir().unwrap();
        let raw = "\u{feff}<Regions><region id=\"37\"/></Regions>";
        for bytes in [
            raw.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
            raw.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        ] {
            fs::write(dir.path().join("Regions"), bytes).unwrap();
            assert_eq!(placed_regions(dir.path()).ids, [37]);
        }
    }
}
