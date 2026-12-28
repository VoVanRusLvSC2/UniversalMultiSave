//! Evidence ties verification to the exact script inputs read by the compiler.
use crate::components::{digest, invalid, relative};
use crate::sources;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

#[derive(Debug, PartialEq)]
pub struct Snapshot {
    pub files: BTreeMap<String, String>,
    pub external: Vec<String>,
}

// Keep historical reports byte-compatible, including surrogate pairs for
// non-BMP paths. Keys must follow the same lexicographic order across hosts.
fn quoted(s: &str) -> String {
    let json = serde_json::to_string(s).expect("strings are JSON serializable");
    let mut out = String::new();
    for c in json.chars() {
        if c < '\u{7f}' {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

impl Snapshot {
    pub fn capture(folder: &Path) -> io::Result<Self> {
        let (scripts, external) = sources::local(folder)?;
        let mut files = BTreeMap::new();
        for (path, _) in scripts {
            files.insert(relative(folder, &path)?, digest(&path)?);
        }
        for name in ["Triggers", "DocumentInfo", "BankList.xml"] {
            let path = folder.join(name);
            if path.is_file() {
                files.insert(name.into(), digest(&path)?);
            }
        }
        Ok(Self { files, external })
    }

    pub fn record(&self, role: &str) -> String {
        let external = self
            .external
            .iter()
            .map(|name| quoted(name))
            .collect::<Vec<_>>()
            .join(", ");
        let files = self
            .files
            .iter()
            .map(|(name, hash)| format!("{}: {}", quoted(name), quoted(hash)))
            .collect::<Vec<_>>()
            .join(", ");
        format!("ScriptSnapshot\t{role}\t{{\"externalIncludes\": [{external}], \"files\": {{{files}}}}}\n")
    }

    pub fn verify(&self, report: &str, role: &str) -> io::Result<()> {
        let prefix = format!("ScriptSnapshot\t{role}\t");
        let mut rows = report.lines().filter_map(|line| line.strip_prefix(&prefix));
        let bad = || {
            invalid(format!(
                "Expected one {role} snapshot. Rebuild the map and report together."
            ))
        };
        let row = rows.next().ok_or_else(bad)?;
        if rows.next().is_some() {
            return Err(bad());
        }
        let doc: Value = serde_json::from_str(row).map_err(|_| bad())?;
        let expected = doc["files"].as_object().ok_or_else(bad)?;
        let keys: BTreeSet<_> = expected.keys().chain(self.files.keys()).collect();
        let mut changed: Vec<_> = keys
            .into_iter()
            .filter(|name| {
                match (
                    expected.get(*name).and_then(|v| v.as_str()),
                    self.files.get(*name),
                ) {
                    (Some(a), Some(b)) => a != b,
                    _ => true,
                }
            })
            .map(String::as_str)
            .collect();
        if doc["externalIncludes"] != serde_json::json!(&self.external) {
            changed.push("external include list");
        }
        if changed.is_empty() {
            return Ok(());
        }
        Err(invalid(format!(
            "Script inputs changed. Rebuild before testing: {}",
            changed.join(", ")
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_must_match_one_snapshot() {
        let mut s = Snapshot {
            files: BTreeMap::from([("Ж🌄".to_owned(), "x".to_owned())]),
            external: vec![],
        };
        let row = s.record("Edit");
        assert_eq!(row,"ScriptSnapshot\tEdit\t{\"externalIncludes\": [], \"files\": {\"\\u0416\\ud83c\\udf04\": \"x\"}}\n");
        s.verify(&row, "Edit").unwrap();
        assert!(s.verify(&row.repeat(2), "Edit").is_err());
        assert!(s.verify(&row, "Game").is_err());
        s.files.clear();
        assert!(s.verify(&row, "Edit").is_err());
    }
}
