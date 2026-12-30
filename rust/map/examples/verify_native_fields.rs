//! Cross-check the Rust report against a separate --compile-handlers artifact.
//! The reference-host report has its own vocabulary and verifier (verify_fields).
//! This checks field ownership and dimensions. Packed code and runtime behavior
//! need separate checks even if all declarations match.
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
};
use ums_galaxy::storage::Field;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[derive(Debug)]
struct Record<'a> {
    status: &'a str,
    kind: &'a str,
    detail: &'a str,
}

type Records<'a> = BTreeMap<&'a str, Record<'a>>;

fn records(report: &str) -> io::Result<Records<'_>> {
    let mut found = Records::new();
    for row in report.trim_start_matches('\u{feff}').lines() {
        let mut cols = row.splitn(4, '\t');
        let status = cols.next().unwrap();
        if !matches!(
            status,
            "Supported"
                | "Partial"
                | "Blocked"
                | "Unsupported"
                | "Unstable"
                | "Unused"
                | "ExternalBank"
                | "TimerRegistry"
                | "DispatchArray"
                | "TriggerFactory"
        ) {
            continue;
        }
        let (Some(kind), Some(path), Some(detail)) = (cols.next(), cols.next(), cols.next()) else {
            return Err(invalid(format!("Incomplete receipt {row}")));
        };
        if path.is_empty()
            || kind.is_empty()
            || detail.is_empty()
            || found
                .insert(
                    path,
                    Record {
                        status,
                        kind,
                        detail,
                    },
                )
                .is_some()
        {
            return Err(invalid(format!("Empty or duplicate field receipt {row}")));
        }
    }
    if found.is_empty() {
        return Err(invalid("No native field receipts"));
    }
    Ok(found)
}

// Some handles are declared as int. Demand evidence for every refinement.
// A projection has no editor declaration of its own. Its typed head must exist.
fn declarations(
    data: &Value,
    report: &str,
    records: &Records,
) -> io::Result<BTreeMap<String, Value>> {
    let mut axes = BTreeMap::new();
    let mut bindings = BTreeSet::new();
    let mut heads = BTreeMap::new();
    for line in report.lines() {
        let cols = line.split('\t').collect::<Vec<_>>();
        match cols.as_slice() {
            ["LayoutBinding", kind, path, ..] if kind.starts_with("c_triggerControlType") => {
                bindings.insert(*path);
            }
            ["SelectionReadback50", "Control", path, ..] => {
                bindings.insert(*path);
            }
            ["PlayerHead49", kind @ ("Control" | "Dialog"), source, path, panel, _, _] => {
                if heads.insert(*path, (*kind, *source, *panel)).is_some() {
                    return Err(invalid(format!("Duplicate private head {path}")));
                }
            }
            ["PlayerHead49", ..] => return Err(invalid(format!("Malformed head {line}"))),
            _ => {}
        }
    }
    for section in ["editorStorage", "scriptStorage"] {
        let fields: Vec<Field> = serde_json::from_value(data[section]["fields"].clone())?;
        for (path, ty, dims) in fields {
            let item = records
                .get(path.as_str())
                .ok_or_else(|| invalid(format!("Missing {section} field {path}")))?;
            if item.kind != ty {
                let mut family = path.clone();
                for (index, _) in &dims {
                    family = family.replace(&format!("[{index}]"), "[]");
                }
                let hinted = data["fieldInventory"]["hints"][&family] == item.kind;
                let bound = item.kind == "Control" && bindings.contains(path.as_str());
                if ty != "int" || !(hinted || bound) {
                    return Err(invalid(format!(
                        "Unexplained type change on {path}: {ty} to {}",
                        item.kind
                    )));
                }
            }
            if axes
                .insert(path.clone(), serde_json::to_value(dims)?)
                .is_some()
                || heads.contains_key(path.as_str())
            {
                return Err(invalid(format!("Duplicate declaration {path}")));
            }
        }
    }
    for (&path, &(kind, source, panel)) in &heads {
        let valid = axes.contains_key(source)
            && records[source].kind == kind
            && records.get(path).is_some_and(|r| r.kind == kind)
            && heads
                .get(panel)
                .is_some_and(|&(ty, _, root)| ty == "Dialog" && root == panel)
            && (kind != "Dialog" || panel == path);
        if !valid {
            return Err(invalid(format!("Unbound private field {path}")));
        }
    }
    for path in records.keys() {
        if !axes.contains_key(*path) && !heads.contains_key(path) {
            return Err(invalid(format!("Undeclared receipt {path}")));
        }
    }
    Ok(axes)
}

fn transfers(
    plan: &Value,
    axes: &BTreeMap<String, Value>,
    expected: BTreeMap<&str, &str>,
    group: &str,
) -> io::Result<()> {
    let types = plan["types"]
        .as_object()
        .ok_or_else(|| invalid("Missing type table"))?;
    let steps = plan["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing transfer steps"))?;
    let mut visited = BTreeSet::new();
    for step in steps {
        let path = step[0]
            .as_str()
            .ok_or_else(|| invalid("Missing step path"))?;
        let kind = types
            .get(path)
            .and_then(Value::as_str)
            .ok_or_else(|| invalid(format!("Missing {group} type {path}")))?;
        if !visited.insert(path)
            || axes.get(path) != Some(&step[1])
            || expected.get(path) != Some(&kind)
        {
            return Err(invalid(format!(
                "Misbound or duplicate {group} transfer {path}"
            )));
        }
    }
    if expected.len() != steps.len() || types.len() != steps.len() {
        return Err(invalid(format!(
            "{group} has {} receipts, {} types and {} steps",
            expected.len(),
            types.len(),
            steps.len()
        )));
    }
    Ok(())
}

// The native report groups timestamps with typed fields. Verify the actual
// clock binding in all three stages so a plain fixed transfer cannot pass.
fn clock_owners(data: &Value, rows: &Records) -> io::Result<()> {
    let mut ages: BTreeMap<String, String> = serde_json::from_value(data["clockAges"].clone())?;
    for step in data["typedValues"]["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing typed steps"))?
    {
        let path = step[0]
            .as_str()
            .ok_or_else(|| invalid("Missing clock path"))?;
        let source = [&step[2][0][0], &step[2][0][1], &step[2][1][0]]
            .map(|s| s.as_str().unwrap_or_default());
        let Some(timer) = ages.remove(path) else {
            if source.iter().any(|s| {
                ["UMSF50_SaveAge(", "UMSF50_CheckAge(", "UMSF50_LoadAge("]
                    .iter()
                    .any(|t| s.contains(t))
            }) {
                return Err(invalid(format!("Unregistered age transfer {path}")));
            }
            continue;
        };
        let expected = [
            format!("UMSF50_SaveAge(k,{timer},{path})"),
            format!("UMSF50_CheckAge(k,{timer})"),
            format!("{path}=UMSF50_LoadAge(k,{timer})"),
        ];
        if !rows
            .get(path)
            .is_some_and(|r| r.kind == "fixed" && r.status == "Supported")
            || rows.get(timer.as_str()).map(|r| r.kind) != Some("timer")
            || step[1].as_array().map(Vec::len) != Some(1)
            || source
                .into_iter()
                .zip(expected)
                .any(|(s, expected)| s.matches(&expected).count() != 1)
        {
            return Err(invalid(format!("Incorrect clock owner for {path}")));
        }
    }
    if !ages.is_empty() {
        return Err(invalid(format!("Missing clock transfers: {ages:?}")));
    }
    Ok(())
}

fn verify(data: &Value, report: &str) -> io::Result<usize> {
    let rows = records(report)?;
    let axes = declarations(data, report, &rows)?;
    clock_owners(data, &rows)?;
    let mut typed = BTreeMap::new();
    let mut media = BTreeMap::new();
    let mut owners = BTreeMap::<_, BTreeSet<_>>::new();
    for (&path, row) in &rows {
        if row.status == "Supported" && row.detail == "Native field transfer" {
            typed.insert(path, row.kind);
        }
        if !matches!(row.status, "Partial" | "Supported") {
            continue;
        }
        match row.kind {
            "actor" if row.detail.starts_with("Invocation-owned reference.") => {
                owners.entry("transferred").or_default().insert(path);
            }
            "actor"
                if row
                    .detail
                    .starts_with("Observed actor templates and destruction.") =>
            {
                owners.entry("repaint").or_default().insert(path);
            }
            "actor" | "sound" | "Cutscene" | "Objective" => {
                media.insert(path, row.kind);
            }
            _ => {}
        }
    }
    transfers(&data["typedValues"], &axes, typed, "typed")?;
    transfers(&data["media"], &axes, media, "presentation")?;
    for group in ["transferred", "repaint"] {
        let planned: Vec<String> = serde_json::from_value(data["media"][group].clone())?;
        if !owners
            .entry(group)
            .or_default()
            .iter()
            .copied()
            .eq(planned.iter().map(String::as_str))
        {
            return Err(invalid(format!("Actor ownership differs for {group}")));
        }
    }
    Ok(axes.len())
}

fn main() -> io::Result<()> {
    let [artifact, report] = env::args_os()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| invalid("Expected handlers.json report.tsv"))?;
    let data: Value = serde_json::from_slice(&fs::read(artifact)?)?;
    if data["stage"] != "expanded-handlers" {
        return Err(invalid("Expected an Expanded handler artifact"));
    }
    let count = verify(&data, &fs::read_to_string(report)?)?;
    println!("{count} declarations matched");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn native_transfer_requires_one_owner_and_matching_dimensions() {
        let mut data = json!({
            "clockAges":{},
            "editorStorage":{"fields":[["x[i0]","int",[["i0","9"]]]]},
            "scriptStorage":{"fields":[]},
            "typedValues":{"types":{"x[i0]":"int"},"steps":[["x[i0]",[["i0","9"]],[]]]},
            "media":{"types":{},"steps":[],"transferred":[],"repaint":[]}
        });
        let row = "Supported\tint\tx[i0]\tNative field transfer";
        assert_eq!(verify(&data, row).unwrap(), 1);
        for bad in [
            format!("{row}\n{row}"),
            row.replace("int", "fixed"),
            row.replace("i0", "i1"),
            row.replace("Supported", "Partial"),
            format!("{row}\nPartial\tint\ty\tother"),
        ] {
            assert!(verify(&data, &bad).is_err());
        }
        data["typedValues"]["steps"][0][1][0][1] = json!("8");
        assert!(verify(&data, row).is_err());
    }

    #[test]
    fn age_transfer_uses_one_timer_for_every_phase() {
        let rows = records(
            "Supported\tfixed\tx[i0]\tNative field transfer\nPartial\ttimer\tt\tTracked clock",
        )
        .unwrap();
        let data = json!({"clockAges":{"x[i0]":"t"},"typedValues":{"steps":[["x[i0]",[["i0","11"]],[
            ["UMSF50_SaveAge(k,t,x[i0])","UMSF50_CheckAge(k,t)"],["x[i0]=UMSF50_LoadAge(k,t)",""]
        ]]]}});
        clock_owners(&data, &rows).unwrap();
        for pointer in [
            "/clockAges/x[i0]",
            "/typedValues/steps/0/2/0/0",
            "/typedValues/steps/0/2/0/1",
            "/typedValues/steps/0/2/1/0",
        ] {
            let mut bad = data.clone();
            *bad.pointer_mut(pointer).unwrap() = json!("other");
            assert!(clock_owners(&bad, &rows).is_err());
        }
    }

    #[test]
    fn projected_fields_must_have_a_declared_source_and_a_real_panel() {
        let data = json!({
            "editorStorage":{"fields":[["head","int",[]]]},
            "scriptStorage":{"fields":[]},
            "fieldInventory":{"hints":{"head":"Dialog"}}
        });
        let report="Supported\tDialog\thead\tprivate\nSupported\tDialog\tpanel[i0]\tprivate\nPlayerHead49\tDialog\thead\tpanel[i0]\tpanel[i0]\tworker\tseat";
        let check = |s: &str| declarations(&data, s, &records(s).unwrap());
        check(report).unwrap();
        assert!(check(&report.replace("head\tpanel", "other\tpanel")).is_err());
        assert!(check(&report.replace("\tpanel[i0]\tworker", "\tmissing\tworker")).is_err());
        assert!(check(&report.replace("Dialog", "Control")).is_err());
    }
}
