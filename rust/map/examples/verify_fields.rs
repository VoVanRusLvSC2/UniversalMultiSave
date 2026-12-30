//! Compare declaration paths against a separate expanded-build report.
//! A field may have multiple diagnostics. A matching path says nothing about
//! the runtime codec, its status or the success of a subsequent restore.
use serde_json::Value;
use std::{collections::BTreeSet, env, fs, io, path::PathBuf};
use ums_galaxy::storage::Field;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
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
