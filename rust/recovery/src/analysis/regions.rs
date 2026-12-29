//! Link registrations across map components before emitting any observer.
//! Checking the creator against the original file alone would miss uses in
//! libraries. Checking it against its own registration would reject safe code.
use super::{input, invalid, literal, triggers::Startup, Analysis};
use crate::{Failure, Scalar};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use ums_galaxy::{
    source::{self, View},
    transfer::listeners::{
        discovery::{Kind, RegistrationSource, EVENT},
        Local,
    },
};

use ums_galaxy::transfer::listeners::{
    observation::{self, Changes, Component},
    ownership::{self, Inventory},
    replay::Batch,
    Callbacks, Union,
};

#[derive(Default)]
pub struct Discovered {
    pub records: Vec<(usize, usize, String, String)>,
    pub batches: Vec<Batch>,
    pub regions: Vec<(String, String)>,
}

impl Analysis<'_> {
    fn owners(&mut self, source: String) -> Result<Callbacks, Failure> {
        let result = self.startup(
            source,
            Startup {
                replacement_owners: true,
                ..Default::default()
            },
        )?;
        let map = result["triggers"]
            .as_object()
            .ok_or_else(|| invalid("Invalid permanent trigger table"))?;
        let mut proven = vec![];
        // preserve_order in serde_json keeps authored InitMap allocation order.
        for (name, row) in map {
            if let Some([Value::String(callback), Value::Array(events)]) =
                row.as_array().map(Vec::as_slice)
            {
                if events.is_empty() && !callback.is_empty() {
                    proven.push((name.clone(), callback.clone()))
                }
            }
        }
        Ok(proven)
    }
    pub fn region_batches(
        &mut self,
        mut inventory: Inventory,
        sources: &[String],
        candidates: BTreeSet<usize>,
    ) -> Result<Discovered, Failure> {
        let mut out = Discovered::default();
        for index in candidates {
            let source = sources
                .get(index)
                .ok_or_else(|| invalid("Missing region batch source"))?;
            let others: Vec<_> = sources
                .iter()
                .enumerate()
                .filter_map(|(i, s)| (i != index).then_some(s.as_str()))
                .collect();
            // The unsealed inventory and replay proof share a syntax tree.
            // Retaining the source in each JSON row scales quadratically.
            let args = [
                Scalar::Text(input(source.clone())),
                Scalar::Text("spans".into()),
            ];
            let raw = self.result("umsRegionBatches", &args)?;
            let Scalar::Text(text) = &args[0] else {
                unreachable!()
            };
            let mut view = None;
            let rows = raw
                .as_array()
                .ok_or_else(|| invalid("Missing region batch recipes"))?;
            for row in rows {
                let Some([Value::String(owner), line, ops, span @ ..]) =
                    row.as_array().map(Vec::as_slice)
                else {
                    return Err(invalid("Invalid region batch inventory"));
                };
                let number = |v: &Value| {
                    v.as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| invalid("Invalid region coordinate"))
                };
                out.records.push((
                    index,
                    number(line)?,
                    owner.clone(),
                    ums_galaxy::transfer::ascii_json(ops),
                ));
                if span.is_empty() {
                    continue;
                }
                let [start, end] = span else {
                    return Err(invalid("Invalid region block coordinates"));
                };
                let ops: Vec<Vec<String>> = serde_json::from_value(ops.clone())
                    .map_err(|e| Failure::Query(e.to_string()))?;
                let Some(plan) = inventory.candidate(&ops, &others) else {
                    continue;
                };
                let closure = view
                    .get_or_insert_with(|| RegistrationSource::new(text))
                    .without_block(number(start)?, number(end)?, &others)
                    .ok_or_else(|| invalid("Invalid region block span"))?;
                let raw = self.result(
                    "umsDefinedFunctions",
                    &[Scalar::Text(input(closure.clone()))],
                )?;
                if raw.is_null() {
                    continue;
                }
                let names: Vec<String> =
                    serde_json::from_value(raw).map_err(|e| Failure::Query(e.to_string()))?;
                if !ownership::unshadowed(&names) {
                    continue;
                }
                let Some(handlers) = inventory.commit(&plan, self.owners(closure)?) else {
                    continue;
                };
                out.regions.extend(
                    plan.names
                        .into_iter()
                        .map(|name| (name, format!("Batch49:{}", plan.guard))),
                );
                out.batches.push(Batch {
                    guard: plan.guard,
                    ops,
                    handlers,
                });
            }
        }
        Ok(out)
    }
    pub fn observe_regions(
        &mut self,
        texts: &[String],
        plans: &[Batch],
        unions: &[(String, Union)],
        circles: &HashSet<String>,
    ) -> Result<Changes, Failure> {
        if texts.iter().any(|text| !observation::eligible(text)) {
            return Ok(Changes::default());
        }
        let Some(targets) = observation::targets(plans, unions, circles) else {
            return Ok(Changes::default());
        };
        let mut units = vec![];
        for text in texts {
            let mut calls = HashSet::new();
            if text.contains(observation::EVENT)
                && targets.iter().any(|handler| text.contains(handler))
            {
                let rows = self.calls(
                    text.clone(),
                    vec![observation::EVENT.into(), observation::WRAPPED.into()],
                    false,
                )?;
                let Some(locations) = rows.as_array() else {
                    return Ok(Changes::default());
                };
                for site in locations {
                    let Some(start) = site[0].as_u64().and_then(|v| usize::try_from(v).ok()) else {
                        return Ok(Changes::default());
                    };
                    if !calls.insert(start) {
                        return Ok(Changes::default());
                    }
                }
            }
            units.push(Component {
                source: text,
                calls,
            });
        }
        observation::observe(&units, plans, unions, &targets).map_err(Failure::Query)
    }
}

type Site = (String, String, String, String, usize, usize);

#[derive(Default)]
pub struct Registrations {
    pub local: Vec<(String, Local)>,
    pub unions: Vec<(String, Union)>,
}

impl Analysis<'_> {
    pub fn region_listeners(
        &mut self,
        inventory: Inventory,
        sources: &[String],
        startup: &HashMap<String, String>,
        candidates: &[Vec<String>],
    ) -> Result<Registrations, Failure> {
        if candidates.len() != sources.len() {
            return Err(invalid("Missing region component"));
        }
        let mut out = Registrations::default();
        for (i, (src, names)) in sources.iter().zip(candidates).enumerate() {
            if !src.contains(EVENT) {
                continue;
            }
            let local = src.contains("RegionRect") && !src.contains("DataTableClear");
            if !local && names.is_empty() {
                continue;
            }
            let others: Vec<_> = sources
                .iter()
                .enumerate()
                .filter_map(|(j, s)| (j != i).then_some(s.as_str()))
                .collect();
            let text = source::mask(src, View::Recovery);
            let mut view = None;
            for kind in [Kind::Local, Kind::Union] {
                let raw = match kind {
                    Kind::Local if local => {
                        self.result("umsLocalListeners", &[Scalar::Text(text.clone())])?
                    }
                    Kind::Union if !names.is_empty() => self.result(
                        "umsUnionListeners",
                        &[
                            Scalar::Text(text.clone()),
                            Scalar::Text(literal(&json!(names))),
                        ],
                    )?,
                    _ => continue,
                };
                let sites: Vec<Site> =
                    serde_json::from_value(raw).map_err(|e| Failure::Query(e.to_string()))?;
                for (key, second, third, direction, start, end) in sites {
                    let (handler, part) = match kind {
                        Kind::Local => (second, third),
                        Kind::Union => (third, second),
                    };
                    if !inventory.isolated(kind, &key, &handler, &others) {
                        continue;
                    }
                    let Some(rest) = view
                        .get_or_insert_with(|| RegistrationSource::new(&text))
                        .without(start, end, &others)
                    else {
                        continue;
                    };
                    let Some((_, callback)) = self
                        .owners(rest)?
                        .into_iter()
                        .find(|(name, _)| name == &handler)
                    else {
                        continue;
                    };
                    match kind {
                        Kind::Local => out.local.push((key, (handler, callback, part, direction))),
                        Kind::Union if names.contains(&key) => {
                            if let Some(recipe) = startup.get(&key) {
                                out.unions.push((
                                    key,
                                    (handler, callback, direction, recipe.clone(), part),
                                ));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(out)
    }
}
