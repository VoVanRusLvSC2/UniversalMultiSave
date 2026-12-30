//! Only a worker accepted by the continuation compiler can attest a clock.
//! Resolve all observers before checking multi-clock subscriptions.
use super::{inventory::Inventory, Failure};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    inventory::startup::Clocks,
    transfer::{window_recipes, Names},
};

#[derive(Default)]
pub(super) struct Imported {
    pub provider: ums_galaxy::transfer::ProviderClocks,
    pub aliases: crate::library::bindings::Aliases,
    pub clocks: Names,
    pub modes: ums_galaxy::transfer::Routes,
    pub waits: ums_galaxy::transfer::Routes,
    pub handlers: Vec<crate::library::bindings::Handler>,
}

#[derive(Default)]
pub struct Bound {
    pub provider: ums_galaxy::transfer::ProviderClocks,
    pub reads: Vec<String>,
    pub rejected: Vec<String>,
    pub clocks: window_recipes::Clocks,
    pub layouts: window_recipes::Clocks,
}

fn triggers(startup: &mut Value) -> Result<&mut serde_json::Map<String, Value>, Failure> {
    startup
        .get_mut("triggers")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Failure::Query("Expected startup trigger registry".into()))
}
impl Imported {
    pub fn register(&self, startup: &mut Value) -> Result<(), Failure> {
        let table = triggers(startup)?;
        for (name, callback, events) in &self.handlers {
            table.insert(name.clone(), json!([callback, events]));
        }
        Ok(())
    }
}

impl Inventory {
    pub(super) fn bind_timers(
        &mut self,
        includes: &Names,
        libraries: &Imported,
        candidates: &BTreeMap<String, Vec<String>>,
        owners: &[(String, u32)],
    ) -> Result<(), Failure> {
        let workers = owners
            .iter()
            .filter(|(_, id)| *id != 0)
            .filter_map(|(handle, id)| {
                candidates
                    .get(handle)
                    .map(|names| (id.to_string(), names.iter().cloned().collect()))
            })
            .collect();
        let bad = |e: serde_json::Error| Failure::Query(format!("Invalid timer registry: {e}"));
        let started: Names = self
            .startup
            .get("timers")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(bad)?
            .unwrap_or_default();
        let filters: HashMap<String, Vec<String>> = self
            .startup
            .get("filters")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(bad)?
            .unwrap_or_default();
        let mut clocks = Clocks {
            started,
            ..Default::default()
        };
        clocks.collect(&self.domains.timers, &libraries.clocks, workers);
        let mut provider = ums_galaxy::transfer::ProviderClocks::new();
        for (timer, (duration, domain)) in &libraries.provider {
            if !self.domains.timers.contains(timer)
                || includes.contains(timer)
                || self.windows.retired.contains(timer)
            {
                continue;
            }
            clocks.started.insert(timer.clone());
            provider.insert(timer.clone(), (duration.clone(), domain.clone()));
            clocks.reads.push(format!("ProviderClock50\ttimer\t{timer}\tSingle native start {duration} {domain}, raw timestamps rebased"));
        }
        let mut rejected: Vec<_> = clocks
            .finalize(includes, &self.windows.retired, filters)
            .into_iter()
            .collect();
        rejected.sort();
        let table = triggers(&mut self.startup)?;
        for name in &rejected {
            table.remove(name);
        }
        let (bindings, layouts) = self.windows.bind(&clocks.started)?;
        let mut started: Vec<_> = clocks.started.into_iter().collect();
        started.sort();
        self.startup["timers"] = json!(started);
        self.timer_bindings = Bound {
            provider,
            reads: clocks.reads,
            rejected,
            clocks: bindings,
            layouts,
        };
        Ok(())
    }
}
