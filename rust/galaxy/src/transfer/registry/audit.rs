//! File-local report index. The allocator never consumes diagnostic candidates.
//! In particular an unclaimed LastCreated read can explain a missing binding
//! without granting ownership to any factory that happened to precede it.
use super::{Evidence, Registry};
use crate::transfer::contracts::unique_slots;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Key = (String, String);
type Labels = BTreeMap<usize, BTreeSet<String>>;
type Rows = BTreeMap<String, Vec<Value>>;

pub fn unique_indices(names: Vec<String>) -> Vec<usize> {
    let rows = names.into_iter().enumerate().map(|(i, name)| (i, name, ()));
    let mut indices: Vec<_> = unique_slots(rows, &[()]).into_values().collect();
    indices.sort_unstable();
    indices
}

#[derive(Default)]
pub struct Audit {
    labels: Labels,
    origins: BTreeMap<usize, Value>,
    failures: BTreeMap<usize, Value>,
    controls: Rows,
    dialogs: Rows,
    events: Rows,
    reads: BTreeMap<Key, Vec<Value>>,
}

fn effects(rows: Vec<Vec<Value>>, minimum: usize) -> Result<Rows, String> {
    let names = rows
        .iter()
        .map(|row| {
            if row.len() < minimum {
                return Err("Incomplete UI effect summary".to_owned());
            }
            row[0]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "Missing UI effect name".into())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut rows = rows;
    Ok(unique_indices(names)
        .into_iter()
        .map(|index| {
            let mut row = std::mem::take(&mut rows[index]);
            let name = row.remove(0).as_str().unwrap().to_owned();
            (name, row)
        })
        .collect())
}

fn annotations(rows: Vec<(usize, Value)>) -> Result<BTreeMap<usize, Value>, String> {
    rows.into_iter()
        .map(|(site, mut data)| {
            data.as_object_mut()
                .ok_or("Expected constructor metadata")?
                .insert("site".into(), site.into());
            Ok((site, data))
        })
        .collect()
}

fn present(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64() != Some(0.0),
        Value::Array(v) => !v.is_empty(),
        Value::String(v) => !v.is_empty(),
        Value::Object(v) => !v.is_empty(),
    }
}

impl Audit {
    /// Only the diagnostic columns cross the boundary, and only on demand.
    pub fn new(input: &str, source: Option<&str>) -> Result<Self, String> {
        type Facts = (
            Vec<Vec<Value>>,
            Vec<Vec<Value>>,
            Vec<(usize, Value)>,
            Vec<(usize, Value)>,
            Vec<Vec<Value>>,
            Vec<(String, String, i64, Value, Value)>,
        );
        let (controls, dialogs, origins, failures, events, reads): Facts =
            serde_json::from_str(input).map_err(|e| format!("Invalid UI diagnostics: {e}"))?;
        let mut audit = Self {
            controls: effects(controls, 6)?,
            dialogs: effects(dialogs, 5)?,
            origins: annotations(origins)?,
            failures: annotations(failures)?,
            ..Self::default()
        };
        for mut row in events {
            let name = row
                .first()
                .and_then(Value::as_str)
                .ok_or("Missing retirement owner")?
                .to_owned();
            row.remove(0);
            audit
                .events
                .entry(name)
                .or_default()
                .push(Value::Array(row));
        }
        if !reads.is_empty() {
            // Recovery offsets have already been converted from UTF-16 to scalar positions.
            let mut lines = Vec::new();
            let mut length = 0;
            for ch in source.unwrap_or_default().chars() {
                if ch == '\n' {
                    lines.push(length);
                }
                length += 1;
            }
            for (name, kind, offset, previous, before) in reads {
                let mut row = json!({"offset":offset,"previous":previous,"before_wait":before});
                if offset >= 0 && offset < length {
                    row["line"] = (1 + lines.partition_point(|&at| at <= offset)).into();
                }
                audit.reads.entry((kind, name)).or_default().push(row);
            }
        }
        Ok(audit)
    }

    pub fn candidate(&mut self, site: usize, route: &str) {
        self.labels
            .entry(site)
            .or_default()
            .insert(route.to_owned());
    }

    pub fn private_names(
        &self,
        registry: &Registry,
        roots: &crate::transfer::Names,
    ) -> BTreeSet<Key> {
        let keys = |kind: &str, objects: &super::Objects| {
            objects
                .keys()
                .map(|n| (kind.to_owned(), n.clone()))
                .collect::<Vec<_>>()
        };
        keys("Control", &registry.controls)
            .into_iter()
            .chain(keys("Dialog", &registry.dialogs))
            .chain(self.reads.keys().cloned())
            .filter(|(_, name)| roots.contains(name.split(['.', '[']).next().unwrap_or("")))
            .collect()
    }

    fn untyped(&self, obj: &Evidence, out: &mut Value) {
        let pending: Vec<_> = obj
            .sites
            .keys()
            .filter(|i| obj.native.get(i).map(|v| v.len()) != Some(1))
            .collect();
        if pending.is_empty() {
            return;
        }
        out["untyped_sites"] = Value::Array(
            pending
                .iter()
                .map(|&i| json!([i, self.labels.get(i).cloned().unwrap_or_default()]))
                .collect(),
        );
        for (key, table) in [
            ("factory_origins", &self.origins),
            ("cursor_failures", &self.failures),
        ] {
            let issues: Vec<_> = pending
                .iter()
                .filter_map(|&i| table.get(i).cloned())
                .collect();
            if !issues.is_empty() {
                out[key] = Value::Array(issues);
            }
        }
    }

    pub fn describe(&self, registry: &Registry, kind: &str, name: &str) -> Value {
        let control = kind == "Control";
        let (objects, table) = if control {
            (&registry.controls, &self.controls)
        } else {
            (&registry.dialogs, &self.dialogs)
        };
        let missing = Evidence::default();
        let obj = objects.get(name).unwrap_or(&missing);
        let fact = table.get(name);
        let gap = if control { obj.gap(true) } else { "" };
        let stage = match fact {
            _ if !gap.is_empty() => gap,
            None => "no-summary",
            Some(f) if !control && f[0] != 1 => "multiple-or-missing",
            Some(f) if present(&f[3]) => "escapes",
            _ if control => "typed",
            Some(f) if present(&f[2]) => "child-sites",
            _ => "single",
        };
        let mut origins: Vec<_> = obj.sites.values().collect();
        origins.sort();
        let mut out = json!({
            "stage":stage,"origins":origins,"kinds":obj.kinds().into_iter().collect::<BTreeSet<_>>(),
            "writes":fact.map(|f|&f[1]),"escapes":fact.map(|f|&f[3]),
            "anchors":obj.anchors.iter().collect::<BTreeSet<_>>(),
            "retirements":self.events.get(name).filter(|_|!obj.sites.is_empty() || !obj.registrations.is_empty()).map(Vec::as_slice).unwrap_or_default(),
            "events":fact.filter(|_|control).map(|f|&f[2]),"registrations":obj.registrations.len()
        });
        if let Some(reads) = self.reads.get(&(kind.to_owned(), name.to_owned())) {
            out["unclaimed_reads"] = Value::Array(reads.clone());
        }
        if control {
            self.untyped(obj, &mut out);
            if let Some(f) = fact {
                out["factories"] = f[0].clone();
                out["baseline"] = f[4].clone();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::registry::Inventory;
    #[test]
    fn ambiguous_summaries_do_not_certify_an_array_or_a_window() {
        let mut data = Inventory::default();
        data.sites.push(("b".into(), "Control".into(), "w".into()));
        data.native.push((0, "Label".into()));
        let registry = data.compile().unwrap();
        let mut audit=Audit::new(r#"[[["b",[],[],[],[],[]],["b",[],[],[],["borrow"],[]]],[["w",1,[],[],[]],["w",1,[],[],[]]],[],[],[],[]]"#,None).unwrap();
        audit.candidate(0, "linkedControls");
        let control = audit.describe(&registry, "Control", "b");
        assert_eq!(control["stage"], "no-summary");
        assert_eq!(control["writes"], Value::Null);
        assert!(control.get("untyped_sites").is_none());
        assert_eq!(
            audit.describe(&registry, "Dialog", "w")["stage"],
            "no-summary"
        );
        assert_eq!(
            unique_indices(vec!["z".into(), "b".into(), "a".into(), "b".into()]),
            [0, 2]
        );
    }
    #[test]
    fn diagnostic_evidence_stays_local_to_one_tree() {
        let mut data = Inventory::default();
        data.sites.push(("b".into(), "Control".into(), "w".into()));
        let registry = data.compile().unwrap();
        let mut audit=Audit::new(r#"[[],[],[[0,{"site":55}]],[],[["b","destroy",0]],[["other","Control",2,"Wait","Create"],["other","Control",8,"",""]]]"#,Some("🎲\nread")).unwrap();
        for route in ["flowControls", "dispatchControls", "flowControls"] {
            audit.candidate(0, route);
        }
        let control = audit.describe(&registry, "Control", "b");
        assert_eq!(
            control["untyped_sites"],
            json!([[0, ["dispatchControls", "flowControls"]]])
        );
        assert_eq!(control["factory_origins"], json!([{"site":0}]));
        assert_eq!(control["retirements"], json!([["destroy", 0]]));
        let other = audit.describe(&registry, "Control", "other");
        assert_eq!(other["stage"], "no-publication");
        assert_eq!(other["unclaimed_reads"][0]["line"], 2);
        assert!(other["unclaimed_reads"][1].get("line").is_none());
        assert_eq!(
            audit
                .private_names(&registry, &["other".into()].into())
                .len(),
            1
        );
        assert!(!registry.controls.contains_key("other"));
    }
}
