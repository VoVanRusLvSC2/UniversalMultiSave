//! Phase barriers are explicit. Relative positions depend on a complete
//! registry, but a new session must first reconstruct every missing parent.
use super::{binding_key, fill, sections, Phase, Routes};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;
pub(super) static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("TransferPhases")));

#[derive(Default)]
pub struct Setup {
    pub revision: String,
    pub schema: String,
    pub axes: usize,
    pub slots: usize,
    pub color_runs: bool,
    pub sparse: bool,
    pub sound_link: bool,
    pub index_controls: bool,
    pub siblings: Vec<(usize, Vec<String>)>,
    pub branches: bool,
    pub retired: Option<Vec<(String, String)>>,
    pub shells: Vec<String>,
    pub family_history: bool,
    pub art_order: bool,
    pub isolated_io: bool,
    pub hosts: Vec<String>,
    pub startup_arrays: bool,
    pub tables: Vec<String>,
    pub motion: bool,
    pub visuals: bool,
    pub table_visuals: bool,
    pub boards: bool,
    pub cinema: bool,
    pub ai: bool,
}

pub struct Header {
    pub lines: Vec<String>,
    pub links: usize,
    pub repairs: Routes,
}
impl Phase {
    fn purpose(self) -> (&'static str, &'static str) {
        match self {
            Self::Refresh => ("Refresh", "Refresh handles created by late map events."),
            Self::Save => ("Save", "Write supported map globals."),
            Self::Restore => ("Restore", "Apply values after world objects exist."),
            Self::Prepare => (
                "Prepare",
                "Bind new live handles before applying the snapshot.",
            ),
        }
    }
}

impl Setup {
    pub fn header(&self, phase: Phase) -> Result<Header, String> {
        let (action, purpose) = phase.purpose();
        let save = phase == Phase::Save;
        let prepare = phase == Phase::Prepare;
        let io = matches!(phase, Phase::Save | Phase::Restore);
        let mut lines = fill(PARTS["header"], &[("action", action), ("purpose", purpose)])
            .lines()
            .map(String::from)
            .collect::<Vec<_>>();
        let mut repairs = Routes::new();
        if prepare {
            if self.branches {
                lines.push("    bool umsBranchRepair49=false;".into());
            }
            for (i, group) in &self.siblings {
                for path in group {
                    repairs.insert(path.clone(), format!("umsSiblingRepair49_{i}"));
                }
            }
            for var in repairs.values().collect::<BTreeSet<_>>() {
                lines.push(format!("    bool {var}=false;"));
            }
            if let Some(retired) = &self.retired {
                for (_, var) in retired {
                    lines.push(format!("    int {var}=0;"));
                }
                lines.push("    int umsSharedNew47=0;".into());
            }
        }
        if io && self.color_runs {
            lines.push("    color umsPreviousColor47;".into());
        }
        if io && self.sparse {
            lines.push("    int scanCost=0;".into());
        }
        lines.extend((0..self.slots).map(|i| format!("    int slot{i};")));
        lines.extend((0..self.axes).map(|i| format!("    int i{i};")));
        if phase == Phase::Restore && self.sound_link {
            lines.push("    soundlink umsEmptySound;".into());
        }
        let (step, issue) = if save {
            ("0", "UMS.Block")
        } else {
            ("2", "UMS.VerifyError")
        };
        if prepare || save {
            for key in &self.shells {
                lines.push(fill(
                    PARTS["shell"],
                    &[("step", step), ("issue", issue), ("key", key)],
                ));
            }
            if prepare && self.family_history {
                lines.push("    if (!UMSF50_FamilyHistory(3)) { return; }".into());
            }
            if prepare && self.art_order {
                lines.push("    if (!UMSF49_ArtOrder(3)) { return; }".into());
            }
            if self.isolated_io {
                lines.push("    UMSL47_LinkBegin();".into());
            }
        }
        for key in &self.hosts {
            if save {
                lines.push(format!("    if (!UMSF47_Panel{key}(false)) {{ return; }}"));
            } else if phase == Phase::Refresh {
                lines.push(format!("    UMSF47_Panel{key}(true);"));
            }
        }
        let links = lines.len();
        if phase == Phase::Refresh && self.index_controls {
            lines.push("    UMSW_ResetButtons();".into());
        }
        if io {
            if save && self.startup_arrays {
                lines.push("    if (!UMSF47_StartupSlots(true)) { return; }".into());
            }
            if save && !self.revision.is_empty() {
                if self.revision.len() != 24
                    || !self
                        .revision
                        .bytes()
                        .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
                {
                    return Err("Invalid game revision".into());
                }
                lines.push(fill(PARTS["saveRevision"], &[("revision", &self.revision)]));
            }
            lines.push(fill(
                PARTS[if save { "saveBindings" } else { "loadBindings" }],
                &[("schema", &self.schema)],
            ));
            if self.family_history {
                lines.push(format!(
                    "    if (!UMSF50_FamilyHistory({step})) {{ return; }}"
                ));
            }
            for root in &self.tables {
                lines.push(fill(
                    PARTS["table"],
                    &[
                        ("key", &binding_key(root, "dispatch")),
                        ("root", root),
                        ("step", step),
                        ("issue", issue),
                    ],
                ));
            }
            if self.motion {
                lines.push(fill(PARTS["motion"], &[("step", step), ("issue", issue)]));
            }
            if self.visuals {
                lines.push(format!("    UMSV47_Begin({save});"));
                if self.table_visuals {
                    lines.push(format!("    UMSV47_TableIO({save});"));
                }
            }
            if self.boards {
                lines.push(format!("    UMSX_BoardIO({save});"));
            }
            if self.cinema {
                lines.push(format!("    UMS_Film{action}();"));
            }
            if self.ai {
                lines.push(format!("    UMSA_Waves({save});"));
                lines.push(format!("    UMSA_Options({save});"));
            }
        }
        Ok(Header {
            lines,
            links,
            repairs,
        })
    }

    pub fn footer(&self, phase: Phase) -> Vec<String> {
        let mut lines = vec![];
        if phase == Phase::Prepare {
            for key in &self.shells {
                lines.push(fill(
                    PARTS["shell"],
                    &[("key", key), ("step", "3"), ("issue", "UMS.VerifyError")],
                ));
            }
            for (path, var) in self.retired.iter().flatten() {
                lines.push(fill(
                    PARTS["retire"],
                    &[("var", var), ("key", &binding_key(path, "Dialog"))],
                ));
            }
        }
        lines.push("}".into());
        lines
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_precedes_capture_and_retires_after_preparation() {
        let mut setup = Setup {
            isolated_io: true,
            hosts: vec!["h".into()],
            shells: vec!["s".into()],
            retired: Some(vec![("d".into(), "old".into())]),
            ..Default::default()
        };
        let save = setup.header(Phase::Save).unwrap();
        assert!(save.lines[save.links - 1].contains("Panelh(false)"));
        assert!(save.lines[save.links].contains("Bindings19"));
        assert_eq!(setup.footer(Phase::Save), ["}"]);
        let end = setup.footer(Phase::Prepare);
        assert!(end[0].contains("Shells(3)"));
        assert!(end[1].contains("DialogDestroy(old)"));
        setup.revision = "bad".into();
        assert!(setup.header(Phase::Save).is_err());
    }
}
