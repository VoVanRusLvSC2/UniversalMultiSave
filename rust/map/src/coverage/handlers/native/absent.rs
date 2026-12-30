//! Bind invariant handles to the same dense marker transfers selected during
//! inspection. An idle timer window and a sound reference have distinct
//! sentinels. A tracked sound has its own playback record instead.
use super::{strings, Field, Module, Router};
use crate::coverage::handlers::values;
use serde_json::Value;
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::{
        policy::{Declarations, Field as Candidate, Widgets},
        values::Values,
    },
    transfer::{Names, Plan},
};

#[derive(Default)]
pub(super) struct Absent {
    notes: BTreeMap<String, Vec<String>>,
    pub playback: bool,
}

impl Absent {
    pub(super) fn bind(module: &Module, plan: &mut Plan, fields: &[Field]) -> Result<Self, String> {
        let mut out = Self::default();
        out.domain(plan, fields, &module.media, "sound")?;
        out.domain(plan, fields, &module.countdowns, "TimerWindow")?;
        Ok(out)
    }

    fn domain(
        &mut self,
        plan: &mut Plan,
        fields: &[Field],
        artifact: &Value,
        kind: &str,
    ) -> Result<(), String> {
        let mut absent = Names::new();
        for path in strings(&artifact["absent"])? {
            if artifact["types"][&path] != kind || !absent.insert(path.clone()) {
                return Err(format!("Invalid invariant {kind} field {path}"));
            }
        }
        let mut proofs: BTreeMap<String, Vec<String>> =
            serde_json::from_value(artifact["absentNotes"].clone()).map_err(|e| e.to_string())?;
        let mut selected = vec![];
        for f in fields.iter().filter(|f| f.kind == kind) {
            let path = &f.path;
            let empty = absent.remove(path);
            if !empty && kind != "sound" {
                continue;
            }
            if artifact["types"][path] != kind || plan.absent.contains(path) {
                return Err(format!("Conflicting {kind} transfer for {path}"));
            }
            let candidate = Candidate {
                path: path.clone(),
                kind: kind.to_owned(),
                axes: f.axes.clone(),
            };
            let notes = if empty {
                let proof = proofs
                    .remove(path)
                    .ok_or_else(|| format!("Missing invariant proof for {path}"))?;
                if proof.is_empty()
                    || proof.iter().any(|line| {
                        let mut cols = line.split('\t').skip(1);
                        cols.next() != Some(kind) || cols.next() != Some(path.as_str())
                    })
                {
                    return Err(format!("Invalid invariant evidence for {path}"));
                }
                plan.absent.insert(path.clone());
                proof
            } else {
                self.playback = true;
                Values::default()
                    .select(
                        &Declarations {
                            expanded: plan.expanded,
                            ..Default::default()
                        },
                        &Widgets::default(),
                        &candidate,
                        kind,
                        false,
                        &Names::new(),
                    )?
                    .notes
            };
            // Both codecs require a key and preflight even for empty array cells.
            plan.sparse.remove(path);
            self.notes.insert(path.clone(), notes);
            selected.push(candidate);
        }
        if !absent.is_empty() || !proofs.is_empty() {
            return Err(format!("Unmatched invariant {kind} evidence"));
        }

        // Compare both phase bodies and the bank checks, including axes and
        // binding keys. A path match alone does not establish a round trip.
        let steps = artifact["steps"]
            .as_array()
            .ok_or("Missing handle transfers")?;
        for actual in values::steps(selected, plan, &Router::default())? {
            let mut matching = steps.iter().filter(|s| s[0] == actual[0]);
            if matching.next() != Some(&actual) || matching.next().is_some() {
                return Err(format!("Inconsistent {kind} transfer for {}", actual[0]));
            }
        }
        Ok(())
    }

    pub(super) fn describe(&self, path: &str) -> Option<&[String]> {
        self.notes.get(path).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::handlers::countdowns::Clocks;
    use serde_json::json;
    use ums_galaxy::{
        inventory::lifetime::Handles,
        transfer::{references::empty, router::Route, Phase},
    };

    fn expanded() -> Plan {
        Plan {
            expanded: true,
            ..Default::default()
        }
    }

    fn field(name: &str, kind: &str) -> Field {
        Field {
            path: format!("{name}[i0]"),
            kind: kind.into(),
            axes: vec![("i0".into(), "3".into())],
        }
    }

    fn candidate(f: &Field) -> Candidate {
        Candidate {
            path: f.path.clone(),
            kind: f.kind.clone(),
            axes: f.axes.clone(),
        }
    }

    fn sounds() -> (Vec<Field>, Value) {
        let fields = vec![field("quiet", "sound"), field("music", "sound")];
        let mut handles = Handles::default();
        handles.empty.insert("quiet".into(), "sound".into());
        let proof = handles
            .select(
                &Declarations::default(),
                &Widgets::default(),
                &candidate(&fields[0]),
                "sound",
                false,
            )
            .unwrap();
        let mut plan = expanded();
        plan.absent.insert(fields[0].path.clone());
        let steps = values::steps(
            fields.iter().map(candidate).collect(),
            &plan,
            &Router::default(),
        )
        .unwrap();
        (
            fields,
            json!({
                "types":{"quiet[i0]":"sound","music[i0]":"sound"},
                "absent":["quiet[i0]"],"absentNotes":{"quiet[i0]":proof.notes},"steps":steps
            }),
        )
    }

    fn marker(plan: &Plan, f: &Field) {
        for (phase, key) in [(Phase::Save, "Save"), (Phase::Restore, "Load")] {
            let row = plan.row(&f.path, &f.kind, f.axes.clone(), phase).unwrap();
            let (route, out) = Router::default().route(plan, &row).unwrap();
            assert_eq!(route, Route::Native);
            assert_eq!(out.code, empty(key, &f.kind, &f.path).unwrap());
            if row.save() {
                assert!(out
                    .checks
                    .contains(&empty("Check", &f.kind, &f.path).unwrap()));
                assert!(out.checks.contains(&row.key_line));
            }
        }
    }

    #[test]
    fn null_sound_markers_are_dense_and_do_not_replace_live_sounds() {
        let (fields, artifact) = sounds();
        let mut plan = expanded();
        plan.sparse.insert(fields[0].path.clone());
        let mut out = Absent::default();
        out.domain(&mut plan, &fields, &artifact, "sound").unwrap();
        assert!(out.playback);
        assert!(plan.sparse.is_empty());
        marker(&plan, &fields[0]);
        assert!(out.describe("quiet[i0]").unwrap()[0].contains("AST invariant null"));
        assert!(out.describe("music[i0]").unwrap()[0].starts_with("Partial\tsound\t"));
        let row = plan
            .row("music[i0]", "sound", fields[1].axes.clone(), Phase::Save)
            .unwrap();
        let (_, live) = Router::default().route(&plan, &row).unwrap();
        assert!(live.checks.join("\n").contains("UMSF50_SoundRecord(k)"));
        assert!(live.code.contains("UMSX_SoundSlot(music[i0])"));
    }

    #[test]
    fn idle_timer_retains_owner_width_and_skips_construction() {
        let f = field("windows", "TimerWindow");
        let mut clocks = Clocks::default();
        clocks.plan = expanded();
        clocks
            .lifetimes
            .idle
            .insert("windows[]".into(), ("disconnected".into(), "3".into()));
        let artifact = clocks
            .compile(
                vec![candidate(&f)],
                &Declarations::default(),
                std::iter::empty(),
            )
            .unwrap();
        let mut out = Absent::default();
        let mut plan = expanded();
        out.domain(
            &mut plan,
            std::slice::from_ref(&f),
            &artifact,
            "TimerWindow",
        )
        .unwrap();
        assert_eq!(
            out.describe(&f.path).unwrap()[1],
            "IdleWindow50\tTimerWindow\twindows[i0]\tdisconnected\t3"
        );
        marker(&plan, &f);
        let row = plan.row(&f.path, &f.kind, f.axes, Phase::Prepare).unwrap();
        assert_eq!(Router::default().route(&plan, &row).unwrap().0, Route::Skip);
    }

    #[test]
    fn missing_preflight_changed_width_and_swapped_evidence_fail_closed() {
        let (mut fields, mut artifact) = sounds();
        let check = |rows: &[Field], data: &Value| {
            Absent::default().domain(&mut expanded(), rows, data, "sound")
        };
        fields[0].axes[0].1 = "4".into();
        assert!(check(&fields, &artifact).is_err());
        fields[0].axes[0].1 = "3".into();
        artifact["steps"][0][2][0][1] = json!("");
        assert!(check(&fields, &artifact).is_err());
        let (_, mut artifact) = sounds();
        artifact["absentNotes"]["quiet[i0]"] = json!(["Supported\tsound\tmusic[i0]\twrong owner"]);
        assert!(check(&fields, &artifact).is_err());
    }
}
