//! Placement defaults are only trustworthy for unique IDs in Objects.
//! The actor handle is session-local and cannot supply a missing baseline.
use crate::xml;
use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};
use ums_galaxy::presentation::doodads::{coordinate, tint, Defaults};
use ums_recovery::{analysis::Analysis, Failure};

pub fn defaults(folder: Option<&Path>, ids: &BTreeSet<i32>) -> Defaults {
    let Some(text) = folder.and_then(|path| xml::read(&path.join("Objects")).ok()) else {
        return Defaults::default();
    };
    parse(&text, ids)
}

fn parse(text: &str, ids: &BTreeSet<i32>) -> Defaults {
    let mut defaults = Defaults::default();
    let Ok(doc) = xml::parse(text, "Objects") else {
        return defaults;
    };
    let mut seen = HashSet::new();
    for node in doc
        .descendants()
        .filter(|n| n.has_tag_name("ObjectDoodad") && n.tag_name().namespace().is_none())
    {
        let Some(id) = node
            .attribute("Id")
            .filter(|s| s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|k| ids.contains(k))
        else {
            continue;
        };
        if !seen.insert(id) {
            defaults.coordinates.remove(&id);
            defaults.tints.remove(&id);
            continue;
        }
        if let Some(rgb) = node.attribute("TintColor").filter(|s| tint(s)) {
            defaults.tints.insert(id, rgb.into());
        }
        if let Some(value) = node.attribute("Position") {
            let mut xyz = value.split(',');
            if let (Some(x), Some(y), Some(z), None) =
                (xyz.next(), xyz.next(), xyz.next(), xyz.next())
            {
                if [x, y, z].into_iter().all(coordinate) {
                    defaults
                        .coordinates
                        .insert(id, [x.into(), y.into(), z.into()]);
                }
            }
        }
    }
    defaults
}

pub fn project(
    analysis: &mut Analysis<'_>,
    code: String,
    runtime: String,
    ids: BTreeSet<i32>,
    folder: Option<&Path>,
) -> Result<(String, String, String), Failure> {
    analysis.doodads(code, runtime, ids, |wanted| defaults(folder, wanted))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_coordinates_and_tints_are_not_invented() {
        let ids = BTreeSet::from([5, 8, 9]);
        let result = parse(
            r#"<Objects>
        <ObjectDoodad Id="5" Position="1,2,-0" TintColor="0,0,0 0"/>
        <ObjectDoodad Id="8" Position="1,2,-3" TintColor="15,121,179 2.000000"/>
        <ObjectDoodad Id="08"/>
        <ObjectDoodad Id="8" Position="1,2,3"/>
        <ObjectDoodad Id="9" Position="1,2,524288" TintColor="0,0,256 1"/>
        <ObjectDoodad Id="10" Position="1,2,3"/>
        </Objects>"#,
            &ids,
        );
        assert_eq!(result.coordinates.len(), 1);
        assert_eq!(result.coordinates[&5][2], "-0");
        assert_eq!(result.tints.len(), 1);
        assert_eq!(result.tints[&5], "0,0,0 0");
    }
}
