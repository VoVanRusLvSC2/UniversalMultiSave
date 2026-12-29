//! Merge the expanded compiler's transfer ledger into the analysis.
//! A routing note can contain a field name identical to a verdict. Only
//! the first column owns the verdict. The legacy risk list also includes
//! nested diagnostics and must stay separate from field counts.
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn risk(cell: &str) -> bool {
    matches!(
        cell,
        "Unsupported"
            | "Unstable"
            | "AdapterBypass"
            | "TypeAuditIncomplete"
            | "ExternalSkipped"
            | "RegionFrame"
            | "GuardedWait"
            | "NativeWait"
            | "LibraryWait"
            | "Blocked"
    )
}

pub fn inspect(text: &str) -> Value {
    let mut rows = vec![];
    let mut risks = vec![];
    let mut groups = BTreeMap::new();
    let mut counts = BTreeMap::from([
        ("Supported", 0usize),
        ("Partial", 0),
        ("Unsupported", 0),
        ("Blocked", 0),
    ]);
    for line in text.trim_start_matches('\u{feff}').lines() {
        let row: Vec<_> = line.split('\t').collect();
        if let Some(total) = counts.get_mut(row[0]) {
            *total += 1;
        }
        if let ["Partial", kind, _, reason, ..] = row.as_slice() {
            *groups.entry((*kind, *reason)).or_insert(0usize) += 1;
        }
        if row.iter().any(|cell| risk(cell)) {
            risks.push(row.clone());
        }
        rows.push(row);
    }
    let mut causes: Vec<_> = groups
        .into_iter()
        .map(|((kind, reason), count)| (count, kind, reason))
        .collect();
    causes.sort_by_key(|row| std::cmp::Reverse(row.0));
    json!({"coverage":rows,"risks":risks,"fieldCounts":counts,"partialGroups":causes})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_risks_and_partial_fields_have_independent_counts() {
        let data=inspect("\u{feff}Partial\tControl\ta\tLost parent\r\nPartial\tDialog\tb\tUnknown\nPartial\tControl\tc\tLost parent\nDiagnostic\tBlocked\t\nSupported\tDialog\td\n");
        assert_eq!(
            data["fieldCounts"],
            json!({"Supported":1,"Partial":3,"Unsupported":0,"Blocked":0})
        );
        assert_eq!(
            data["partialGroups"],
            json!([[2, "Control", "Lost parent"], [1, "Dialog", "Unknown"]])
        );
        assert_eq!(data["risks"], json!([["Diagnostic", "Blocked", ""]]));
        assert_eq!(data["coverage"].as_array().unwrap().len(), 5);
    }
}
