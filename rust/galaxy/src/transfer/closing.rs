//! Finish one transfer in dependency order. A copy can only bind after its
//! canonical control exists. Event unit checks need the restored object table.
use super::{
    binding_key, names,
    phases::Setup,
    user_fields::{self, Field},
    Phase, Routes,
};
use crate::templates::render;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Closing {
    pub copies: BTreeMap<String, String>,
    pub fields: Vec<Field>,
    pub circles: Vec<(String, String)>,
    pub local: BTreeSet<String>,
    pub unions: BTreeSet<String>,
    pub batches: usize,
    pub units: BTreeMap<String, String>,
    pub labels: Routes,
}

pub fn copy(action: &str, dest: &str, src: &str) -> Result<String, String> {
    let template = match action {
        "Check" => galaxy!("ControlCopyCheck"),
        "Save" => galaxy!("ControlCopySave"),
        "Prepare" => galaxy!("ControlCopyPrepare"),
        _ => return Err(format!("invalid copy operation {action}")),
    };
    Ok(render(
        template.trim_end(),
        &[
            ("key", &binding_key(dest, "Control")),
            ("canonical", &binding_key(src, "Control")),
            ("dest", dest),
            ("src", src),
        ],
    ))
}

pub(super) fn checked(method: &str, phase: u8, label: &str) -> String {
    let error = if phase < 2 {
        "UMS.Block"
    } else {
        "UMS.VerifyError"
    };
    let exit = if phase == 1 {
        "return false;"
    } else {
        "return;"
    };
    format!(
        r#"    if (!{method}({phase})) {{ DataTableSetString(true,"{error}","{label}"); {exit} }}"#
    )
}

pub fn listeners(names: &BTreeSet<String>, phase: u8, union: bool) -> Vec<String> {
    let (helper, kind) = if union {
        ("UMSU50_IO", "region")
    } else {
        ("UMSL50_IO", "bool")
    };
    names
        .iter()
        .map(|name| {
            checked(
                &format!("{helper}{}", binding_key(name, kind)),
                phase,
                &format!("Region listener {name}"),
            )
        })
        .collect()
}

impl Closing {
    fn suffix(&self, phase: Phase, prime: Vec<String>) -> Vec<String> {
        let id = match phase {
            Phase::Save => 0,
            Phase::Prepare => 2,
            Phase::Restore => 3,
            Phase::Refresh => return vec![],
        };
        let mut lines = match phase {
            Phase::Save => user_fields::calls(&self.fields, 0),
            Phase::Restore => user_fields::calls(&self.fields, 2),
            _ => vec![],
        };
        if phase == Phase::Save {
            lines.extend(prime);
        }
        // Circle IDs are issued in discovery order. Region listener names,
        // by contrast, are stable across discovery orders.
        for (field, index) in &self.circles {
            lines.push(checked(
                &format!("UMSC47_IO{index}"),
                id,
                &format!("Circle subscriptions {field}"),
            ));
        }
        lines.extend(listeners(&self.local, id, false));
        lines.extend(listeners(&self.unions, id, true));
        for i in 1..=self.batches {
            lines.push(checked(
                &format!("UMSB49_IO{i}"),
                id,
                &format!("Region batch {i}"),
            ));
        }
        if matches!(phase, Phase::Save | Phase::Restore) {
            let template = if phase == Phase::Save {
                galaxy!("CheckEventUnitSave")
            } else {
                galaxy!("CheckEventUnitRestore")
            };
            lines.extend(
                self.units
                    .iter()
                    .map(|(path, key)| render(template, &[("path", path), ("key", key)])),
            );
        }
        lines
    }

    pub fn finish(
        &self,
        setup: &Setup,
        phase: Phase,
        mut lines: Vec<String>,
        start: usize,
        links: Vec<String>,
        prime: Vec<String>,
    ) -> Result<Vec<String>, String> {
        if matches!(phase, Phase::Save | Phase::Prepare) {
            let save = phase == Phase::Save;
            if setup.isolated_io {
                // Readback needs every relative target. During save the links
                // precede sampling; during load constructors must run first.
                if save {
                    if start > lines.len() {
                        return Err("registration offset outside transfer".into());
                    }
                    lines.splice(start..start, links);
                } else {
                    lines.extend(links);
                }
                lines.push(format!("    UMSL47_LinkEnd({save});"));
            }
            for (dest, src) in &self.copies {
                lines.push(copy(if save { "Save" } else { "Prepare" }, dest, src)?);
            }
        }
        lines.extend(setup.footer(phase));
        if !self.labels.is_empty() {
            for line in &mut lines {
                *line = names::rename(line, &self.labels)?;
            }
        }
        let end = lines.pop().ok_or("missing transfer footer")?;
        lines.extend(self.suffix(phase, prime));
        lines.push(end);
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_switches_sides_and_listeners_follow_fields() {
        let setup = Setup {
            isolated_io: true,
            ..Default::default()
        };
        let result = Closing {
            circles: vec![("clock".into(), "9".into())],
            batches: 1,
            local: BTreeSet::from(["b".into(), "a".into()]),
            unions: BTreeSet::from(["zone".into()]),
            ..Default::default()
        };
        let run = |phase| {
            result
                .finish(
                    &setup,
                    phase,
                    vec!["header".into(), "code".into()],
                    1,
                    vec!["links".into()],
                    vec!["prime".into()],
                )
                .unwrap()
        };
        let lines = run(Phase::Save);
        assert_eq!(&lines[..3], ["header", "links", "code"]);
        assert_eq!(lines[4], "prime");
        assert!(lines[5].contains("UMSC47_IO9(0)"));
        assert!(lines[6].contains("Region listener a"));
        assert!(lines[8].contains("Region listener zone"));
        assert!(lines[9].contains("UMSB49_IO1(0)"));
        assert_eq!(lines[10], "}");
        let lines = run(Phase::Prepare);
        assert_eq!(&lines[..3], ["header", "code", "links"]);
        assert!(lines[4].contains("UMSC47_IO9(2)"));
        assert!(run(Phase::Restore)[2].contains("UMSC47_IO9(3)"));
        assert_eq!(run(Phase::Refresh), ["header", "code", "}"]);
    }
}
