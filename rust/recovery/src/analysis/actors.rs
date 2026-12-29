//! Resolve one owning include, then inspect the map and its worker bodies
//! together. A worker can invalidate an otherwise complete constructor proof.
use super::{input, Analysis, Failure, Scalar};
use serde_json::Value;
use std::collections::BTreeMap;
use ums_galaxy::{
    positions::Positions,
    presentation::actors::{self, Batch, Evidence, Installation, Names, Origin, Update},
    storage::Field,
    transfer::registry::layout::declaration,
};

fn bad() -> Failure {
    Failure::Query("Malformed actor evidence".into())
}
fn number(s: &str) -> Option<usize> {
    s.parse().ok()
}

impl Analysis<'_> {
    fn actor_facts(&mut self, source: &str) -> Result<Option<Evidence>, Failure> {
        let parsed = input(source.to_owned());
        let positions = Positions::new(&parsed);
        let Some(data) = self.request("umsActorOwners", &[Scalar::Text(parsed)])? else {
            return Ok(None);
        };
        let (writes, hooks, invalid): (Vec<Value>, _, _) =
            serde_json::from_str(&data).map_err(|_| bad())?;
        let mut origins = vec![];
        for row in writes {
            let Value::Array(mut v) = row else {
                return Err(bad());
            };
            let host = if v.len() == 5 {
                Some(serde_json::from_value(v.pop().unwrap()).map_err(|_| bad())?)
            } else {
                None
            };
            let (key, pos, func, covered) =
                serde_json::from_value(Value::Array(v)).map_err(|_| bad())?;
            origins.push(Origin {
                key,
                write: (pos, func),
                covered,
                host,
            });
        }
        Ok(Some(Evidence {
            positions,
            origins,
            hooks,
            invalid,
        }))
    }

    fn actor_plan(
        &mut self,
        source: String,
        runtime: String,
        candidates: Names,
    ) -> Result<Option<Update>, Failure> {
        if candidates.is_empty() || source.contains("UMSV47_") || runtime.contains("UMSV47_") {
            return Ok(None);
        }
        let Some(map) = self.actor_facts(&source)? else {
            return Ok(None);
        };
        let Some(workers) = self.actor_facts(&runtime)? else {
            return Ok(None);
        };
        actors::rewrite(source, runtime, candidates, map, workers).map_err(Failure::InvalidPlan)
    }

    pub fn include_actors(
        &mut self,
        sources: Vec<String>,
        runtime: String,
        fields: Vec<String>,
    ) -> Result<Option<(usize, Update)>, Failure> {
        let mut candidates = fields.iter().map(|s| declaration(s)).collect::<Names>();
        if runtime.contains("DataTableSetActor")
            || sources.iter().any(|s| s.contains("DataTableSetActor"))
        {
            candidates.insert("@table".into());
        }
        if candidates.is_empty() {
            return Ok(None);
        }
        let mut owners = sources
            .into_iter()
            .enumerate()
            .filter(|(_, s)| actors::provider(s));
        let Some((index, source)) = owners.next() else {
            return Ok(None);
        };
        if owners.next().is_some() {
            return Ok(None);
        }
        Ok(self
            .actor_plan(source, runtime, candidates)?
            .map(|result| (index, result)))
    }

    pub fn map_actors(
        &mut self,
        files: &[String],
        code: String,
        runtime: String,
        original: &str,
        sizes: Vec<(String, i32)>,
        repaint: &str,
    ) -> Result<Option<Update>, Failure> {
        if (!original.contains("libNtve_gf_ActorLastCreated")
            && !original.contains("ActorFromDoodad"))
            || code.contains("UMSV47_")
            || runtime.contains("UMSV47_")
            || files
                .iter()
                .any(|s| s.contains("void UMSV47_DataTableSetActor("))
        {
            return Ok(None);
        }
        let base = code.find("void libA55E0401_InitLib (").unwrap_or(0);
        let Some(at) = ["// Global Structures", "// Global Variables"]
            .iter()
            .filter_map(|s| code[base..].find(s))
            .min()
        else {
            return Ok(None);
        };
        let (header, tail) = code.split_at(base + at);
        let mut candidates = Names::new();
        let fields = self
            .declarations(original, sizes, false, true)?
            .ok_or_else(bad)?;
        for (path, kind, _) in fields {
            if kind != "actor" {
                continue;
            }
            let root = path.split(['[', '.']).next().unwrap();
            if !files.iter().any(|s| s.contains(root)) {
                candidates.insert(declaration(&path));
            }
        }
        // A static repaint recipe already reconstructs these exact slots.
        // Installing an independent live journal would keep stale actor IDs
        // after repaint and allocate a second set of unused runtime tables.
        if !candidates.is_empty() && !repaint.is_empty() {
            let transformed = format!("{code}\n{runtime}");
            let claims = ums_galaxy::markers::owners::Inputs {
                original,
                transformed: &transformed,
                repaint,
                ..Default::default()
            }
            .classify(Default::default());
            candidates.retain(|family| !claims.owners.contains_key(family));
        }
        if tail.contains("DataTableSetActor") || runtime.contains("DataTableSetActor") {
            candidates.insert("@table".into());
        }
        let prefix = "include \"TriggerLibs/NativeLib\"";
        let Some(mut out) = self.actor_plan(format!("{prefix}\n{tail}"), runtime, candidates)?
        else {
            return Ok(None);
        };
        let body = out.source.strip_prefix(prefix).ok_or_else(bad)?;
        out.source = format!("{header}{body}");
        Ok(Some(out))
    }

    pub fn actor_batches(
        &mut self,
        mut files: Vec<String>,
        runtime: &str,
        code: &str,
        rows: &[Field],
    ) -> Result<Vec<(usize, Installation)>, Failure> {
        let mut grids = BTreeMap::new();
        let mut counts = BTreeMap::new();
        for (path, kind, axes) in rows {
            if path.contains('.') {
                continue;
            }
            let name = path.split('[').next().unwrap();
            match (kind.as_str(), axes.as_slice()) {
                ("actor", [(_, a), (_, b)]) => {
                    if let (Some(z), Some(n)) = (number(a), number(b)) {
                        grids.insert(name, (z, n));
                    }
                }
                ("int", [(_, a)]) if declaration(path) == format!("{name}[]") => {
                    if let Some(z) = number(a) {
                        counts.insert(name, z);
                    }
                }
                _ => (),
            }
        }
        let mut installed = vec![];
        if grids.is_empty() {
            return Ok(installed);
        }
        for index in 0..files.len() {
            let source = &files[index];
            if !source.contains("libNtve_gf_CreateActorAtPoint")
                || !grids.keys().any(|g| source.contains(g))
            {
                continue;
            }
            let parsed = input(source.clone());
            let positions = Positions::new(&parsed);
            let Some(data) = self.request("umsActorBatches", &[Scalar::Text(parsed)])? else {
                continue;
            };
            let mut proof = crate::parse::decode(&data)?;
            let name = |key: &str| proof[key].as_str().map(str::to_owned).ok_or_else(bad);
            let batch = Batch {
                field: name("field")?,
                counter: name("count")?,
                store: name("storeName")?,
                recipes: serde_json::from_value(proof["batches"].take()).map_err(|_| bad())?,
            };
            let Some(&(zones, width)) = grids.get(batch.field.as_str()) else {
                continue;
            };
            if counts.get(batch.counter.as_str()) != Some(&zones) {
                continue;
            }
            let modifies = |s: &str| batch.conflicts(s);
            if modifies(code)
                || modifies(runtime)
                || files
                    .iter()
                    .enumerate()
                    .any(|(i, f)| i != index && modifies(f))
            {
                continue;
            }
            if let Some(plan) = batch
                .install(source, &positions, zones, width)
                .map_err(Failure::InvalidPlan)?
            {
                files[index] = plan.source.clone();
                installed.push((index, plan));
            }
        }
        Ok(installed)
    }
}
