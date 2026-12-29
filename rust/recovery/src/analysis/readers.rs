//! Infer read-only region arguments over the complete set of map and imported
//! definitions. A name match cannot certify a shadowed or overloaded native.
use super::{input, literal, Analysis};
use crate::{Failure, Scalar};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{inventory::readers, transfer::Names};

pub use readers::Definition;

impl Analysis<'_> {
    pub fn map_readers(&mut self, definitions: Vec<Definition>) -> Result<Names, Failure> {
        let inherited = readers::STOCK
            .into_iter()
            .chain(readers::DIRECT)
            .chain(readers::GEOMETRY)
            .map(String::from)
            .collect();
        self.region_readers(definitions, inherited)
    }

    pub fn region_readers(
        &mut self,
        functions: Vec<Definition>,
        mut inherited: Names,
    ) -> Result<Names, Failure> {
        let mut names = vec![];
        let mut count = HashMap::<_, usize>::new();
        for f in &functions {
            *count.entry(f.name.as_str()).or_default() += 1;
            names.push(f.name.clone());
        }
        let mut requests = HashMap::new();
        for f in &functions {
            let Some((kind, args, body)) = &f.declaration else {
                continue;
            };
            let name = &f.name;
            if count[name.as_str()] != 1 {
                continue;
            }
            let src = format!("{kind} {name}({args}){{\n{body}\n}}");
            let raw = self.result("umsRegionReaders", &[Scalar::Text(input(src))])?;
            let needs: HashMap<String, Vec<String>> =
                serde_json::from_value(raw).map_err(|e| Failure::Query(e.to_string()))?;
            requests.extend(needs);
        }
        // Geometry natives seed the fixed point even in a standalone library
        // audit. Only export inherited or locally defined reader signatures.
        let mut implicit = vec![];
        for key in readers::GEOMETRY {
            if !count.contains_key(key.split('/').next().unwrap()) && inherited.insert(key.into()) {
                implicit.push(key);
            }
        }
        let mut proven = readers::readers(inherited, &names, requests);
        for key in implicit {
            proven.remove(key);
        }
        Ok(proven)
    }
    pub fn local_shapes(
        &mut self,
        parts: (&str, &str, &str),
        names: Vec<String>,
        allowed: Option<Names>,
        forwarded: BTreeMap<String, String>,
    ) -> Result<HashMap<String, String>, Failure> {
        let (declarations, init, body) = parts;
        if names.is_empty()
            || (forwarded.is_empty()
                && !body.contains("RegionCircle")
                && !body.contains("RegionRect"))
        {
            return Ok(HashMap::new());
        }
        let src = format!("bool ShapeWorker(){{\n{declarations}\n{init}\n{body}\n}}");
        let mut proven: Vec<_> = allowed.map_or_else(
            || readers::GEOMETRY.iter().map(|s| s.to_string()).collect(),
            |set| set.into_iter().collect(),
        );
        proven.sort();
        let raw = self.result(
            "umsLocalShapes",
            &[
                Scalar::Text(input(src)),
                Scalar::Text(literal(&json!(names))),
                Scalar::Text(literal(&json!(proven))),
                Scalar::Text(literal(&json!(forwarded))),
            ],
        )?;
        serde_json::from_value(raw).map_err(|e| Failure::Query(e.to_string()))
    }
}
