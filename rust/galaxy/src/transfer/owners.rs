//! Assemble controls only after checking owner identity, saved history and
//! all referenced siblings. Array holes skip live probes unless a raw
//! constructor can create a new control on restore.
use super::{binding_key, fill, sections, Row};
use std::collections::HashMap;
use std::sync::LazyLock;
static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("LiveControlTransfer")));

#[derive(Default)]
pub struct Owner {
    pub parent: String,
    pub kind: Option<String>,
    pub rebuild: bool,
    pub displaced: bool,
    pub edge: Option<String>,
    pub profile: bool,
    pub built: bool,
    pub sample: Option<usize>,
    pub panel: Option<(String, String)>,
    pub cursor: bool,
    pub sibling: Option<String>,
    pub named: Option<(String, usize)>,
    pub meter: Option<i64>,
    pub decoration: Option<&'static str>,
}

pub fn decoration_guard(profile: &str) -> &'static str {
    if profile == "TimedLabel" {
        "UMSF96_Caption"
    } else {
        "UMSF49_Decoration"
    }
}

fn check(call: String) -> String {
    format!("            if (!{call}) {{ return false; }}")
}

impl Owner {
    pub fn guard(&self, row: &Row, stmt: &str) -> String {
        let save = row.save();
        let v = &row.field;
        let parent = &self.parent;
        let mut code = format!("if (!UMSF48_LiveOwner(k,{v},{parent},{save})) {{ return; }} ");
        if let Some(kind) = &self.kind {
            let args = format!("k,{v},{parent},{kind}");
            if self.displaced {
                code.push_str(&format!(
                    "if (!UMSF48_DisplacedIO(k,{parent},{kind},{save})) {{ return; }} "
                ));
            }
            if save {
                code.push_str(&format!("if (!UMSF48_SaveRaw({args})) {{ return; }} "));
                if self.cursor {
                    let owner = binding_key(parent, "Dialog");
                    code.push_str(&format!(
                        "if (!UMSF49_CursorOwner(k,\"{owner}\",{v},{parent},0)) {{ return; }} "
                    ));
                }
                if let Some(n) = self.sample {
                    code.push_str(&format!(
                        "if (!UMSF49_SampleLive(k,{v},{kind},{n})) {{ return; }} "
                    ));
                }
            } else {
                code.push_str(&format!(
                    "if (!UMSF48_CheckRaw({args},false,\"\")) {{ return; }} "
                ));
                if (self.profile || self.built)
                    && self.sample.is_some_and(|mask| match kind.as_str() {
                        "c_triggerControlTypeLabel" => mask == 1,
                        "c_triggerControlTypeImage" => mask & (32768 | 524288) != 0,
                        "c_triggerControlTypeButton" => mask & 262144 != 0,
                        _ => false,
                    })
                    && !self.displaced
                    && !self.cursor
                {
                    code.push_str(&format!("{v}=UMSF53_ResetInherited(k,{v}); "));
                }
                code.push_str(&format!("{v}=UMSF48_PrepareRaw({args}); "));
            }
        }
        code.push_str(stmt);
        code
    }

    pub fn preflight(&self, row: &Row, key: &str) -> Result<Vec<String>, String> {
        let parent = &self.parent;
        let field = &row.field;
        let mut lines = vec![];
        for (index, size) in &row.axes {
            lines.push(format!("        {index}=0; while ({index}<{size}) {{"));
        }
        if self.kind.is_none() {
            lines.push(format!("        if ({field}>0) {{"));
        }
        lines.push(key.to_owned());
        lines.push(check(format!("UMSF48_LiveOwner(k,{field},{parent},true)")));
        if let Some(kind) = &self.kind {
            if self.displaced {
                if self.profile {
                    let edge = self
                        .edge
                        .as_ref()
                        .ok_or_else(|| format!("missing owner edge for {field}"))?;
                    let args = [
                        ("parent", parent.as_str()),
                        ("ref", edge.as_str()),
                        ("kind", kind.as_str()),
                    ];
                    lines.extend(PARTS["history"].lines().map(|line| fill(line, &args)));
                } else {
                    lines.push(check(format!(
                        "UMSF48_CheckDisplaced(k,{parent},{kind},true)"
                    )));
                }
            }
            let target = self.edge.clone().unwrap_or_else(|| {
                if self.rebuild {
                    format!("\"{}\"", binding_key(parent, "Dialog"))
                } else {
                    "\"\"".into()
                }
            });
            lines.push(check(format!(
                "UMSF48_CheckRaw(k,{field},{parent},{kind},true,{target})"
            )));
            if self.cursor {
                lines.push(check(format!("UMSF49_CursorOwner(k,{target},0,0,1)")));
            }
            if self.built {
                lines.push(check(format!("UMSF49_Built(k,0,0,{kind},true,true)")));
            }
            if let Some((name, n)) = &self.named {
                lines.push(check(format!("UMSF49_NamedAnchor(k,{name},0,true,i0<{n})")));
            }
            if let Some(sibling) = &self.sibling {
                lines.push(check(format!("UMSF49_GridAnchor(k,{sibling},0,true)")));
            }
            if self.profile {
                if let Some(meter) = self.meter {
                    lines.push(check(format!(
                        "UMSF50_FixedMeter(k,{field},i0,{meter},true)"
                    )));
                }
                let guard = if kind == "c_triggerControlTypeProgressBar" {
                    "UMSF50_Meter"
                } else {
                    "UMSF49_GraphControl"
                };
                lines.push(check(format!("{guard}(k,0,0,{kind},true)")));
            }
            if let Some((panel, layout)) = &self.panel {
                let target = binding_key(panel, "Control");
                lines.push(check(format!(
                    "UMSF49_PanelAnchor(k,\"{target}\",0,{layout},true)"
                )));
            }
            if let Some(sample) = self.sample.filter(|&s| s != 0) {
                lines.push(check(format!(
                    "UMSF49_SampleRecord(k,0,{kind},{sample},true)"
                )));
            }
        } else {
            lines.push("        }".into());
        }
        for (index, _) in row.axes.iter().rev() {
            lines.push(format!("        {index}+=1; }}"));
        }
        if let Some(guard) = self.decoration {
            let kind = self
                .kind
                .as_ref()
                .ok_or_else(|| format!("missing decoration type for {field}"))?;
            lines.push(format!(
                "        if (!{guard}(k,0,0,{kind},true)) {{ return false; }}"
            ));
        }
        Ok(lines)
    }
}

pub fn indexed(path: &str, kind: &str, axes: &[String]) -> String {
    let mut key = format!("\"{}\"", binding_key(path, kind));
    for axis in axes {
        key.push_str(&format!("+\"_\"+IntToString({axis})"));
    }
    key
}
pub fn grid_key(path: &str) -> Result<String, String> {
    let mut axes = vec![];
    for (i, part) in path.split('[').skip(1).enumerate() {
        let axis = format!("i{i}");
        if part.split_once(']').map(|s| s.0) != Some(axis.as_str()) {
            return Err(format!("Unverified grid axes {path}"));
        }
        axes.push(axis);
    }
    if axes.is_empty() {
        return Err(format!("Unverified grid axes {path}"));
    }
    Ok(indexed(path, "Control", &axes))
}

#[cfg(test)]
mod tests {
    use super::super::{Phase, Plan};
    use super::*;
    #[test]
    fn inherited_label_replacement_requires_a_checked_independent_control() {
        let mut owner = Owner {
            parent: "dialog".into(),
            kind: Some("c_triggerControlTypeLabel".into()),
            profile: true,
            sample: Some(1),
            ..Owner::default()
        };
        let row = |phase| {
            Plan::default()
                .row("title", "Control", vec![], phase)
                .unwrap()
        };
        let restore = row(Phase::Prepare);
        let emitted = owner.guard(&restore, "apply();");
        let order = [
            "LiveOwner",
            "CheckRaw",
            "ResetInherited",
            "PrepareRaw",
            "apply",
        ];
        let positions = order.map(|name| emitted.find(name).unwrap());
        assert!(positions.windows(2).all(|p| p[0] < p[1]));
        assert!(!owner
            .guard(&row(Phase::Save), "")
            .contains("ResetInherited"));
        owner.cursor = true;
        assert!(!owner.guard(&restore, "").contains("ResetInherited"));
        owner.cursor = false;
        owner.displaced = true;
        assert!(!owner.guard(&restore, "").contains("ResetInherited"));
        owner.displaced = false;
        owner.sample = None;
        assert!(!owner.guard(&restore, "").contains("ResetInherited"));
    }

    #[test]
    fn checked_reconstruction_needs_parent_evidence() {
        let mut owner = Owner {
            parent: "dialog".into(),
            kind: Some("c_triggerControlTypeProgressBar".into()),
            profile: true,
            displaced: true,
            meter: Some(0),
            ..Owner::default()
        };
        let row = Plan::default()
            .row(
                "cells[i0]",
                "Control",
                vec![("i0".into(), "17".into())],
                Phase::Save,
            )
            .unwrap();
        assert!(owner.preflight(&row, &row.key_line).is_err());
        owner.edge = Some("\"key\"".into());
        let validation = owner.preflight(&row, &row.key_line).unwrap().join("\n");
        assert!(validation.contains("UMSF50_FixedMeter(k,cells[i0],i0,0,true)"));
        assert!(validation.find("WindowRecord").unwrap() < validation.find("CheckRaw").unwrap());
        crate::calls::Syntax::parse(&validation).unwrap();
    }
}
