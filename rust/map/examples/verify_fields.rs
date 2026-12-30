//! Compare declaration paths against a separate expanded-build report.
//! A field may have multiple diagnostics. A matching path says nothing about
//! the runtime codec, its status or the success of a subsequent restore.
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

/// Check the reason a handle can use an integer slot. A declaration by
/// itself does not establish that an assignment is unreachable.
fn sentinels(data: &Value, report: &str) -> io::Result<()> {
    use ums_galaxy::{inventory::policy::Widget, transfer::registry::layout::declaration};
    let inventory = &data["fieldInventory"];
    let proof = &inventory["sentinels"];
    let mut expected = vec![];
    let mut actual = vec![];
    for line in report.lines() {
        let mut parts = line.splitn(4, '\t');
        let (Some(tag), Some(kind @ ("Control" | "Dialog")), Some(path), Some(note)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if tag == "EmptyControl50" {
            actual.push(line);
            continue;
        }
        let name = declaration(path);
        let widget = match (tag, note) {
            ("Supported", text) if text.starts_with("AST default only.") => {
                if proof["vacant"][&name] != kind {
                    return Err(invalid(format!("Missing default proof for {path}")));
                }
                Widget::Vacant
            }
            ("Supported", text) if text.starts_with("Empty handle. No reachable constructor.") => {
                let readers: Vec<String> = serde_json::from_value(proof["readers"][path].clone())?;
                Widget::Sentinel(readers.join(","))
            }
            ("DefaultOnly", _) => {
                let (owner_kind, wrapper): (String, String) =
                    serde_json::from_value(proof["dormant"][path].clone())?;
                if owner_kind != kind {
                    return Err(invalid(format!("Wrong dormant type for {path}")));
                }
                Widget::Dormant(wrapper)
            }
            _ => continue,
        };
        if inventory["hints"][&name] != kind {
            return Err(invalid(format!("Missing type evidence for {path}")));
        }
        actual.push(line);
        expected.extend(widget.report(path, kind));
    }
    expected.sort_unstable();
    actual.sort_unstable();
    if actual != expected {
        return Err(invalid("Empty control readers differ"));
    }
    Ok(())
}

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
    selectors(&data, &report)?;
    timers(&data, &report)?;
    triggers(&data, &report)?;
    area_aliases(&data, &report)?;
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
    fn sentinel_reads_need_typed_ast_evidence() {
        let data = serde_json::json!({"fieldInventory":{"hints":{"x":"Control"},"sentinels":{"readers":{"x":["read"]}}}});
        let report="Supported\tControl\tx\tEmpty handle. No reachable constructor. Value checked after load.\nEmptyControl50\tControl\tx\tread";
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
