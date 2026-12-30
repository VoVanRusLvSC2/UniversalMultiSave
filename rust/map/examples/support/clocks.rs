use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

pub fn check(plan: &Value, report: &str) -> io::Result<()> {
    let mut expected = BTreeMap::new();
    let mut idle = BTreeSet::new();
    let mut registry = BTreeSet::new();
    for row in report.lines() {
        let cols = row.split('\t').collect::<Vec<_>>();
        match cols.as_slice() {
            ["Supported" | "Partial", kind @ ("timer" | "TimerWindow"), path, ..] => {
                if expected.insert(*path, *kind).is_some() {
                    return Err(io::Error::other("Duplicate timer verdict"));
                }
            }
            ["TimerRegistry", "TimerWindow", path, ..] => {
                registry.insert(*path);
            }
            ["IdleWindow50", "TimerWindow", path, ..] => {
                idle.insert(*path);
            }
            _ => {}
        }
    }
    let mut actual = BTreeMap::new();
    let types = plan["types"]
        .as_object()
        .ok_or_else(|| io::Error::other("Missing clock types"))?;
    for row in plan["steps"]
        .as_array()
        .ok_or_else(|| io::Error::other("Missing clock transfers"))?
    {
        let path = row[0]
            .as_str()
            .ok_or_else(|| io::Error::other("Invalid timer path"))?;
        let kind = types
            .get(path)
            .and_then(Value::as_str)
            .ok_or_else(|| io::Error::other("Missing timer kind"))?;
        if actual.insert(path, kind).is_some() {
            return Err(io::Error::other("Duplicate timer write"));
        }
    }
    let prepare = plan["prepare"]
        .as_object()
        .ok_or_else(|| io::Error::other("Missing timer preparation"))?;
    // Older inventories have no registry column. Require it whenever the
    // independent report assigns even one window to a countdown.
    let registry_matches = match plan.get("registry") {
        Some(paths) => *paths == serde_json::json!(registry),
        None => registry.is_empty(),
    };
    if !registry_matches
        || actual != expected
        || types.len() != expected.len()
        || plan["deferred"] != serde_json::json!([])
        || plan["absent"] != serde_json::json!(idle)
        || !prepare
            .keys()
            .map(String::as_str)
            .eq(expected.keys().copied().filter(|k| !idle.contains(k)))
    {
        return Err(io::Error::other(format!("Timer inventory differs. Expected {expected:?}, found {actual:?}, idle {idle:?}, deferred {}",plan["deferred"])));
    }
    Ok(())
}
