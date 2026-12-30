//! Pair verdicts by type and declaration path, independently of row order.
//! A lower total can hide omitted fields or a different set of synthetic slots.
use crate::components::invalid;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use ums_galaxy::transfer::lifecycle::field_counts;

type Index<'a> = BTreeMap<(&'a str, &'a str), (&'a str, &'a str)>;

fn fields(report: &str) -> io::Result<Index<'_>> {
    let report = report.trim_start_matches('\u{feff}');
    let rows = report.lines().map(String::from).collect::<Vec<_>>();
    let counts = field_counts(&rows).map_err(invalid)?;
    if counts.is_empty() {
        return Err(invalid("Expected an Expanded field report"));
    }
    let mut fields = Index::new();
    for row in report.lines() {
        let mut cols = row.splitn(4, '\t');
        let status = cols.next().unwrap_or_default();
        if counts.contains_key(status) {
            let kind = cols.next().ok_or_else(|| invalid("Missing report kind"))?;
            let path = cols.next().ok_or_else(|| invalid("Missing report path"))?;
            fields.insert((kind, path), (status, cols.next().unwrap_or_default()));
        }
    }
    Ok(fields)
}

pub fn compare(reference: &str, candidate: &str) -> io::Result<Value> {
    let a = fields(reference)?;
    let b = fields(candidate)?;
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut changes = Vec::new();
    for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        let old = a.get(key).copied();
        let new = b.get(key).copied();
        let change = match (old, new) {
            (Some(_), None) => "missing",
            (None, Some(("Partial", _))) => "additionalPartial",
            (None, Some(_)) => "additionalOther",
            (Some(("Partial", _)), Some(("Supported", _))) => "resolved",
            (Some(("Supported", _)), Some(("Partial", _))) => "downgraded",
            (Some(("Partial", _)), Some(("Partial", _))) => "stillPartial",
            (Some((before, _)), Some((after, _))) if before != after => "changed",
            _ => continue,
        };
        *counts.entry(change).or_default() += 1;
        changes.push(
            json!({"kind":key.0,"path":key.1,"change":change,"reference":old,"candidate":new}),
        );
    }
    let summarize = |index: &Index<'_>| {
        let mut verdicts = BTreeMap::new();
        for (status, _) in index.values() {
            *verdicts.entry(*status).or_insert(0usize) += 1;
        }
        json!({"fields":index.len(),"counts":verdicts})
    };
    Ok(
        json!({"reference":summarize(&a),"candidate":summarize(&b),"transitions":counts,"details":changes}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_slots_are_separate_from_downgrades_and_missing_fields() {
        let a="\u{feff}Partial\tControl\tx\trestore\nSupported\tint\ty\tok\nSupported\tDialog\tz\tok\nPartial\tControl\tp\tpending\n";
        let b="Partial\tControl\tp\tpending\nPartial\tControl\ty\tnew kind\nPartial\tDialog\tz\told\nSupported\tControl\tx\tok\nWriter\tControl\tp\tunrelated";
        let result = compare(a, b).unwrap();
        assert_eq!(
            result["transitions"],
            json!({"missing":1,"additionalPartial":1,"resolved":1,"downgraded":1,"stillPartial":1})
        );
        assert_eq!(result["candidate"]["counts"]["Partial"], 3);
        assert_eq!(result["reference"]["fields"], 4);
    }
    #[test]
    fn empty_or_duplicate_reports_are_not_clean_builds() {
        let single = "Partial\tControl\tp\tpending\n";
        assert!(compare(single, "").is_err());
        assert!(compare(&single.repeat(2), single).is_err());
        assert!(compare(single, "Writer\tControl\tp").is_err());
    }
}
