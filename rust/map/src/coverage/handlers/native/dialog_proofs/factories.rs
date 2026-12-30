//! Match the generated constructor body and its published child to one window.
use super::{binding_key, builder_surfaces, Graph, Value};

pub(super) fn tokens(source: &str) -> Result<Vec<&str>, String> {
    ums_galaxy::tokens(source)
        .map(|t| t.map(|v| v.text).map_err(|e| e.to_string()))
        .collect()
}

// Fingerprint the guarded body that will ship, excluding the helper signature.
pub(super) fn constructor<'a>(data: &'a Value, path: &str) -> Result<Vec<&'a str>, String> {
    factory(data, path, "Dialog", "UI")
}

pub(super) fn staged_window(
    data: &Value,
    index: &builder_surfaces::records::Index<'_>,
    path: &str,
    graph: &Graph,
    report: &[String],
) -> Option<builder_surfaces::records::stages::Stage> {
    if graph.private.contains(path) || graph.reserved.contains(path) {
        return None;
    }
    let head = constructor(data, path).ok()?;
    let [first]: [String; 1] = builder_surfaces::published_members(&head)?
        .try_into()
        .ok()?;
    let late = graph
        .controls
        .iter()
        .find(|(child, owner)| *owner == path && *child != &first)?
        .0;
    let tail = factory(data, late, "Control", "Child").ok()?;
    index.staged(path, &head, &tail, Some(graph), report)
}

fn factory<'a>(
    data: &'a Value,
    path: &str,
    kind: &str,
    prefix: &str,
) -> Result<Vec<&'a str>, String> {
    let mut rows = data["helpers"]
        .as_array()
        .ok_or("Missing dialog helpers")?
        .iter()
        .filter(|r| r[0] == path && r[1] == kind);
    let source = rows
        .next()
        .and_then(|r| r[2].as_str())
        .ok_or_else(|| format!("Missing constructor {path}"))?;
    let words = tokens(source)?;
    let name = format!("UMSX_{prefix}{}", binding_key(path, kind));
    let ["void", id, "(", ")", "{", body @ .., "}"] = words.as_slice() else {
        return Err(format!("Invalid scalar constructor {path}"));
    };
    if *id != name || rows.next().is_some() || body.is_empty() {
        return Err(format!("Ambiguous constructor {path}"));
    }
    Ok(body.to_vec())
}
