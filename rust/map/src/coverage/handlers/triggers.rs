//! Project subscriptions from Recovery through the same inventory and
//! transfer rules as the packaged compiler. Preserve declaration order for
//! allocation, event order for replay, and the original operands for rebinding.
use super::{inventory::Inventory, observers::Journal, timers::Imported, Failure};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    events::rewind::Listener,
    frames::publish::Closed,
    inventory::{
        policy::{Declarations, Field},
        projection::{Notice, Projection},
        selection::Facts,
        subscriptions::{Input, Observed, Placed, Startup, Subscriptions},
    },
    transfer::{dispatch, events::Events, Names, Phase, Plan},
};

fn bad(e: serde_json::Error) -> Failure {
    Failure::Query(format!("Invalid subscription evidence: {e}"))
}

fn registration(name: &str, value: &Value) -> Result<Startup, Failure> {
    let invalid = || Failure::Query(format!("Invalid startup listener {name}"));
    let row = value.as_array().ok_or_else(invalid)?;
    if !(2..=4).contains(&row.len()) {
        return Err(invalid());
    }
    let mut entry = Startup {
        callback: row[0].as_str().ok_or_else(invalid)?.into(),
        events: serde_json::from_value(row[1].clone()).map_err(bad)?,
        ..Default::default()
    };
    if row.len() >= 3 {
        entry.units = serde_json::from_value(row[2].clone()).map_err(bad)?;
        if entry.units.is_empty() && row.len() == 3 {
            return Err(invalid());
        }
    }
    if row.len() == 4 {
        let placed: Vec<Listener> = serde_json::from_value(row[3].clone()).map_err(bad)?;
        for (event, target, id, _, center) in placed {
            entry.placed.push(Placed {
                event,
                target,
                id,
                center,
            });
        }
    }
    Ok(entry)
}

pub(super) struct Sources<'a> {
    pub closed: HashMap<String, (u32, String)>,
    pub inventory: &'a Inventory,
    pub journal: &'a Journal,
    pub imported: &'a Imported,
    pub owners: &'a [(String, u32)],
    pub workers: &'a Closed,
    pub clocks: &'a BTreeMap<String, String>,
    pub regions: &'a [i32],
    pub includes: &'a Names,
}

impl Sources<'_> {
    fn subscriptions(&self) -> Result<Subscriptions, Failure> {
        let inv = self.inventory;
        let journal = self.journal;
        let rows = &inv.startup;
        let mut events = Subscriptions {
            closed: self.closed.clone(),
            factories: serde_json::from_value(inv.factories.clone()).map_err(bad)?,
            clocks: self.clocks.clone().into_iter().collect(),
            destroyed: inv.lifetime.retired_triggers.clone(),
            workers: self
                .workers
                .iter()
                .map(|(key, (callback, id))| {
                    (key.clone(), (callback.clone(), id.map(|n| n.to_string())))
                })
                .collect(),
            loops: self
                .owners
                .iter()
                .filter(|(_, id)| *id != 0)
                .map(|(k, id)| (k.clone(), id.to_string()))
                .collect(),
            waits: self.imported.waits.clone(),
            modes: self.imported.modes.clone(),
            shared: journal.shared.clone(),
            delivery: journal.delivery.clone(),
            circles: journal.circles.iter().map(|(key, _)| key.clone()).collect(),
            region_ids: self.regions.iter().map(i32::to_string).collect(),
            ..Default::default()
        };
        if let Some(value) = rows.get("filters") {
            events.filters = serde_json::from_value(value.clone()).map_err(bad)?;
        }
        if let Some(value) = rows.get("ranges") {
            events.ranges = serde_json::from_value(value.clone()).map_err(bad)?;
        }
        if let Some(value) = rows.get("bounds") {
            events.regions = serde_json::from_value(value.clone()).map_err(bad)?;
        }
        if let Some(value) = rows.get("players") {
            events.players = serde_json::from_value(value.clone()).map_err(bad)?;
        }
        for (name, row) in rows["triggers"]
            .as_object()
            .ok_or_else(|| Failure::Query("Expected startup subscriptions".into()))?
        {
            events
                .persistent
                .insert(name.clone(), registration(name, row)?);
        }
        let mut observe = |key: &str, n: usize, owner: &str, operand| {
            events
                .observed
                .entry(key.to_owned())
                .or_default()
                .push(Observed {
                    owner: owner.to_owned(),
                    number: n.to_string(),
                    operand,
                });
        };
        for (key, (n, owner, size, digest)) in &journal.named_inputs {
            observe(
                key,
                *n,
                owner,
                Input::Named {
                    size: size.to_string(),
                    digest: digest.clone(),
                },
            );
        }
        for (key, (n, owner, args)) in &journal.unit_inputs {
            observe(key, *n, owner, Input::Unit(args.clone()));
        }
        for (key, (n, owner, args)) in &journal.key_inputs {
            observe(key, *n, owner, Input::Key(args.clone()));
        }
        Ok(events)
    }

    pub fn compile(self, declarations: Declarations) -> Result<Compiled, Failure> {
        let domains = &self.inventory.domains;
        // Variable unit listeners may refer to a field declared later. Run
        // them through the full unit-slot pass before assigning any callback.
        let fields = domains
            .fields
            .iter()
            .filter(|f| matches!(f.kind.as_str(), "unit" | "trigger"))
            .map(|f| Field {
                path: f.path.clone(),
                kind: f.kind.clone(),
                axes: f.axes.clone(),
            })
            .collect::<Vec<_>>();
        let facts = Facts {
            events: self.subscriptions()?,
            declarations,
            widgets: Default::default(),
            handles: ums_galaxy::inventory::lifetime::Handles {
                targets: self
                    .imported
                    .aliases
                    .iter()
                    .map(|(key, ids)| (key.clone(), ids.len()))
                    .collect(),
                ..Default::default()
            },
            values: Default::default(),
            regions: Default::default(),
        };
        let (selected, targets) = facts
            .select(&fields, vec![])
            .map_err(Failure::InvalidPlan)?;
        let out = Projection::build(&fields, selected, &facts.events, &HashMap::new())
            .map_err(Failure::InvalidPlan)?;
        let callbacks = facts.events.callbacks(&out.fixed, self.includes);
        let mut result = Compiled::default();
        let mut aliases = dispatch::Inventory::default();
        let slots = out.dispatch.iter().copied().collect::<HashMap<_, _>>();
        for (row, (index, kind)) in out.rows.iter().enumerate() {
            if kind != "trigger" {
                continue;
            }
            let field = &fields[*index];
            let sizes = field
                .axes
                .iter()
                .map(|(_, n)| n.clone())
                .collect::<Vec<_>>();
            aliases
                .include(row, &field.path, &sizes, slots.get(&row).copied())
                .map_err(Failure::InvalidPlan)?;
        }
        let fixed = out.fixed.iter().map(|(name, _)| name.clone()).collect();
        let tables = aliases
            .resolve(&self.inventory.dispatch, &fixed)
            .map_err(Failure::InvalidPlan)?;
        let mut replaced = std::collections::HashSet::new();
        let mut removed = std::collections::HashSet::new();
        let mut aliases = vec![];
        let mut notes = vec![];
        for (slot, table, note) in tables {
            replaced.insert(slot.diagnostic);
            removed.insert(slot.row);
            result.dispatched.insert(slot.path.clone());
            aliases.push(json!([table.root, table.sizes, table.targets]));
            result.tables.push(table);
            notes.push(note);
        }
        let external = self
            .imported
            .handlers
            .iter()
            .map(|(key, callback, _)| (key.clone(), callback.clone()))
            .collect();
        let static_refs = self
            .imported
            .aliases
            .iter()
            .map(|(k, names)| (k.clone(), names.iter().cloned().collect()))
            .collect::<BTreeMap<String, Vec<String>>>();
        let (guards, verified) = ums_galaxy::transfer::references::callback_guards(
            &out.fixed.iter().cloned().collect(),
            &external,
            &facts.events.modes,
            &static_refs,
        );
        let mut report = out
            .notices
            .iter()
            .enumerate()
            .filter_map(|(i, notice)| match notice {
                Notice::Text(row)
                    if !replaced.contains(&i) && row.split('\t').nth(1) != Some("unit") =>
                {
                    let alias = row
                        .strip_prefix("Partial\ttrigger\t")
                        .and_then(|s| s.split('\t').next());
                    Some(alias.and_then(|k| verified.get(k)).unwrap_or(row).clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        report.extend(notes);
        let transfer = self.transfer(&out, &facts.events);
        let phases = Plan {
            expanded: true,
            ..Default::default()
        };
        let mut instructions = vec![];
        for (row, (index, kind)) in out.rows.iter().enumerate() {
            if kind != "trigger" || removed.contains(&row) {
                continue;
            }
            let field = &fields[*index];
            let mut steps = vec![];
            for phase in [Phase::Refresh, Phase::Save, Phase::Restore] {
                let target = phases
                    .row(&field.path, kind, field.axes.clone(), phase)
                    .map_err(Failure::InvalidPlan)?;
                let action = if let Some(keys) = static_refs.get(&field.path) {
                    // References share the owner's refresh registration.
                    if phase == Phase::Refresh {
                        steps.push(json!([target.key_line, "", []]));
                        continue;
                    }
                    ums_galaxy::transfer::references::reference(
                        kind,
                        &target.field,
                        keys,
                        target.save(),
                        &target.key_line,
                    )
                } else {
                    transfer.emit(&target)
                };
                steps.push(json!([target.key_line, action.code, action.checks]));
            }
            instructions.push(json!([field.path, field.axes, steps]));
        }
        let mut ui = callbacks.ui.into_iter().collect::<Vec<_>>();
        ui.sort();
        result.events = transfer;
        result.artifact = json!({
            "fixed":out.fixed,"ticks":out.fixed.iter().filter(|(k,_)|out.ticks.contains(k)).map(|(k,_)|k).collect::<Vec<_>>(),
            "immediate":out.immediate,"factories":out.factories,"listeners":out.listeners,
            "unitTargets":targets.into_iter().collect::<BTreeMap<_,_>>(),
            "dispatchable":callbacks.dispatchable,"initializers":callbacks.initializers,"uiOwners":ui,
            "callbackChecks":guards,"staticRefs":static_refs,"dispatch":aliases,"report":report,"steps":instructions,
        });
        Ok(result)
    }
    fn transfer(&self, out: &Projection, events: &Subscriptions) -> Events {
        let journal = self.journal;
        Events {
            fixed: out.fixed.iter().cloned().collect(),
            managed: out.factories.iter().cloned().collect(),
            reconnect: out
                .factories
                .iter()
                .filter_map(|(k, _)| self.clocks.get(k).map(|clock| (k.clone(), clock.clone())))
                .collect(),
            immediate: out.immediate.iter().cloned().collect(),
            ticks: out.ticks.clone(),
            modes: events.modes.clone(),
            named: journal
                .named_inputs
                .iter()
                .map(|(k, (n, _, size, _))| (k.clone(), (*n, *size)))
                .collect(),
            units: journal
                .unit_inputs
                .iter()
                .map(|(k, (n, _, args))| {
                    (
                        k.clone(),
                        (*n, args.starts_with("TriggerAddEventUnitDamaged(")),
                    )
                })
                .collect(),
            keys: journal
                .key_inputs
                .iter()
                .map(|(k, (n, ..))| (k.clone(), *n))
                .collect(),
            ranges: events
                .ranges
                .iter()
                .map(|(k, v)| (k.clone(), v.len()))
                .collect(),
            players: events
                .players
                .iter()
                .map(|(k, v)| (k.clone(), v.len()))
                .collect(),
            areas: events.regions.keys().map(|k| (k.clone(), 2)).collect(),
        }
    }
}
#[derive(Default)]
pub struct Compiled {
    pub events: Events,
    pub artifact: Value,
    pub tables: Vec<dispatch::Table>,
    pub dispatched: std::collections::HashSet<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn listeners_preserve_unit_order_and_reject_missing_operands() {
        let variable = json!(["callback", ["event"], ["second", "first"]]);
        assert_eq!(
            registration("owner", &variable).unwrap().units,
            ["second", "first"]
        );
        let placed = json!([
            "callback",
            ["event"],
            [],
            [["UnitRange", "owner", "42", ", 3, true", true]]
        ]);
        let result = registration("owner", &placed).unwrap();
        assert_eq!(result.placed[0].id, "42");
        assert!(result.placed[0].center);
        for bad in [
            json!(["callback"]),
            json!(["callback", ["event"], []]),
            json!(["callback", [], [], [["UnitRange", "owner", "42"]]]),
        ] {
            assert!(registration("owner", &bad).is_err());
        }
    }
}
