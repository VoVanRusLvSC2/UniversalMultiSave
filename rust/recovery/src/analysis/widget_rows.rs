//! Adapt typed Recovery facts to the common subscription, loop and layer planners.
//! Never infer a control type from a field name or a single array writer.
use super::{invalid, panels, Failure, Value};
use crate::projection::{name, number, rows};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ums_galaxy::{
    inventory::{
        factories::{Body, Recipe},
        widget_sites::{
            builders::{Builders, Output, Scope},
            dimensions::{self, Dimensions},
            fragment::Fragment,
            journals::{self, Journal, Profile},
            layers::{self, Argument, Family, Layer},
        },
    },
    transfer::{
        projection::Effects,
        registry::{
            layout::{Anchor, Broadcast, Window},
            subscriptions::{self, Binding, Events, Origin, Summary},
            Inventory, Registry,
        },
        Names,
    },
};
fn decode<T: serde_core::de::DeserializeOwned>(v: &Value) -> Result<T, Failure> {
    serde_json::from_value(v.clone())
        .map_err(|e| Failure::Query(format!("Invalid widget inventory: {e}")))
}
fn nonempty(v: &Value) -> Result<bool, Failure> {
    v.as_array()
        .map(|a| !a.is_empty())
        .or_else(|| v.as_bool())
        .ok_or_else(|| invalid("Invalid widget escape evidence"))
}
fn inventory(w: &Value) -> Result<Inventory, Failure> {
    let mut data = Inventory {
        sites: decode(&w["widgetOwners"])?,
        writes: decode(&w["invalidWrites"])?,
        destroyed: decode(&w["destroyed"])?,
        registrations: decode(&w["registrations"])?,
        ..Default::default()
    };
    for r in rows(w, "rawControls")? {
        data.native.push((number(&r[0])?, name(&r[1])?));
    }
    for r in rows(w, "relativeControls")? {
        data.anchors.push((number(&r[0])?, name(&r[1])?));
    }
    for r in rows(w, "windowEffects")? {
        data.layout.windows.push(Window {
            name: name(&r[0])?,
            count: number(&r[1])?,
            writes: decode(&r[2])?,
            children: nonempty(&r[3])?,
            escaped: nonempty(&r[4])?,
        });
    }
    for r in rows(w, "broadcasts")? {
        data.layout.broadcasts.push(Broadcast {
            name: name(&r["name"])?,
            kind: name(&r["kind"])?,
            chain: decode(&r["chain"])?,
        });
    }
    for r in rows(w, "linkedControls")? {
        data.layout.anchors.push(Anchor {
            site: number(&r[0])?,
            kind: name(&r[1])?,
            borrowers: decode(&r[3][0])?,
            copied: nonempty(&r[3][1])?,
        });
    }
    for r in rows(w, "unboundChildren")? {
        data.unbound.push((name(&r[0])?, number(&r[2])?));
    }
    for r in rows(w, "widgetRetirements")? {
        data.retirements.push((name(&r[0])?, name(&r[1])?));
    }
    Ok(data)
}
fn events(w: &Value) -> Result<Events, Failure> {
    let counts = |key| -> Result<HashMap<String, usize>, Failure> {
        let mut c = HashMap::new();
        for r in rows(w, key)? {
            *c.entry(name(r)?).or_default() += 1;
        }
        Ok(c)
    };
    Ok(Events {
        pointers: subscriptions::wildcards(
            decode(&w["subscriptionCounts"])?,
            decode(&w["pointerListeners"])?,
        )
        .into(),
        checks: counts("checkedListeners")?.into(),
        selections: counts("selectionChanged")?.into(),
        scalar: w["clicks"]
            .get(1)
            .map(decode)
            .transpose()?
            .unwrap_or_default(),
        indexed: decode(&w["indexedClicks"])?,
        reverse: decode(&w["reverseClicks"])?,
    })
}
/// A callback is only eligible if its constructor, local and every alias
/// belong to this include. Worker imports do not change the main registry.
pub(super) fn worker_profiles(
    w: &Value,
    borrowed: &Names,
    others: &[String],
) -> Result<Names, Failure> {
    if borrowed.is_empty() {
        return Ok(Names::new());
    }
    let mut data = inventory(w)?;
    let records = rows(w, "workerEffects")?;
    let workers = ums_galaxy::transfer::registry::cursor::Workers {
        borrowed: borrowed.clone(),
        invalid: data.writes.clone(),
        destroyed: data.destroyed.clone(),
        records: records
            .iter()
            .map(|r| Ok((name(&r[0])?, decode(&r[1])?)))
            .collect::<Result<_, Failure>>()?,
    };
    let (selected, types) = workers.select(&data.sites);
    data.native.extend(types);
    let registry = data.compile().map_err(Failure::InvalidPlan)?;
    let mut summaries = vec![];
    for idx in selected {
        let r = &records[idx];
        summaries.push(Summary {
            name: name(&r[0])?,
            makers: decode(&r[1])?,
            writes: decode(&r[2])?,
            callbacks: decode(&r[3])?,
            escaped: nonempty(&r[4])?,
            baseline: decode(&r[5])?,
        });
    }
    Ok(registry
        .claims(
            summaries,
            &events(w)?,
            &HashMap::new(),
            &others.join("\n"),
            None,
        )
        .into_iter()
        .filter(|c| c.private_worker())
        .map(|c| c.name)
        .collect())
}
#[derive(Default)]
pub struct Indexed {
    pub origins: HashMap<String, Origin>,
    pub bindings: HashMap<String, Binding>,
    pub windows: BTreeMap<String, String>,
}
pub(super) struct Evidence {
    registry: Registry,
    effects: HashMap<String, Effects>,
    origins: HashMap<String, Origin>,
    bindings: HashMap<String, Binding>,
    pointers: Names,
    windows: Names,
}
impl Evidence {
    pub fn read(w: &Value) -> Result<Self, Failure> {
        Self::scoped(w, "")
    }
    fn scoped(w: &Value, outside: &str) -> Result<Self, Failure> {
        let registry = inventory(w)?.compile().map_err(Failure::InvalidPlan)?;
        let events = events(w)?;
        let mut effects = HashMap::new();
        let mut summaries = vec![];
        let mut counts = HashMap::new();
        for r in rows(w, "controlEffects")? {
            *counts.entry(name(&r[0])?).or_insert(0usize) += 1;
        }
        for r in rows(w, "controlEffects")? {
            let key = name(&r[0])?;
            if counts[&key] != 1 {
                continue;
            }
            let profile = Effects {
                makers: decode(&r[1])?,
                writes: decode(&r[2])?,
                events: decode(&r[3])?,
                escapes: decode(&r[4])?,
                baseline: decode(&r[5])?,
            };
            summaries.push(Summary {
                name: key.clone(),
                makers: profile.makers.clone(),
                writes: profile.writes.clone(),
                callbacks: profile.events.iter().cloned().collect(),
                escaped: !profile.escapes.is_empty(),
                baseline: decode(&r[5])?,
            });
            effects.insert(key, profile);
        }
        let mut origins = HashMap::new();
        let mut pointers = Names::new();
        let mut bindings = HashMap::new();
        for c in registry.claims(
            summaries,
            &events,
            &HashMap::new(),
            outside,
            Some(&Names::new()),
        ) {
            if let Some(binding) = c.binding {
                bindings.insert(c.name.clone(), binding);
                pointers.insert(c.name.clone());
            }
            origins.insert(c.name, c.origin);
        }
        Ok(Self {
            registry,
            effects,
            origins,
            bindings,
            pointers,
            windows: panels::available(w, &[])?.into_keys().collect(),
        })
    }
    pub fn journals(
        &self,
        tree: &Value,
        plan: &Value,
        scope: &Scope,
        dims: &Dimensions,
        b: &mut Builders,
    ) -> Result<BTreeMap<String, String>, Failure> {
        let mut order = HashMap::new();
        for (i, r) in rows(&tree["state"], "globals")?.iter().enumerate() {
            order.insert(name(&r[0])?, i);
        }
        let mut ctx = journals::Scope {
            candidates: scope.candidates.clone(),
            counts: scope.counts.clone(),
            observed: scope.observed.clone(),
            order,
            assigned: b
                .windows
                .keys()
                .chain(b.registered.iter().map(|r| &r.0))
                .cloned()
                .collect(),
            profiles: self
                .origins
                .iter()
                .map(|(key, (native, writes, baseline))| {
                    (
                        key.clone(),
                        Profile {
                            native: native.clone(),
                            writes: writes.iter().cloned().collect(),
                            baseline: baseline.iter().cloned().collect(),
                        },
                    )
                })
                .collect(),
        };
        let mut markers = BTreeMap::new();
        for r in rows(plan, "journalRows")? {
            let journal = Journal {
                owner: name(&r[0])?,
                prefix: name(&r[1])?,
                low: decode(&r[2])?,
                high: decode(&r[3])?,
                rows: decode(&r[4])?,
            };
            let Some(recipe) = ctx.journal(&journal) else {
                continue;
            };
            let Some(members) = dimensions::loop_members(
                vec![(recipe.members, journal.low, journal.high)],
                vec![],
                dims,
                &scope.counts,
                &scope.observed,
            ) else {
                continue;
            };
            b.windows.insert(journal.owner.clone(), recipe.body);
            b.loops.insert(journal.owner.clone());
            b.registered.push((journal.owner, members));
            b.repairs.extend(recipe.fragments);
            markers.extend(recipe.markers);
        }
        Ok(markers)
    }

    pub fn layers(
        mut self,
        plan: &Value,
        scope: &Scope,
        dims: Dimensions,
        result: &mut Output,
        deferred: &mut BTreeSet<String>,
        mut project: impl FnMut(Fragment, &str) -> Result<Option<String>, Failure>,
    ) -> Result<Vec<layers::Child>, Failure> {
        let controls = self
            .origins
            .into_iter()
            .filter_map(|(key, (native, _, _))| {
                self.effects.remove(&key).map(|p| (key, (native, p)))
            })
            .collect();
        let mut ctx = layers::Scope {
            registry: &self.registry,
            dims,
            observed: scope.observed.clone(),
            counts: scope.counts.clone(),
            windows: self.windows,
            pointers: self.pointers,
            controls,
            occupied: result
                .recipes
                .iter()
                .map(|r| r.name.clone())
                .chain(result.repairs.iter().map(|r| r.0.clone()))
                .collect(),
            parents_with_members: result
                .recipes
                .iter()
                .filter(|r| !r.members.is_empty())
                .map(|r| r.name.clone())
                .collect(),
        };
        let mut children = vec![];
        let mut unique = Names::new();
        for r in rows(plan, "layerRows")? {
            let family = family(r)?;
            let key = &family.owner;
            if !unique.insert(key.clone()) {
                return Err(Failure::InvalidPlan(format!("Repeated layer owner {key}")));
            }
            deferred.insert(key.clone());
            if !scope.candidates.contains(key) {
                continue;
            }
            let Some(candidate) = ctx.compile(&family) else {
                continue;
            };
            let Some(body) = project(candidate.fragment, &candidate.source)? else {
                continue;
            };
            let members = candidate.fields.iter().map(|r| r.0.clone()).collect();
            result.recipes.retain(|r| &r.name != key);
            result.recipes.push(Recipe {
                name: key.clone(),
                owner: String::new(),
                body: Body::Single(body),
                members,
            });
            deferred.remove(key);
            ctx.occupied.insert(key.clone());
            ctx.parents_with_members.insert(key.clone());
            for (path, slots) in candidate.fields {
                ctx.occupied.insert(path.clone());
                let mut target = path;
                for i in 0..target.matches("[]").count() {
                    target = target.replacen("[]", &format!("[i{i}]"), 1);
                }
                children.push(layers::Child {
                    path: target,
                    parent: key.clone(),
                    low: family.low,
                    high: family.high,
                    slots: Some(slots),
                });
            }
        }
        Ok(children)
    }
}
fn family(r: &Value) -> Result<Family, Failure> {
    let mut layers = vec![];
    for row in r[4]
        .as_array()
        .ok_or_else(|| invalid("Invalid layer rows"))?
    {
        let mut args = vec![];
        for arg in rows(row, "args")? {
            args.push(if let Some(e) = arg.as_str() {
                Argument::Expression(e.to_owned())
            } else {
                Argument::Texture(decode(&arg["values"])?)
            });
        }
        layers.push(Layer {
            name: name(&row["name"])?,
            column: decode(&row["column"])?,
            kind: name(&row["kind"])?,
            args,
        });
    }
    Ok(Family {
        owner: name(&r[0])?,
        prefix: name(&r[1])?,
        low: number(&r[2])?,
        high: number(&r[3])?,
        rows: layers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texture_sequences_keep_order_and_empty_entries() {
        let row = serde_json::json!(["panel","prefix",1,3,[{"name":"img","column":null,"kind":"Image","args":["x",{"values":["b",""]}]}]]);
        let parsed = family(&row).unwrap();
        assert!(matches!(&parsed.rows[0].args[1],Argument::Texture(items) if items==&["b",""]));
        let mut bad = row;
        bad[4][0]["args"][1]["values"][1] = Value::Null;
        assert!(family(&bad).is_err());
    }
}

impl Indexed {
    pub fn read(w: &Value, others: &[String]) -> Result<Self, Failure> {
        // Outside references can invalidate an otherwise local event proof.
        let evidence = Evidence::scoped(w, &others.join("\n"))?;
        Ok(Self {
            origins: evidence.origins,
            bindings: evidence.bindings,
            windows: panels::available(w, others)?,
        })
    }
}
