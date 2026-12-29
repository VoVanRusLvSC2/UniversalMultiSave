//! Match constructor origins to the map manifest and sibling source files.
//! A placed identity and a reconstructed bounding box are different claims.
//! In particular an unknown ID cannot become a placed handle by accident.
use super::readers::Shape;
use crate::{tokens, transfer::Names};
use std::collections::{BTreeSet, HashSet};

const SURFACES: [&str; 5] = [
    "CameraSetBounds/3/1",
    "RegionPlayableMapSet/1/0",
    "TerrainShowRegion/2/0",
    "VisExploreArea/4/1",
    "VisRevealerCreate/2/1",
];

pub type Placed = (
    String,
    Vec<i64>,
    Vec<String>,
    Vec<String>,
    bool,
    Vec<String>,
    Vec<String>,
);

#[derive(Default)]
pub struct Unit {
    pub errors: bool,
    pub functions: Names,
    pub origins: Vec<Placed>,
    pub shapes: Vec<Shape>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Proof {
    Placed {
        computed: bool,
    },
    Scope(Vec<i64>),
    Private(String),
    Rectangle {
        known: Vec<i64>,
        surfaces: Vec<String>,
        witnesses: Vec<i64>,
    },
}

pub struct Claim<'a> {
    pub index: usize,
    pub path: &'a str,
    pub needs: Names,
    pub proof: Proof,
}

pub struct Project<'a> {
    sources: &'a [String],
    units: &'a [Unit],
    ids: HashSet<i64>,
    labels: Names,
    shadowed: Names,
    union_files: BTreeSet<usize>,
}

fn root(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap_or(path)
}

pub fn relevant(source: &str, placed: bool, mixed: bool) -> bool {
    source.contains("RegionRect")
        || source.contains("RegionCircle")
        || (placed && (source.contains("RegionFromName") || source.contains("RegionFromId")))
        || (mixed
            && SURFACES
                .iter()
                .any(|entry| source.contains(root_function(entry))))
}

fn root_function(signature: &str) -> &str {
    signature.split('/').next().unwrap_or(signature)
}

impl<'a> Project<'a> {
    pub fn new(sources: &'a [String], units: &'a [Unit], ids: HashSet<i64>, labels: Names) -> Self {
        assert_eq!(sources.len(), units.len());
        let mut union_files = BTreeSet::new();
        if sources.len() > 1
            && units
                .iter()
                .any(|u| u.shapes.iter().any(|s| s.1.starts_with("Union49:")))
        {
            for (i, s) in sources.iter().enumerate() {
                if tokens(s).any(|t| {
                    t.map_or(true, |token| {
                        matches!(
                            token.text,
                            "RegionRect" | "RegionCircle" | "Point" | "RegionAddRegion"
                        )
                    })
                }) {
                    union_files.insert(i);
                }
            }
        }
        let shadowed = units
            .iter()
            .flat_map(|u| u.functions.iter().cloned())
            .collect();
        Self {
            sources,
            units,
            ids,
            labels,
            shadowed,
            union_files,
        }
    }

    fn foreign(&self, i: usize, term: &str) -> bool {
        self.sources
            .iter()
            .enumerate()
            .any(|(j, body)| i != j && body.contains(term))
    }

    fn placed(&self, i: usize, row: &'a Placed) -> Option<Claim<'a>> {
        let (key, used, named, helpers, computed, needs, policy) = row;
        if self.ids.is_empty()
            || used.iter().any(|id| !self.ids.contains(id))
            || ((!named.is_empty() || *computed)
                && (self.shadowed.contains("RegionFromName")
                    || self.labels.is_empty()
                    || named.iter().any(|s| !self.labels.contains(s))))
            || self.foreign(i, root(key))
            || helpers.iter().any(|helper| self.foreign(i, helper))
        {
            return None;
        }
        let proof = match policy.as_slice() {
            [] => Proof::Placed {
                computed: *computed,
            },
            [tag] if tag == "whole" => Proof::Scope(
                used.iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
            ),
            _ => return None,
        };
        Some(Claim {
            index: i,
            path: key,
            needs: needs.iter().cloned().collect(),
            proof,
        })
    }

    fn safe_native(&self, name: &str) -> bool {
        !self.shadowed.contains(name)
            && !self
                .units
                .iter()
                .zip(self.sources)
                .any(|(u, src)| u.errors && src.contains(name))
    }

    fn mixed(&self, key: &str, list: &str, needs: &mut Names) -> Option<Proof> {
        let mut known = vec![];
        let mut witnesses = BTreeSet::new();
        for token in list.split(',') {
            let id = token.parse::<i64>().ok()?;
            if self.ids.contains(&id) {
                known.push(id);
            } else {
                witnesses.insert(id);
            }
        }
        if known.is_empty() || !self.safe_native("RegionRect") || !self.safe_native("RegionFromId")
        {
            return None;
        }
        if !witnesses.is_empty() {
            // A constructor witness only covers a direct field. Ordered known
            // IDs must stay intact for an ordinary, fully resolved recipe.
            if key.contains('.') {
                return None;
            }
            known.sort_unstable();
            known.dedup();
        }
        let mut surfaces = vec![];
        for signature in SURFACES {
            if needs.remove(signature) {
                if !self.safe_native(root_function(signature)) {
                    return None;
                }
                surfaces.push(signature.to_string());
            }
        }
        surfaces.sort();
        Some(Proof::Rectangle {
            known,
            surfaces,
            witnesses: witnesses.into_iter().collect(),
        })
    }

    fn shape(&self, i: usize, row: &'a Shape) -> Option<Claim<'a>> {
        let (key, kind, reads) = row;
        let mut needs = reads.iter().cloned().collect();
        let proof = if let Some(list) = kind.strip_prefix("MixedRect49:") {
            if self.foreign(i, key.split('.').next()?) {
                return None;
            }
            self.mixed(key, list, &mut needs)?
        } else {
            if (kind.starts_with("Union49:") && self.union_files.iter().any(|j| *j != i))
                || self.foreign(i, root(key))
            {
                return None;
            }
            Proof::Private(kind.clone())
        };
        Some(Claim {
            index: i,
            path: key,
            needs,
            proof,
        })
    }

    pub fn claims(&self) -> impl Iterator<Item = Claim<'a>> + '_ {
        let files = self.units.iter().enumerate().filter(|(_, u)| !u.errors);
        let placed = files
            .clone()
            .flat_map(move |(i, u)| u.origins.iter().filter_map(move |p| self.placed(i, p)));
        let private =
            files.flat_map(move |(i, u)| u.shapes.iter().filter_map(move |p| self.shape(i, p)));
        placed.chain(private)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn named() -> Unit {
        let row = (
            "state[1].area".into(),
            vec![1],
            vec!["Zone".into()],
            vec!["helper".into()],
            true,
            vec!["read/1/0".into()],
            vec![],
        );
        Unit {
            origins: vec![row],
            ..Unit::default()
        }
    }

    #[test]
    fn foreign_origin_and_shadowed_names_never_become_permanent() {
        let units = [named(), Unit::default()];
        for (src, count) in [("", 1), ("helper()", 0), ("state[3]", 0)] {
            let sources = ["RegionFromName".into(), src.into()];
            let p = Project::new(&sources, &units, [1].into(), ["Zone".into()].into());
            assert_eq!(p.claims().count(), count);
        }
        let sources = ["RegionFromName".into(), String::new()];
        assert_eq!(
            Project::new(&sources, &units, [2].into(), ["Zone".into()].into())
                .claims()
                .count(),
            0
        );
        let mut units = units;
        units[1].functions.insert("RegionFromName".into());
        assert_eq!(
            Project::new(&sources, &units, [1].into(), ["Zone".into()].into())
                .claims()
                .count(),
            0
        );
    }

    #[test]
    fn mixed_rectangle_keeps_surface_effects_and_unknown_ids_separate() {
        let mut units = [Unit::default(), Unit::default()];
        let sources = ["RegionRect".into(), "VisExploreArea".into()];
        for k in ["box", "s.box"] {
            units[0].shapes.push((
                k.into(),
                "MixedRect49:3,2,1,1".into(),
                vec!["VisExploreArea/4/1".into(), "read/1/0".into()],
            ));
        }
        let project = Project::new(&sources, &units, [1, 3].into(), Names::new());
        let mut rows = project.claims();
        let claim = rows.next().unwrap();
        assert_eq!(claim.needs, Names::from(["read/1/0".into()]));
        assert_eq!(
            claim.proof,
            Proof::Rectangle {
                known: vec![1, 3],
                surfaces: vec!["VisExploreArea/4/1".into()],
                witnesses: vec![2]
            }
        );
        assert!(rows.next().is_none());
        drop(rows);
        let mut full = Project::new(&sources, &units, [1, 2, 3].into(), Names::new());
        assert_eq!(
            full.claims().next().unwrap().proof,
            Proof::Rectangle {
                known: vec![3, 2, 1, 1],
                surfaces: vec!["VisExploreArea/4/1".into()],
                witnesses: vec![]
            }
        );
        full.shadowed.insert("VisExploreArea".into());
        assert_eq!(full.claims().count(), 0);
    }
}
