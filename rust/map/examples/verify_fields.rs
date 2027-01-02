//! Compare declaration paths against a separate expanded-build report.
//! A field may have multiple diagnostics. A matching path says nothing about
//! the runtime codec, its status or the success of a subsequent restore.
#[path = "support/clocks.rs"]
mod clocks;
#[path = "support/live_ui.rs"]
mod live_ui;
#[path = "support/private_ui.rs"]
mod private_ui;
#[path = "support/sight.rs"]
mod sight;
use serde_json::Value;
use std::{collections::BTreeSet, env, fs, io, path::PathBuf};
use ums_galaxy::storage::Field;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// Path equality alone cannot detect a different key, reordered named areas
/// or a subscription transferred to the wrong handler.
fn selectors(data: &Value, report: &str) -> io::Result<()> {
    use ums_galaxy::events::{named, selectors};
    let mut actual = vec![];
    for (key, tag) in [("keyInputs", "KeyInput50"), ("unitInputs", "UnitInput50")] {
        let rows: selectors::Bindings = serde_json::from_value(data[key].clone())?;
        for (field, (n, callback, args)) in rows {
            actual.push(format!("{tag}\ttrigger\t{field}\t{callback}\t{n}\t{args}"));
        }
    }
    let ids: Vec<i32> = serde_json::from_value(data["references"]["regions"].clone())?;
    let ids = ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    let rows: named::Bindings = serde_json::from_value(data["namedInputs"].clone())?;
    for (field, (n, callback, count, digest)) in rows {
        actual.push(format!(
            "NamedInput50\ttrigger\t{field}\t{callback}\t{n}\t{count}\t{digest}\t{ids}"
        ));
    }
    let mut expected = report
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|row| {
            matches!(
                row.split('\t').next(),
                Some("NamedInput50" | "KeyInput50" | "UnitInput50")
            )
        })
        .collect::<Vec<_>>();
    actual.sort_unstable();
    expected.sort_unstable();
    if actual != expected {
        return Err(invalid(format!(
            "Startup selectors differ: reference {expected:?}, native {actual:?}"
        )));
    }
    Ok(())
}

/// Verify the inputs to every emitted window/timer receipt. A candidate
/// recipe may remain unused when a stronger object lifetime takes precedence.
fn timers(data: &Value, report: &str) -> io::Result<()> {
    let inventory = &data["fieldInventory"];
    let windows = &inventory["timerWindows"];
    let startup = &inventory["startup"];
    let reads: Vec<String> = serde_json::from_value(inventory["clockReads"].clone())?;
    let started: BTreeSet<String> = serde_json::from_value(startup["timers"].clone())?;
    for row in report.trim_start_matches('\u{feff}').lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let valid = match fields.as_slice() {
            ["WindowVacancy49", "TimerWindow", path, family] => {
                family.replace("[]", "[i0]") == *path && windows["origins"][*family].is_string()
            }
            ["WindowClock49", "TimerWindow", path, clock] => {
                windows["clocks"][*path] == *clock && started.contains(*clock)
            }
            ["WindowLayout49", "TimerWindow", path, style] => windows["layouts"][*path] == *style,
            ["WindowRecord50", "TimerWindow", path, body] => {
                let text: String = serde_json::from_str(body)?;
                windows["records"][path.replace("[i0]", "[]")] == text
            }
            ["IdleWindow50", "TimerWindow", path, owner, width] => {
                windows["idle"][path.replace("[i0]", "[]")] == serde_json::json!([owner, width])
            }
            ["TimerFilter49", "trigger", name, callback, targets @ ..] => {
                !targets.is_empty()
                    && startup["triggers"][*name][0] == *callback
                    && startup["filters"][*name] == serde_json::json!(targets)
                    && targets.iter().all(|target| started.contains(*target))
            }
            ["LibraryClockRead", "timer", name, _] => {
                reads.iter().any(|entry| entry == row) && started.contains(*name)
            }
            ["WindowVacancy49" | "WindowClock49" | "WindowLayout49" | "WindowRecord50"
            | "IdleWindow50" | "TimerFilter49" | "LibraryClockRead", ..] => false,
            _ => continue,
        };
        if !valid {
            return Err(invalid(format!("Missing or changed timer evidence: {row}")));
        }
    }
    Ok(())
}

fn triggers(data: &Value, report: &str) -> io::Result<()> {
    fn relevant(row: &str) -> bool {
        let mut cols = row.split('\t');
        match cols.next() {
            Some(
                "Supported" | "Partial" | "Unsupported" | "Blocked" | "Unstable" | "ScriptGlobal"
                | "PinnedTrigger" | "TriggerFactory" | "DispatchArray" | "TimerFilter49"
                | "NamedInput50" | "UnitInput50" | "KeyInput50",
            ) => cols.next() == Some("trigger"),
            Some(
                "PlacedSubscription" | "RangePointBinding" | "EventRegionBinding" | "PlayerBinding"
                | "WorkerTrigger" | "ImmediateTrigger",
            ) => true,
            _ => false,
        }
    }
    let subset = |mut rows: Vec<String>| {
        rows.retain(|row| relevant(row));
        rows.sort_unstable();
        rows
    };
    let expected = subset(
        report
            .trim_start_matches('\u{feff}')
            .lines()
            .map(String::from)
            .collect(),
    );
    let actual = subset(serde_json::from_value(
        data["triggerPlan"]["report"].clone(),
    )?);
    let mut paths = expected
        .iter()
        .filter_map(|row| {
            let mut cols = row.split('\t');
            if matches!(
                cols.next(),
                Some("Supported" | "Partial" | "TriggerFactory")
            ) && cols.next() == Some("trigger")
            {
                return cols.next();
            }
            None
        })
        .collect::<Vec<_>>();
    paths.sort_unstable();
    let mut steps = data["triggerPlan"]["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing trigger steps"))?
        .iter()
        .map(|row| {
            row[0]
                .as_str()
                .ok_or_else(|| invalid("Invalid trigger step"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    steps.sort_unstable();
    if paths != steps {
        return Err(invalid(format!(
            "Trigger transfer paths differ: {} expected, {} actual",
            paths.len(),
            steps.len()
        )));
    }
    if expected != actual {
        let i = expected
            .iter()
            .zip(&actual)
            .take_while(|(a, b)| a == b)
            .count();
        return Err(invalid(format!(
            "Trigger receipt {i} differs: expected {:?}, found {:?}",
            expected.get(i),
            actual.get(i)
        )));
    }
    Ok(())
}

fn paths(report: &str) -> BTreeSet<&str> {
    report
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            match parts.next()? {
                "Supported" | "Partial" | "Unsupported" | "Blocked" | "Unused"
                | "DispatchArray" | "TransientArgument" | "ImageRebind" | "TriggerFactory"
                | "TimerRegistry" => parts.nth(1).filter(|path| !path.is_empty()),
                _ => None,
            }
        })
        .collect()
}

fn skipped(report: &str) -> BTreeSet<(&str, &str)> {
    report
        .lines()
        .filter_map(|row| {
            let mut cols = row.strip_prefix("ExternalSkipped\t")?.split('\t');
            Some((cols.next()?, cols.next()?))
        })
        .collect()
}

fn banks(report: &str) -> BTreeSet<&str> {
    report
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| {
            line.strip_prefix("ExternalBank\tbank\t")?
                .split('\t')
                .next()
        })
        .collect()
}

#[path = "support/sentinels.rs"]
mod empty;
use empty::sentinels;

fn area_aliases(data: &Value, report: &str) -> io::Result<()> {
    let mut expected = report
        .lines()
        .filter(|row| {
            row.starts_with("RegionAlias50\t")
                || (row.starts_with("Supported\tregion\t")
                    && row.contains("\tNullable placed alias,"))
        })
        .collect::<Vec<_>>();
    let mut actual: Vec<String> = serde_json::from_value(data["areaAliases"]["report"].clone())?;
    expected.sort_unstable();
    actual.sort_unstable();
    let refs: std::collections::BTreeMap<String, Vec<String>> =
        serde_json::from_value(data["areaAliases"]["staticRefs"].clone())?;
    let records: Vec<serde_json::Value> =
        serde_json::from_value(data["areaAliases"]["steps"].clone())?;
    let mut fields = records
        .iter()
        .filter_map(|row| row[0].as_str())
        .collect::<Vec<_>>();
    fields.sort_unstable();
    let mut derived = vec![];
    for (name, ids) in &refs {
        let numbers = ids
            .iter()
            .map(|id| id.parse::<i32>().map_err(io::Error::other))
            .collect::<io::Result<Vec<_>>>()?;
        if numbers.is_empty() || numbers.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(io::Error::other(format!(
                "Invalid placed ordinals for {name}"
            )));
        }
        derived.extend(ums_galaxy::inventory::projection::alias_notes(name, ids));
    }
    derived.sort_unstable();
    if actual != expected
        || actual != derived
        || fields.len() != records.len()
        || !fields.iter().copied().eq(refs.keys().map(String::as_str))
    {
        return Err(io::Error::other("Placed region alias inventory differs"));
    }
    Ok(())
}

/// Compare both directions. An extra integer can mean that an opaque UI
/// handle would be written as a portable value.
fn typed_values(data: &Value, report: &str) -> io::Result<()> {
    use std::collections::BTreeMap;
    let mut expected = BTreeMap::new();
    let mut ages = BTreeMap::new();
    for line in report.lines() {
        if line.starts_with("ClockAge50\t") {
            let fields = line.split('\t').collect::<Vec<_>>();
            let ["ClockAge50", "fixed", path, timer, size] = fields.as_slice() else {
                return Err(invalid("Invalid clock age report"));
            };
            if ages.insert(*path, (*timer, *size)).is_some()
                || expected.insert(*path, "fixed").is_some()
            {
                return Err(invalid(format!("Duplicate timestamp {path}")));
            }
        }
        let mut row = line.splitn(4, '\t');
        if let (Some("Supported"), Some(kind), Some(path), Some("Typed checkpoint value")) =
            (row.next(), row.next(), row.next(), row.next())
        {
            if expected.insert(path, kind).is_some() {
                return Err(invalid(format!("Duplicate typed reference {path}")));
            }
        }
    }
    if data["clockAges"].as_object().map_or(0, |o| o.len()) != ages.len() {
        return Err(invalid("Clock age count differs"));
    }
    let plan = &data["typedValues"];
    let mut actual = BTreeMap::new();
    for entry in plan["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing typed value transfers"))?
    {
        let path = entry[0]
            .as_str()
            .ok_or_else(|| invalid("Invalid typed path"))?;
        let kind = plan["types"][path]
            .as_str()
            .ok_or_else(|| invalid(format!("Missing type of {path}")))?;
        if let Some((timer, size)) = ages.get(path) {
            if data["clockAges"][path].as_str() != Some(*timer)
                || entry[1].as_array().map(Vec::len) != Some(1)
                || entry[1][0][1].as_str() != Some(*size)
            {
                return Err(invalid(format!(
                    "Clock owner or dimensions differ for {path}"
                )));
            }
        }
        if actual.insert(path, kind).is_some() {
            return Err(invalid(format!("Duplicate typed transfer {path}")));
        }
    }
    if expected != actual || Some(actual.len()) != plan["types"].as_object().map(|m| m.len()) {
        let absent = expected
            .iter()
            .filter(|(k, v)| actual.get(*k) != Some(*v))
            .take(4)
            .collect::<Vec<_>>();
        let extra = actual
            .iter()
            .filter(|(k, v)| expected.get(*k) != Some(*v))
            .take(4)
            .collect::<Vec<_>>();
        return Err(invalid(format!(
            "Typed transfers {} vs {}. Missing {absent:?}, extra {extra:?}",
            actual.len(),
            expected.len()
        )));
    }
    Ok(())
}

/// Repaint-owned actors have no independent bank transfer. Check their
/// ownership separately so dropping a journal cannot make a comparison pass.
fn media(data: &Value, report: &str) -> io::Result<()> {
    use std::collections::BTreeMap;
    let plan = &data["media"];
    let mut expected = BTreeMap::new();
    let mut absent = BTreeSet::new();
    let mut repaint = BTreeSet::new();
    let mut transferred = BTreeSet::new();
    for row in report.lines() {
        let columns = row.splitn(4, '\t').collect::<Vec<_>>();
        let [status, kind, path, detail] = columns.as_slice() else {
            continue;
        };
        if *status == "TransientArgument" && *kind == "actor" {
            transferred.insert(*path);
            continue;
        }
        if !matches!(*status, "Supported" | "Partial")
            || !matches!(*kind, "actor" | "sound" | "Objective" | "Cutscene")
        {
            continue;
        }
        if *kind == "actor" && detail.starts_with("Observed actor templates and destruction.") {
            repaint.insert(*path);
        } else if expected.insert(*path, *kind).is_some() {
            return Err(invalid(format!("Duplicate presentation field {path}")));
        }
        if (*kind == "sound" && detail.starts_with("AST invariant null."))
            || (*kind == "Cutscene"
                && *status == "Supported"
                && detail.starts_with("AST invariant c_cutsceneNone."))
        {
            absent.insert(*path);
        }
    }
    let mut actual = BTreeMap::new();
    for row in plan["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing media steps"))?
    {
        let path = row[0]
            .as_str()
            .ok_or_else(|| invalid("Missing presentation path"))?;
        let kind = plan["types"][path]
            .as_str()
            .ok_or_else(|| invalid("Missing presentation type"))?;
        if actual.insert(path, kind).is_some() {
            return Err(invalid(format!("Duplicate media step {path}")));
        }
    }
    let muted: Vec<String> = serde_json::from_value(plan["absent"].clone())?;
    if expected != actual
        || Some(actual.len()) != plan["types"].as_object().map(|t| t.len())
        || !absent.into_iter().eq(muted.iter().map(String::as_str))
    {
        return Err(invalid(format!(
            "Presentation fields differ. Expected {expected:?}, found {actual:?}, null {muted:?}"
        )));
    }
    if plan["transferred"] != serde_json::json!(transferred) {
        return Err(invalid("Invocation-owned actor parameters differ"));
    }
    let owners: Vec<String> = serde_json::from_value(plan["repaint"].clone())?;
    if !repaint.into_iter().eq(owners.iter().map(String::as_str))
        || plan["deferred"] != serde_json::json!([])
    {
        return Err(invalid(format!(
            "Unresolved presentation owners. Repaint {owners:?}, deferred {}",
            plan["deferred"]
        )));
    }
    Ok(())
}

// Comparing paths alone would accept missing array cells or a different XML target.
fn xml_controls(data: &Value, report: &str) -> io::Result<()> {
    let mut actual: Vec<String> = serde_json::from_value(data["xmlControls"]["notes"].clone())?;
    let mut expected = report
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| {
            matches!(
                l.split('\t').next(),
                Some(
                    "LayoutBinding"
                        | "LayoutSlots50"
                        | "StartupPosition48"
                        | "StartupSize49"
                        | "StockPart50"
                        | "PanelSurface50"
                        | "ExternalLayout49"
                        | "PassiveLayout49"
                        | "TransparentLayout49"
                )
            )
        })
        .collect::<Vec<_>>();
    actual.sort();
    expected.sort();
    if actual != expected {
        let first = actual
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .unwrap_or(actual.len().min(expected.len()));
        return Err(invalid(format!(
            "XML binding evidence differs at {first}: native {:?}, reference {:?}",
            actual.get(first),
            expected.get(first)
        )));
    }
    let required = expected
        .iter()
        .filter_map(|row| row.split('\t').nth(2))
        .collect::<BTreeSet<_>>();
    let steps = data["xmlControls"]["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing XML transfers"))?;
    let fields = steps
        .iter()
        .filter_map(|s| s[0].as_str())
        .collect::<BTreeSet<_>>();
    if fields.len() != steps.len() || required != fields {
        return Err(invalid(format!(
            "Missing, duplicate or unclaimed XML transfers: {:?}",
            required.symmetric_difference(&fields).collect::<Vec<_>>()
        )));
    }
    Ok(())
}

/// Match both the evidence and its owner. A union is emitted by event
/// replay, so an extra field transfer would restore the same handle twice.
fn area_transfers(data: &Value, report: &str) -> io::Result<()> {
    fn verdict(line: &str) -> Option<&str> {
        let mut parts = line.split('\t');
        match (parts.next(), parts.next(), parts.next()) {
            (
                Some("Supported" | "Partial" | "Unsupported" | "Blocked"),
                Some("region"),
                Some(path),
            ) => Some(path),
            _ => None,
        }
    }
    let mut expected = report
        .lines()
        .filter(|l| verdict(l).is_some())
        .collect::<Vec<_>>();
    let mut actual = vec![];
    let mut owners: Vec<String> = serde_json::from_value(data["regionFields"]["unions"].clone())?;
    for group in ["regionFields", "areaAliases"] {
        let payload = &data[group];
        for line in payload["report"]
            .as_array()
            .ok_or_else(|| invalid("Missing region report"))?
        {
            let text = line
                .as_str()
                .ok_or_else(|| invalid("Invalid region note"))?;
            if verdict(text).is_some() {
                actual.push(text);
            }
        }
        for row in payload["steps"]
            .as_array()
            .ok_or_else(|| invalid("Missing region steps"))?
        {
            owners.push(
                row[0]
                    .as_str()
                    .ok_or_else(|| invalid("Invalid region transfer"))?
                    .to_owned(),
            );
        }
    }
    expected.sort_unstable();
    actual.sort_unstable();
    if expected != actual {
        return Err(invalid(format!(
            "Region evidence differs at {:?} / {:?}",
            expected.iter().find(|l| !actual.contains(l)),
            actual.iter().find(|l| !expected.contains(l))
        )));
    }
    let mut paths = expected
        .iter()
        .filter_map(|l| verdict(l))
        .collect::<Vec<_>>();
    paths.sort_unstable();
    owners.sort_unstable();
    if paths != owners || owners.windows(2).any(|p| p[0] == p[1]) {
        return Err(invalid("Missing or duplicate region owner"));
    }
    Ok(())
}

#[test]
fn shared_region_has_one_owner() {
    let report = "Supported\tregion\tarea\towned";
    let mut data = serde_json::json!({"regionFields":{"unions":["area"],"report":[report],"steps":[]},"areaAliases":{"report":[],"steps":[]}});
    area_transfers(&data, report).unwrap();
    data["regionFields"]["steps"] = serde_json::json!([["area"]]);
    assert!(area_transfers(&data, report).is_err());
    data["regionFields"]["steps"] = serde_json::json!([]);
    assert!(area_transfers(&data, &report.replace("Supported", "Partial")).is_err());
}

fn main() -> io::Result<()> {
    let [artifact, report]: [PathBuf; 2] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| invalid("Expected handlers.json report.tsv"))?;
    let data: Value = serde_json::from_slice(&fs::read(artifact)?)?;
    if data["stage"] != "expanded-handlers" {
        return Err(invalid("Expected an Expanded handler artifact"));
    }
    let mut actual = BTreeSet::new();
    let mut bank_handles = BTreeSet::new();
    for section in ["editorStorage", "scriptStorage"] {
        let fields: Vec<Field> = serde_json::from_value(data[section]["fields"].clone())?;
        for (path, kind, _) in fields {
            if kind == "bank" {
                bank_handles.insert(path.clone());
            }
            if path.is_empty() || !actual.insert(path.clone()) {
                return Err(invalid(format!(
                    "Missing or duplicate path in {section}: {path}"
                )));
            }
        }
    }
    let report = fs::read_to_string(report)?;
    let table_rows: Vec<String> =
        serde_json::from_value(data["fieldInventory"]["tables"]["report"].clone())?;
    let reference = report.lines().filter(|line| {
        line.starts_with("TableDeclarations\t")
            || line.starts_with("TableFamilies\t")
            || (line.starts_with("Partial\tDataTable\t") && line.contains("Declaration limit"))
    });
    if !reference.eq(table_rows.iter().map(String::as_str)) {
        return Err(invalid("Data Table coverage differs"));
    }
    let user_rows: Vec<String> =
        serde_json::from_value(data["fieldInventory"]["userData"]["report"].clone())?;
    if !report
        .lines()
        .filter(|line| line.starts_with("UserDataField\t") || line.starts_with("UserDataReview\t"))
        .eq(user_rows.iter().map(String::as_str))
    {
        return Err(invalid("UserData fields or selector diagnostics differ"));
    }
    media(&data, &report)?;
    typed_values(&data, &report)?;
    selectors(&data, &report)?;
    xml_controls(&data, &report)?;
    timers(&data, &report)?;
    clocks::check(&data["countdowns"], &report)?;
    triggers(&data, &report)?;
    area_aliases(&data, &report)?;
    area_transfers(&data, &report)?;
    sight::verify(&data, &report)?;
    let family = &data["fieldInventory"]["dialogBuilders"];
    let notes: Vec<String> = serde_json::from_value(family["report"].clone())?;
    let shared: Vec<String> = serde_json::from_value(family["shared"].clone())?;
    let reference: std::collections::HashSet<_> = report.lines().collect();
    private_ui::verify(&data, &report)?;
    live_ui::verify(&family["live"], &report)?;
    for row in &shared {
        if !reference.contains(row.as_str()) {
            return Err(invalid(format!("Unexpected shared evidence {row}")));
        }
    }
    let mut factories: Vec<_> = notes
        .iter()
        .chain(&shared)
        .map(String::as_str)
        .filter(|s| s.starts_with("SharedFactory\t"))
        .filter_map(|s| s.split('\t').nth(2))
        .collect();
    let mut emitted: Vec<_> = family["sharedSteps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["path"].as_str())
        .chain(
            family["captions"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(p, _)| p.as_str()),
        )
        .collect();
    factories.sort_unstable();
    emitted.sort_unstable();
    if factories != emitted {
        return Err(invalid("Shared constructors and emitted steps differ"));
    }
    let claims = |line: &str| {
        line.starts_with("Shared")
            || line.starts_with("AttachedButton50\t")
            || line.starts_with("BroadcastButton50\t")
            || line.starts_with("DerivedArt50\t")
            || line.starts_with("ChildPresence48\t")
            || line.starts_with("ChildRebind\t")
            || line.starts_with("ImageRebind\t")
            || line.starts_with("DelayedClick49\t")
            || line.starts_with("ActiveCaption50\t")
            || line.starts_with("WindowPreset\t")
    };
    let mut actual_claims = notes
        .iter()
        .chain(&shared)
        .map(String::as_str)
        .filter(|s| claims(s))
        .collect::<Vec<_>>();
    let mut expected_claims = report.lines().filter(|s| claims(s)).collect::<Vec<_>>();
    actual_claims.sort_unstable();
    expected_claims.sort_unstable();
    if actual_claims != expected_claims {
        return Err(invalid(format!(
            "Constructor evidence differs: {} native, {} reference",
            actual_claims.len(),
            expected_claims.len()
        )));
    }
    let children: std::collections::HashSet<_> = family["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s[0].as_str())
        .collect();
    let projected: std::collections::HashSet<_> = report
        .lines()
        .filter_map(|s| {
            s.strip_prefix("WindowEdge49\tControl\t")?
                .split('\t')
                .next()
        })
        .collect();
    let scoped = |s: &str| {
        let mut cols = s.split('\t');
        match cols.next() {
            Some(
                "BuilderControl49" | "BuilderEvent49" | "BuilderAnchor49" | "BuilderCheckbox49"
                | "SlotEffects50" | "SlotClick50",
            ) => return true,
            Some("StockSample49") => return cols.nth(1).is_some_and(|p| !projected.contains(p)),
            Some("SelectionUse50") => return cols.nth(2).is_some_and(|p| !projected.contains(p)),
            _ => {}
        }
        (s.starts_with("Builder")
            || matches!(
                s.split('\t').next(),
                Some(
                    "StagedInheritance49"
                        | "StagedChild49"
                        | "ChildClick49"
                        | "ChildChecked49"
                        | "ChildSelection69"
                        | "ChildPointer50"
                )
            ))
            && s.split('\t').nth(2).is_some_and(|p| children.contains(p))
    };
    let mut native: Vec<_> = notes
        .iter()
        .map(String::as_str)
        .filter(|s| scoped(s))
        .collect();
    let mut reference: Vec<_> = report.lines().filter(|s| scoped(s)).collect();
    native.sort_unstable();
    reference.sort_unstable();
    if native != reference {
        return Err(invalid(format!(
            "Builder evidence differs: {} native, {} reference",
            native.len(),
            reference.len()
        )));
    }
    for path in family["registered"].as_array().into_iter().flatten() {
        let name = path
            .as_str()
            .ok_or_else(|| invalid("Invalid registered window"))?;
        let prefix = format!("ScalarWidgetFactory\tDialog\t{name}\t");
        if !report.lines().any(|line| line.starts_with(&prefix)) {
            return Err(invalid(format!("No include constructor for {name}")));
        }
    }
    for note in notes.iter().filter(|s| s.starts_with("DialogLifetime\t")) {
        if !report.lines().any(|line| line == note) {
            return Err(invalid(format!("Unexpected retirement {note}")));
        }
    }
    sentinels(&data, &report)?;
    let expected = paths(&report);
    // External bank handles are diagnostics, never portable field values.
    let mut notices: Vec<String> =
        serde_json::from_value(data["scriptStorage"]["bankDiagnostics"].clone())?;
    if let Some(rows) = data.get("libraryState") {
        let diagnostics: Vec<String> = serde_json::from_value(rows.clone())?;
        notices.extend(diagnostics);
    }
    if let Some(rows) = data.get("profileAliases") {
        let aliases: Vec<String> = serde_json::from_value(rows.clone())?;
        for entry in aliases {
            let path = entry
                .strip_prefix("ExternalBank\tbank\t")
                .and_then(|s| s.split_once('\t'))
                .map(|pair| pair.0)
                .ok_or_else(|| invalid("Malformed profile alias"))?;
            if !bank_handles.contains(path) || !actual.remove(path) {
                return Err(invalid(format!("Missing or duplicate bank alias {path}")));
            }
            notices.push(entry);
        }
    }
    let joined = notices.join("\n");
    let expected_banks = banks(&report);
    let native_banks = banks(&joined);
    if expected.is_empty() && expected_banks.is_empty() {
        return Err(invalid("No field records in reference report"));
    }
    let actual: BTreeSet<_> = actual.iter().map(String::as_str).collect();
    let missing: Vec<_> = expected.difference(&actual).copied().collect();
    let extra: Vec<_> = actual.difference(&expected).copied().collect();
    println!(
        "{} matched, {} reference only, {} native only",
        expected.len() - missing.len(),
        missing.len(),
        extra.len()
    );
    let skips_mismatch = skipped(&report) != skipped(&joined);
    if skips_mismatch {
        eprintln!(
            "Skipped library rows differ: reference {:?}, native {:?}",
            skipped(&report),
            skipped(&joined)
        );
    }
    let bank_mismatch = expected_banks != native_banks;
    if bank_mismatch {
        eprintln!(
            "External bank handles differ: reference {expected_banks:?}, native {native_banks:?}"
        );
    }
    if skips_mismatch || bank_mismatch || !missing.is_empty() || !extra.is_empty() {
        for name in missing {
            eprintln!("reference only\t{name}");
        }
        for name in extra {
            eprintln!("native only\t{name}");
        }
        return Err(invalid("Field inventories differ"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn relative_timestamps_are_distinct_from_ordinary_fixed_values() {
        let report = "ClockAge50\tfixed\tlast[i0]\tclock\t11";
        let data = serde_json::json!({"clockAges":{"last[i0]":"clock"},"typedValues":{"types":{"last[i0]":"fixed"},"steps":[["last[i0]",[["i0","11"]]]]}});
        super::typed_values(&data, report).unwrap();
        for bad in [
            report.replace("11", "1"),
            report.replace("clock", "other"),
            String::new(),
        ] {
            assert!(super::typed_values(&data, &bad).is_err());
        }
    }

    #[test]
    fn typed_transfers_reject_missing_duplicate_or_retyped_fields_and_extra_ui_ids() {
        let report =
            "Supported\tint\tgold\tTyped checkpoint value\nSupported\tControl\ticon\tStatic UI";
        let mut data =
            serde_json::json!({"typedValues":{"types":{"gold":"int"},"steps":[["gold"]]}});
        super::typed_values(&data, report).unwrap();
        for bad in [
            serde_json::json!([]),
            serde_json::json!([["gold"], ["gold"]]),
        ] {
            data["typedValues"]["steps"] = bad;
            assert!(super::typed_values(&data, report).is_err());
        }
        data["typedValues"] = serde_json::json!({"types":{"gold":"fixed"},"steps":[["gold"]]});
        assert!(super::typed_values(&data, report).is_err());
        data["typedValues"] =
            serde_json::json!({"types":{"gold":"int","icon":"int"},"steps":[["gold"],["icon"]]});
        assert!(super::typed_values(&data, report).is_err());
    }

    #[test]
    fn sentinel_reads_need_typed_ast_evidence() {
        let mut data = serde_json::json!({"fieldInventory":{"hints":{"x":"Control"},"sentinels":{"readers":{"x":["read"]}}}});
        let report="Supported\tControl\tx\tEmpty handle. No reachable constructor. Value checked after load.\nEmptyControl50\tControl\tx\tread";
        data["emptyUI"] =
            serde_json::json!({"report":report.lines().collect::<Vec<_>>(),"steps":[["x",[],[]]]});
        super::sentinels(&data, report).unwrap();
        assert!(super::sentinels(&data, &report.replace("read", "other")).is_err());
        assert!(super::sentinels(&data, report.lines().next().unwrap()).is_err());
    }
    #[test]
    fn area_receipts_require_the_same_field_and_ordinal_order() {
        let rows =
            ums_galaxy::inventory::projection::alias_notes("spawn", &["2".into(), "14".into()]);
        let report = rows.join("\n");
        let mut data = serde_json::json!({"areaAliases":{"report":rows,"steps":[["spawn",[],[]]],"staticRefs":{"spawn":["2","14"]}}});
        super::area_aliases(&data, &report).unwrap();
        data["areaAliases"]["steps"][0][0] = serde_json::json!("next");
        assert!(super::area_aliases(&data, &report).is_err());
        data["areaAliases"]["steps"][0][0] = serde_json::json!("spawn");
        data["areaAliases"]["staticRefs"]["spawn"] = serde_json::json!(["14", "2"]);
        assert!(super::area_aliases(&data, &report).is_err());
    }
    #[test]
    fn trigger_receipt_cannot_replace_the_actual_transfer() {
        let row = "Supported\ttrigger\tgate\tCaptured";
        let mut data = serde_json::json!({"triggerPlan":{"report":[row],"steps":[["gate",[],[]]]}});
        super::triggers(&data, row).unwrap();
        data["triggerPlan"]["steps"] = serde_json::json!([]);
        assert!(super::triggers(&data, row).is_err());
    }

    #[test]
    fn timer_receipts_require_the_same_live_clock_and_all_targets() {
        let mut data = serde_json::json!({"fieldInventory":{"clockReads":[],"timerWindows":{"clocks":{"w":"a"}},"startup":{"triggers":{"t":["cb",[]]},"filters":{"t":["a","b"]},"timers":["a","b"]}}});
        let rows = "WindowClock49\tTimerWindow\tw\ta\nTimerFilter49\ttrigger\tt\tcb\ta\tb";
        assert!(super::timers(&data, rows).is_ok());
        assert!(super::timers(&data, &rows.replace("w\ta", "w\tb")).is_err());
        assert!(super::timers(&data, &rows.replace("cb\ta\tb", "cb\tb\ta")).is_err());
        data["fieldInventory"]["startup"]["timers"] = serde_json::json!(["a"]);
        assert!(super::timers(&data, rows).is_err());
    }

    #[test]
    fn selector_order_and_multiplicity_are_significant() {
        let data = serde_json::json!({"keyInputs":{},"unitInputs":{},"namedInputs":{"t":[1,"watch",2,"digest"]},"references":{"regions":[4,9]}});
        let row = "NamedInput50\ttrigger\tt\twatch\t1\t2\tdigest\t4,9";
        assert!(super::selectors(&data, row).is_ok());
        for changed in [
            row.replace("4,9", "9,4"),
            row.replace("digest", "different"),
            format!("{row}\n{row}"),
            String::new(),
        ] {
            assert!(super::selectors(&data, &changed).is_err());
        }
    }

    #[test]
    fn external_bank_is_not_a_stored_value() {
        let row = "ExternalBank\tbank\tprofile\tHandle only";
        assert!(super::paths(row).is_empty());
        assert!(super::banks(row).contains("profile"));
    }

    #[test]
    fn one_path_even_with_repeated_diagnostics_and_never_a_call_site() {
        let rows="\u{feff}Supported\tPing\tplaced\nPersistentMarker\tPing\tplaced\nPartial\tControl\tbutton\nGalaxyCall\ta:1\tother\nDispatchArray\ttrigger\tstage[i0]\n";
        assert_eq!(
            super::paths(rows).into_iter().collect::<Vec<_>>(),
            ["button", "placed", "stage[i0]"]
        );
    }
}

#[test]
fn media_ownership_is_separate_from_typed_transfers() {
    let mut proof = serde_json::json!({"media":{
        "types":{"clip":"sound"},"steps":[["clip",[],[]]],"deferred":[],
        "absent":["clip"],"transferred":["arg"],"repaint":["icon"]
    }});
    let report="Supported\tsound\tclip\tAST invariant null. Explicit bank marker\nTransientArgument\tactor\targ\tInvocation\nPartial\tactor\ticon\tObserved actor templates and destruction.";
    media(&proof, report).unwrap();
    for key in ["transferred", "repaint", "absent", "steps"] {
        let saved = proof["media"][key].take();
        proof["media"][key] = serde_json::json!([]);
        assert!(media(&proof, report).is_err());
        proof["media"][key] = saved;
    }
}

#[test]
fn film_markers_require_a_matching_supported_field() {
    let mut proof = serde_json::json!({"media":{
        "types":{"clip":"Cutscene","active":"Cutscene"},
        "steps":[["clip",[],[]],["active",[],[]]],"deferred":[],
        "absent":["clip"],"transferred":[],"repaint":[]
    }});
    let report="Supported\tCutscene\tclip\tAST invariant c_cutsceneNone. Explicit bank marker\nPartial\tCutscene\tactive\tEstimated cursor";
    media(&proof, report).unwrap();
    assert!(media(&proof, &report.replace("Supported", "Partial")).is_err());
    proof["media"]["absent"] = serde_json::json!(["active"]);
    assert!(media(&proof, report).is_err());
}

#[test]
fn xml_inventory_requires_every_cell_exactly_once() {
    let a = "LayoutBinding\tButton\tfield[i0]\ti0==0 UI/A";
    let b = "LayoutBinding\tButton\tfield[i0]\ti0==2 UI/B";
    let plan =
        serde_json::json!({"xmlControls":{"notes":[a,b],"steps":[["field[i0]","save","load"]]}});
    let report = format!("{b}\n{a}");
    assert!(xml_controls(&plan, &report).is_ok());
    let mut missing = plan.clone();
    missing["xmlControls"]["steps"] = serde_json::json!([]);
    assert!(xml_controls(&missing, &report).is_err());
    assert!(xml_controls(&plan, a).is_err());
    assert!(xml_controls(&plan, &report.replace("UI/A", "UI/B")).is_err());
    assert!(xml_controls(&plan, &format!("{report}\n{b}")).is_err());
}
