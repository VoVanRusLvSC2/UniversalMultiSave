//! Project-level region ownership. Keep positions file-local while checking
//! readers against the complete transitive set of map and imported functions.
use super::{decode, invalid, Analysis, Failure, Value};
use crate::projection::{name, rows};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{
    inventory::{
        origins::{self, Project, Proof, Unit},
        readers::{self, Forwarded},
        region_keys::Startup,
    },
    transfer::Names,
};

type Rectangle = (Vec<i64>, Vec<String>, Vec<i64>);
type Argument = (String, String, Vec<String>);
#[derive(Default)]
pub struct Regions {
    pub placed: BTreeSet<String>,
    pub computed: Vec<(usize, String)>,
    pub scope: BTreeMap<String, Vec<i64>>,
    pub private: BTreeMap<String, String>,
    pub rectangles: BTreeMap<String, Rectangle>,
    pub forwarded: Vec<Forwarded>,
    pub startup: Vec<Startup>,
    pub moving: BTreeSet<String>,
    pub arguments: Vec<Argument>,
}

fn optional_rows<'a>(tree: &'a Value, key: &str) -> Result<&'a [Value], Failure> {
    if tree.get(key).is_none() {
        Ok(&[])
    } else {
        rows(tree, key)
    }
}

fn strings(v: &Value) -> Result<Vec<String>, Failure> {
    serde_json::from_value(v.clone()).map_err(|e| Failure::Query(e.to_string()))
}

fn unit(tree: &Value, placed: bool) -> Result<Unit, Failure> {
    let mut data = Unit {
        errors: !rows(tree, "errors")?.is_empty(),
        ..Default::default()
    };
    for f in rows(tree, "functions")? {
        data.functions.insert(name(&f[2])?);
    }
    if data.errors {
        return Ok(data);
    }
    if placed {
        for r in optional_rows(tree, "placedOrigins")? {
            let Some(cols) = r.as_array().filter(|v| (6..=7).contains(&v.len())) else {
                continue;
            };
            let Ok(ids) = serde_json::from_value(r[1].clone()) else {
                continue;
            };
            let policy = cols.get(6).map(name).transpose()?.into_iter().collect();
            data.origins.push((
                name(&r[0])?,
                ids,
                strings(&r[2])?,
                strings(&r[3])?,
                r[4].as_bool()
                    .ok_or_else(|| invalid("Invalid placed lookup"))?,
                strings(&r[5])?,
                policy,
            ));
        }
    }
    for shape in optional_rows(tree, "privateShapes")? {
        data.shapes
            .push((name(&shape[0])?, name(&shape[1])?, strings(&shape[2])?));
    }
    Ok(data)
}

impl Analysis<'_> {
    pub fn region_units(&self, sources: &[String], placed: bool) -> Result<Vec<Unit>, Failure> {
        let mixed = placed && sources.iter().any(|s| s.contains("RegionRect"));
        let mut parser = self.project_session()?;
        sources
            .iter()
            .map(|s| {
                if !origins::relevant(s, placed, mixed) {
                    return Ok(Unit::default());
                }
                let tree = decode(&parser.tree(self.cache, self.policy, s.clone())?)?;
                unit(
                    &tree,
                    placed && (s.contains("RegionFromId") || s.contains("RegionFromName")),
                )
            })
            .collect()
    }

    pub fn project_regions(
        &mut self,
        sources: &[String],
        ids: &[i32],
        labels: &[String],
        shared: &Names,
        definitions: Vec<readers::Definition>,
    ) -> Result<Regions, Failure> {
        let mut result = Regions::default();
        let units = self.region_units(sources, !ids.is_empty())?;
        let project = Project::new(
            sources,
            &units,
            ids.iter().copied().map(i64::from).collect(),
            labels.iter().cloned().collect(),
        );
        let whole = readers::whole_map(
            &definitions
                .iter()
                .map(|d| d.name.clone())
                .collect::<Vec<_>>(),
        );
        let geometry = sources
            .iter()
            .any(|s| s.contains("RegionRect") || s.contains("RegionCircle"));
        let known = if geometry || project.claims().any(|c| !c.needs.is_empty()) {
            self.map_readers(definitions)?
        } else {
            Names::new()
        };
        for c in project.claims().filter(|c| c.needs.is_subset(&known)) {
            let path = c.path.to_owned();
            match c.proof {
                Proof::Placed { computed } => {
                    result.placed.insert(path.clone());
                    if computed {
                        result.computed.push((c.index, path));
                    }
                }
                Proof::Scope(ids) => {
                    if whole {
                        result.scope.insert(path, ids);
                    }
                }
                Proof::Private(kind) => {
                    result.private.insert(path, kind);
                }
                Proof::Rectangle {
                    known,
                    surfaces,
                    witnesses,
                } => {
                    result.rectangles.insert(path, (known, surfaces, witnesses));
                }
            }
        }
        if geometry {
            let closure = self.project_tree(&sources.join("\n"))?;
            if rows(&closure, "errors")?.is_empty() {
                result.complete(&closure, shared, &known)?;
            }
        }
        Ok(result)
    }
}

impl Regions {
    fn complete(&mut self, tree: &Value, shared: &Names, known: &Names) -> Result<(), Failure> {
        let anchors = optional_rows(tree, "startupRegions")?;
        let roots = anchors
            .iter()
            .map(|r| name(&r[0]))
            .collect::<Result<_, _>>()?;
        let mut args = vec![];
        for r in optional_rows(tree, "shapeArguments")? {
            args.push((name(&r[0])?, name(&r[1])?, strings(&r[2])?, strings(&r[3])?));
        }
        if !args.is_empty() {
            self.forwarded =
                readers::forwarded(unit(tree, false)?.shapes, &roots, args, shared, known);
            for (alias, kind, _, origins) in &self.forwarded {
                for path in origins.iter().chain([alias]) {
                    self.private.insert(path.clone(), kind.clone());
                }
            }
        }
        // Never allocate both a private geometry record and a startup ordinal.
        for r in anchors {
            let path = name(&r[0])?;
            if r[2] == false {
                self.moving.insert(path.clone());
            }
            if !self.private.contains_key(&path)
                && !["UMSW_", "uwRegionCursor", "uwRecentRegionKey"]
                    .iter()
                    .any(|s| path.contains(s))
            {
                self.startup.push((path, name(&r[1])?));
            }
        }
        self.startup.sort();
        if !anchors.is_empty() {
            for r in optional_rows(tree, "regionArguments")? {
                self.arguments
                    .push((name(&r[0])?, name(&r[1])?, strings(&r[2])?));
            }
        }
        Ok(())
    }
}
