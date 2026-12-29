//! Prove trigger ownership across the full reachable include closure.
//! Only a completed proof can export session gates or resume candidates.
use super::{
    closure::{self, Script},
    widgets::ByName,
};
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::effects::Effects;
use ums_recovery::{
    analysis::{triggers::Startup, Analysis},
    Failure,
};

pub type Aliases = BTreeMap<String, BTreeSet<String>>;
pub type Handler = (String, String, Vec<String>);
pub struct Request {
    pub callbacks: ByName,
    pub aliases: Aliases,
    pub modes: bool,
    pub waits: bool,
}
#[derive(Default)]
pub struct Bindings {
    pub handlers: Vec<Handler>,
    pub modes: ByName,
    pub risks: ByName,
    pub reports: Vec<String>,
}

pub fn resolve(
    ast: &mut Analysis<'_>,
    effects: &Effects,
    files: &[Script],
    code: &str,
    request: Request,
) -> Result<Bindings, Failure> {
    let functions = ast.library_functions(effects, files)?;
    let risks =
        closure::paths(functions, request.callbacks.clone()).map_err(Failure::InvalidPlan)?;
    let mut result = Bindings {
        risks,
        ..Default::default()
    };
    for (name, path) in &result.risks {
        result
            .reports
            .push(format!("LibraryWait\ttrigger\t{name}\t{path}"));
    }
    let mut source = String::new();
    for (_, body) in files {
        source.push_str(body);
        source.push('\n');
    }
    source.push_str(code);
    let facts = Startup {
        library: true,
        modes: request.modes,
        ..Default::default()
    };
    let owned = ast.startup(source.clone(), facts)?;
    let aliases = request
        .aliases
        .keys()
        .map(|name| (name.clone(), "trigger".to_owned()))
        .collect();
    let proven = ast.reference_targets(&source, &aliases, &[])?;
    let targets = proven
        .triggers
        .into_iter()
        .filter(|(alias, targets)| request.aliases.get(alias) == Some(targets))
        .flat_map(|(_, targets)| targets)
        .collect::<BTreeSet<_>>();
    let map = if request.modes && owned["modes"].is_object() {
        ast.global_triggers(code)?
    } else {
        BTreeSet::new()
    };
    let bad = || Failure::Query("Invalid imported trigger evidence".into());
    for (key, row) in owned["triggers"].as_object().ok_or_else(bad)? {
        if result.risks.contains_key(key) && !request.waits {
            continue;
        }
        let callback = row[0].as_str().ok_or_else(bad)?;
        let events: Vec<String> = serde_json::from_value(row[1].clone()).map_err(|_| bad())?;
        // Periodic events have a separate clock. Never publish a session
        // predicate for a trigger whose clock registration was rejected.
        if events.iter().any(|e| {
            matches!(
                e.as_str(),
                "TriggerAddEventTimeElapsed" | "TriggerAddEventTimePeriodic"
            )
        }) {
            continue;
        }
        if let Some(gate) = owned["modes"].get(key) {
            if targets.contains(key) || request.callbacks.contains_key(key) || !map.contains(key) {
                continue;
            }
            result
                .modes
                .insert(key.clone(), gate.as_str().ok_or_else(bad)?.into());
        } else if request.callbacks.get(key).map(String::as_str) != Some(callback)
            && !targets.contains(key)
        {
            continue;
        }
        result.handlers.push((key.clone(), callback.into(), events));
        result.reports.push(format!(
            "LibraryStartup\ttrigger\t{key}\t{callback} through {} scripts",
            files.len()
        ));
    }
    Ok(result)
}
