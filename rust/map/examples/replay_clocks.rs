//! Offline regression for timer lowering from previously captured AST evidence.
use serde_json::Value;
use std::{env, fs, io, path::PathBuf};
use ums_galaxy::{
    inventory::lifetime::Handles,
    transfer::{window_recipes::Templates, Plan},
};
use ums_map::coverage::handlers::countdowns::Clocks;
#[path = "support/clocks.rs"]
mod clocks;
#[path = "support/declarations.rs"]
mod declarations;
#[path = "support/phases.rs"]
mod phases;
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

// Read the independently compiled transfer, never the candidate archive.
// Require one exact constructor observation for every provider in the AST
// inventory before regenerating and comparing all four phases.
fn providers(data: &Value) -> io::Result<ums_galaxy::transfer::ProviderClocks> {
    let mut clocks = ums_galaxy::transfer::ProviderClocks::new();
    let mut expected = std::collections::BTreeSet::new();
    for row in serde_json::from_value::<Vec<String>>(data["fieldInventory"]["clockReads"].clone())?
    {
        if row.starts_with("ProviderClock50\t") && !expected.insert(row) {
            return Err(invalid("Duplicate provider clock evidence"));
        }
    }
    for step in data["countdowns"]["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing clock steps"))?
    {
        let path = step[0]
            .as_str()
            .ok_or_else(|| invalid("Missing timer path"))?;
        let Some(source) = step[2][0][0].as_str() else {
            continue;
        };
        if !source.contains("UMSX_ObserveProvider") {
            continue;
        }
        let tree = ums_galaxy::calls::Syntax::parse(source).map_err(invalid)?;
        for site in tree
            .calls("UMSX_ObserveProvider")
            .filter(|c| c.name == "UMSX_ObserveProvider")
        {
            let args = tree.items[site.index + 2..site.after - 1]
                .iter()
                .map(|t| t.text)
                .collect::<Vec<_>>();
            let [target, ",", duration, ",", domain @ ("c_timeReal" | "c_timeGame")] =
                args.as_slice()
            else {
                return Err(invalid("Invalid clock observation"));
            };
            let note=format!("ProviderClock50\ttimer\t{path}\tSingle native start {duration} {domain}, raw timestamps rebased");
            if *target != path
                || !expected.remove(&note)
                || clocks
                    .insert(path.into(), (duration.to_string(), domain.to_string()))
                    .is_some()
            {
                return Err(invalid(format!(
                    "Inconsistent clock observation for {path}"
                )));
            }
        }
    }
    if !expected.is_empty() {
        return Err(invalid("Missing clock observation"));
    }
    Ok(clocks)
}

fn main() -> io::Result<()> {
    let [input, report, reference, adapter]: [PathBuf; 4] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| invalid("Expected handlers.json report.tsv packed.SC2Map adapter.exe"))?;
    let data: Value = serde_json::from_slice(&fs::read(input)?)?;
    let (fields, decl) = declarations::read(&data)?;
    let inv = &data["fieldInventory"];
    let w = &inv["timerWindows"];
    let recipes: Templates = serde_json::from_value(w["recipes"].clone())?;
    let schedule = Clocks {
        lifetimes: Handles {
            recipes: recipes.keys().cloned().collect(),
            idle: serde_json::from_value(w["idle"].clone())?,
            destroyed: serde_json::from_value(inv["destroyed"].clone())?,
            destroyed_all: serde_json::from_value(inv["destroyedAll"].clone())?,
            ..Default::default()
        },
        plan: Plan {
            expanded: true,
            retire_timers: serde_json::from_value(w["retired"].clone())?,
            provider_clocks: providers(&data)?,
            startup_timers: serde_json::from_value(inv["startup"]["timers"].clone())?,
            windows: recipes
                .into_iter()
                .filter_map(|(k, r)| Some((k, r?)))
                .collect(),
            owned_windows: w["origins"]
                .as_object()
                .ok_or_else(|| invalid("Missing window origins"))?
                .keys()
                .cloned()
                .collect(),
            window_clocks: serde_json::from_value(w["clocks"].clone())?,
            window_records: w["records"]
                .as_object()
                .ok_or_else(|| invalid("Missing timer window records"))?
                .keys()
                .cloned()
                .collect(),
            checked_windows: serde_json::from_value(w["checked"].clone())?,
            ..Default::default()
        },
        private: serde_json::from_value(w["privateTimers"].clone())?,
        direct: serde_json::from_value(w["direct"].clone())?,
    };
    let groups =
        ums_map::coverage::handlers::classify_transfers(&fields, &decl).map_err(invalid)?;
    let include: Vec<(String, String)> = serde_json::from_value(data["includes"].clone())?;
    let sources = [
        data["source"]
            .as_str()
            .ok_or_else(|| invalid("Missing source"))?,
        data["runtime"]
            .as_str()
            .ok_or_else(|| invalid("Missing runtime"))?,
    ]
    .into_iter()
    .chain(include.iter().map(|(_, text)| text.as_str()));
    let plan = schedule
        .compile(groups.clocks, &decl, sources)
        .map_err(invalid)?;
    clocks::check(&plan, &fs::read_to_string(report)?)?;
    let rows = plan["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing timers"))?;
    if !rows.is_empty() {
        let stage = tempfile::tempdir()?;
        let folder = stage.path().join("reference.SC2Map");
        ums_map::archive::stage(&reference, &folder, &adapter)?;
        let script = fs::read_to_string(folder.join("MapScript.galaxy"))?;
        phases::verify_phases(
            &[],
            &[rows],
            Some(&plan["prepare"]),
            None,
            script.trim_start_matches('\u{feff}'),
        )?;
    }
    println!(
        "{} timer and window transfers checked from cached evidence",
        rows.len()
    );
    Ok(())
}
