//! Project-level region ownership. Keep positions file-local while checking
//! readers against the complete transitive set of map and imported functions.
use super::{decode, invalid, Analysis, Failure, Value};
use crate::projection::{name, rows};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{
    effects::{Effects, Summary},
    inventory::{
        origins::{self, Project, Proof, Unit},
        readers::{self, Forwarded},
        region_keys::Startup,
    },
    source::ScalarText,
    transfer::{
        listeners::{discovery::EVENT, ownership::Inventory},
        Names,
    },
};

type Rectangle = (Vec<i64>, Vec<String>, Vec<i64>);
type Argument = (String, String, Vec<String>);
#[derive(Default)]
pub struct Regions {
    pub batches: super::regions::Discovered,
    pub listeners: super::regions::Registrations,
    pub readers: Names,
    pub families: Vec<(String, Vec<String>)>,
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

#[derive(Default)]
pub struct Graph {
    pub definitions: Vec<readers::Definition>,
    pub functions: Vec<Summary>,
}

impl Graph {
    pub fn add(
        &mut self,
        name: &str,
        kind: &str,
        args: &str,
        body: &str,
        calls: &[(String, usize)],
        waits: bool,
    ) {
        self.definitions.push(readers::Definition {
            name: name.into(),
            declaration: args
                .contains("region")
                .then(|| (kind.into(), args.into(), body.into())),
        });
        self.functions.push((
            name.into(),
            calls.iter().map(|(target, _)| target.clone()).collect(),
            waits,
        ));
    }
}

impl Analysis<'_> {
    /// An alias captured by a union listener must have no unproven readers.
    /// Keep candidates indexed by source, even for files without listeners.
    pub fn owned_listeners(
        &mut self,
        inv: Inventory,
        sources: &[String],
        startup: &std::collections::HashMap<String, String>,
        readers: &Names,
    ) -> Result<super::regions::Registrations, Failure> {
        let mut candidates = Vec::with_capacity(sources.len());
        let mut parser = self.project_session()?;
        for src in sources {
            let mut names = vec![];
            if !startup.is_empty() && src.contains(EVENT) && src.contains("RegionAddRegion") {
                let tree = decode(&parser.tree(self.cache, self.policy, src.clone())?)?;
                for shape in unit(&tree, false)?.shapes {
                    if inv
                        .union_reads(&shape)
                        .is_some_and(|needs| needs.is_subset(readers))
                    {
                        names.push(shape.0);
                    }
                }
            }
            candidates.push(names);
        }
        self.region_listeners(inv, sources, startup, &candidates)
    }

    fn region_functions(
        &self,
        sources: &[String],
        effects: &Effects,
        graph: &mut Graph,
    ) -> Result<(), Failure> {
        let mut parser = self.project_session()?;
        // Never join text before resolving declaration spans. A library may
        // shadow a native name even when it takes no region arguments.
        for source in sources.iter().filter(|s| s.contains('{')) {
            let syntax = parser.syntax(self.cache, self.policy, source)?;
            let view = ScalarText::new(source);
            for f in effects
                .functions(source, syntax)
                .map_err(Failure::InvalidPlan)?
            {
                graph.add(
                    &f.name,
                    &f.kind,
                    view.slice(f.arguments.0, f.arguments.1),
                    view.slice(f.body.0, f.body.1),
                    &f.calls,
                    !f.waits.is_empty(),
                );
            }
        }
        Ok(())
    }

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
        effects: &Effects,
        mut graph: Graph,
    ) -> Result<Regions, Failure> {
        let mut result = Regions::default();
        let units = self.region_units(sources, !ids.is_empty())?;
        let project = Project::new(
            sources,
            &units,
            ids.iter().copied().map(i64::from).collect(),
            labels.iter().cloned().collect(),
        );
        let geometry = sources
            .iter()
            .any(|s| s.contains("RegionRect") || s.contains("RegionCircle"));
        let events = sources
            .iter()
            .any(|s| s.contains("TriggerAddEventUnitRegion"));
        let resolve = geometry
            || events
            || project
                .claims()
                .any(|c| !c.needs.is_empty() || matches!(c.proof, Proof::Scope(_)));
        if resolve {
            self.region_functions(sources, effects, &mut graph)?;
        }
        let whole = readers::whole_map(
            &graph
                .definitions
                .iter()
                .map(|d| d.name.clone())
                .collect::<Vec<_>>(),
        );
        let known = if resolve {
            self.map_readers(graph.definitions)?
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
                let mut families = vec![];
                for f in optional_rows(&closure, "shapeFamilies")? {
                    families.push((
                        name(&f[0])?,
                        strings(&f[1])?,
                        strings(&f[2])?,
                        strings(&f[3])?,
                    ));
                }
                if !families.is_empty() {
                    result.families = readers::closed(
                        families,
                        graph.functions,
                        effects.wait_names().clone(),
                        &self.frontend.sdk_functions()?,
                        &known,
                    );
                }
                result.complete(&closure, shared, &known)?;
            }
        }
        result.readers = known;
        Ok(result)
    }
}

impl Regions {
    /// Batch ordinals follow startup ordinals. Rebuild the listener inventory
    /// after assigning them so a second registration cannot claim a batch key.
    pub fn bind(
        &mut self,
        analysis: &mut Analysis<'_>,
        sources: &[String],
        fields: &[ums_galaxy::storage::Field],
    ) -> Result<(), Failure> {
        if !sources.iter().any(|s| s.contains(EVENT)) {
            return Ok(());
        }
        let inventory = |rows: &[Startup]| {
            Inventory::new(
                fields
                    .iter()
                    .map(|(path, kind, axes)| ums_galaxy::inventory::policy::Field {
                        path: path.clone(),
                        kind: kind.clone(),
                        axes: axes.clone(),
                    })
                    .collect(),
                self.private.keys().cloned().collect(),
                rows.iter().map(|r| r.0.clone()).collect(),
            )
        };
        let candidates = sources
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.contains(EVENT) && (s.contains("RegionRect") || s.contains("RegionCircle"))
            })
            .map(|(i, _)| i)
            .collect();
        self.batches = analysis.region_batches(inventory(&self.startup), sources, candidates)?;
        self.startup.extend(self.batches.regions.iter().cloned());
        let keys = self.startup.iter().cloned().collect();
        self.listeners =
            analysis.owned_listeners(inventory(&self.startup), sources, &keys, &self.readers)?;
        Ok(())
    }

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
