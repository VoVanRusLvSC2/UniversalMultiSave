//! Transfer registered controls, dialogs and grids. A row is either a proven
//! gap, a grid cell or an owned widget. Never follow a handle before its
//! generation and, for controls, its parent have been checked.
mod factory;
pub mod fades;
pub mod panels;
mod validation;
use super::{owners::indexed, Output, Row};
use crate::keys::binding_key;

fn scoped(
    lines: &mut Vec<String>,
    row: &Row,
    indent: &str,
    body: impl IntoIterator<Item = String>,
) {
    scoped_axes(lines, &row.axes, indent, body)
}
fn scoped_axes(
    lines: &mut Vec<String>,
    axes: &super::Axes,
    indent: &str,
    body: impl IntoIterator<Item = String>,
) {
    for (i, size) in axes {
        lines.push(format!("{indent}{i}=0; while ({i}<{size}) {{"));
    }
    lines.extend(body);
    for (i, _) in axes.iter().rev() {
        lines.push(format!("{indent}{i}+=1; }}"));
    }
}

#[derive(Default)]
pub struct Slot {
    pub kind: String,
    pub parent: String,
    pub branches: usize,
    pub borrowed: bool,
    pub replay_parent: String,
    pub panel: Option<(String, String, String)>,
    pub root_dialog: String,
}

impl Slot {
    pub fn owns(&self, key: &str, v: &str) -> String {
        if self.parent.is_empty() {
            format!("UMSL47_Owns({key},{},{v})", self.kind == "Control")
        } else {
            format!("UMSL48_OwnsChild({key},{v},{})", self.parent)
        }
    }
    pub fn guard(&self, stmt: &str, v: &str, save: bool) -> String {
        let prefix = if save { String::new() } else { format!("{v}=") };
        let root = &self.root_dialog;
        if !root.is_empty() {
            let key = binding_key(root, "Dialog");
            return format!("{prefix}UMSP49_Root(k,{v},\"{key}\",{root},{save});");
        }
        if let Some((parent, kind, layout)) = &self.panel {
            let key = indexed(parent, "Control", &["i0".into()]);
            return format!(
                "{prefix}UMSP49_Transfer(k,{v},{key},{parent},{kind},{layout},{save});"
            );
        }
        let mut absent = if self.parent.is_empty() {
            format!("UMSL47_Widget(k,0,{},{save});", self.kind == "Control")
        } else {
            format!("UMSL_Widget(k,0,0,true,{save});")
        };
        if !self.replay_parent.is_empty() {
            if !save {
                return galaxy!("BorrowedReplay49")
                    .replace("@child", v)
                    .replace("@parent", &self.replay_parent)
                    .replace("@restore", stmt);
            }
            absent.insert_str(0, &format!("UMS_SaveBool(k+\"WasZero49\",{v}==0); "));
        }
        format!(
            "if ({}) {{ {stmt} }} else {{ {absent} }}",
            self.owns("k", v)
        )
    }
    fn evidence(&self, path: &str) -> String {
        if !self.parent.is_empty() {
            return format!("GuardedClaim48\tControl\t{path}\t{}", self.parent);
        }
        if self.branches > 0 {
            return format!("BranchClaim48\tControl\t{path}\t{}", self.branches);
        }
        let tag = if self.borrowed {
            "BorrowedSlot48"
        } else {
            "DirectClaim48"
        };
        format!(
            "{tag}\t{}\t{path}\tConstructor result with generation check",
            self.kind
        )
    }
}

pub enum Creator {
    Indexed {
        function: String,
        args: Vec<String>,
    },
    Scalar,
    Loop {
        low: usize,
        high: usize,
        code: String,
    },
    Layers {
        low: usize,
        high: usize,
        columns: Vec<usize>,
    },
}

#[derive(Default)]
pub struct Widget {
    pub frame: Option<crate::frames::window::members::Member>,
    pub frame_subset: bool,
    pub parent: String,
    pub global: bool,
    pub creator: Option<Creator>,
    pub native: Option<String>,
    pub sample: Option<usize>,
    pub variants: Option<Vec<String>>,
    pub window: bool,
    pub relative: Option<String>,
    pub payload: Option<String>,
    pub positioned: bool,
    pub private_image: bool,
    pub layered: bool,
    pub borrowed: Vec<(String, usize, usize)>,
    pub indexed_repair: Option<(bool, bool)>,
    pub repair: Option<String>,
    pub reset: bool,
}

pub enum Target {
    Vacant(String),
    Isolated(String),
    Observed(Box<Widget>),
    IndexGrid,
    Grid { kind: Option<String>, history: bool },
}

pub fn variant_guard(children: &[String]) -> String {
    let terms = children
        .iter()
        .map(|child| {
            format!(
                "(UMS_LoadInt(\"{}Slot47\")-1)",
                binding_key(child, "Control")
            )
        })
        .collect::<Vec<_>>();
    galaxy!("VariantGuard50")
        .trim()
        .replace("@count", &terms.join("+"))
}

pub fn borrowed_guard(path: &str, low: usize, high: usize) -> String {
    galaxy!("BorrowedWindow50")
        .replace("@child", path)
        .replace("@slot", &indexed(path, "Control", &["i0".into()]))
        .replace("@low", &low.to_string())
        .replace("@high", &high.to_string())
}

impl Target {
    pub fn emit(&self, row: &Row, key: &str, slot: Option<&Slot>) -> Result<Output, String> {
        let mut out = Output::default();
        let v = &row.field;
        let path = &row.path;
        let control = row.kind == "Control";
        let save = row.save();
        out.code = match self {
            Self::Vacant(condition) => {
                if save {
                    scoped(&mut out.checks,row,"        ",[key.into(),
                        format!("        if (({condition}) && !UMSL48_VacantRecord(k)) {{ DataTableSetString(true,\"UMS.Block\",\"Invalid vacant UI slot \"+k); return false; }}")]);
                    out.report
                        .push(format!("VacantSlot48\t{}\t{path}\t{condition}", row.kind));
                    format!("if ({condition}) {{ if ({v}!=0) {{ DataTableSetString(true,\"UMS.Block\",\"Unexpected UI reference \"+k); return; }} UMS_SaveBool(k+\"UILive\",false); }}")
                } else {
                    format!("if ({condition}) {{ {v}=0; }}")
                }
            }
            Self::IndexGrid => format!("if ({v}>0) {{ UMSW_Track(k,{v}); }}"),
            Self::Grid { kind, history } => {
                let mut stmt = format!("if ({v}>0) {{ UMSL_Grid(k,{v},{save}); }}");
                if let Some(kind) = kind {
                    let helper = if *history {
                        "UMSF50_GridHistory"
                    } else {
                        "UMSF50_GridCell"
                    };
                    if save {
                        for (target, phase) in [(&mut out.checks, 1), (&mut out.readback, 2)] {
                            scoped(target,row,"    ",[key.into(),format!("    if (!{helper}(k,{v},{kind},{phase})) {{ return false; }}")]);
                        }
                    }
                    if save || *history {
                        let phase = if save { 0 } else { 3 };
                        stmt.insert_str(
                            0,
                            &format!("if (!{helper}(k,{v},{kind},{phase})) {{ return; }} "),
                        );
                    }
                }
                stmt
            }
            Self::Observed(_) | Self::Isolated(_) => {
                let mut stmt = if let Self::Isolated(parent) = self {
                    format!("UMSL_Widget(k,{v},{parent},{control},{save});")
                } else {
                    format!("UMSL47_Widget(k,{v},{control},{save});")
                };
                if let Some(s) = slot {
                    if save {
                        out.report.push(s.evidence(path));
                    }
                    stmt = s.guard(&stmt, v, save);
                }
                if let Self::Observed(w) = self {
                    if let Some(frame) = &w.frame {
                        if !control || w.creator.is_some() || slot.is_none() {
                            return Err(format!("Invalid local window transfer for {path}"));
                        }
                        if w.frame_subset
                            && (!path.ends_with("[i0]")
                                || slot.is_none_or(|s| {
                                    !s.parent.is_empty()
                                        || s.panel.is_some()
                                        || !s.replay_parent.is_empty()
                                        || s.borrowed
                                        || s.kind != "Control"
                                }))
                        {
                            return Err(format!("Invalid mixed window control {path}"));
                        }
                        let site = frame.site;
                        let native = &frame.kind;
                        let sample = frame.sample;
                        let cell = format!("int{}", frame.slot);
                        if save {
                            let verify = |before: bool| {
                                let id = if before { "0" } else { v.as_str() };
                                let call = |bit| {
                                    format!("if (!UMSL50_FrameRecord(k,{id},{site},\"{cell}\",{bit},{native},{sample},{before})) {{ return false; }}")
                                };
                                if w.frame_subset {
                                    frame.dispatch_or(call, "")
                                } else {
                                    frame.dispatch(call)
                                }
                            };
                            scoped(&mut out.checks, row, "    ", [key.into(), verify(true)]);
                            scoped(&mut out.readback, row, "    ", [key.into(), verify(false)]);
                            let address = key.trim().trim_start_matches("k=").trim_end_matches(';');
                            let link=format!("if (UMSL50_FrameOwned({address},{v},{site})) {{ UMSX_Key({address},0,{v}); }} else {{ UMSX_Key({address},0,0); }}");
                            let link = if w.frame_subset {
                                frame.dispatch_or(|_| link.clone(), "")
                            } else {
                                link
                            };
                            scoped(&mut out.links, row, "    ", [link]);
                            let bits = frame
                                .bits
                                .iter()
                                .map(|(field, bit)| format!("{field}={bit}"))
                                .collect::<Vec<_>>()
                                .join(",");
                            let tag = if w.frame_subset {
                                "FrameCells55"
                            } else {
                                "FrameField50"
                            };
                            out.report.push(format!(
                                "{tag}\tControl\t{path}\t{site}\t{cell}\t{native}\t{sample}\t{bits}"
                            ));
                        }
                        let assign = if save { String::new() } else { format!("{v}=") };
                        let transfer = |bit| {
                            format!("{assign}UMSL50_FrameTransfer(k,{v},{site},{bit},{native},{sample},{save});")
                        };
                        stmt = if w.frame_subset {
                            frame.dispatch_or(transfer, &stmt)
                        } else {
                            frame.dispatch(transfer)
                        };
                    }
                    if let Some(creator) = &w.creator {
                        let replay = slot.is_some_and(|s| !s.replay_parent.is_empty());
                        stmt = w.render(row, key, creator, replay, stmt, &mut out)?;
                    }
                }
                stmt
            }
        };
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::{Phase, Plan};
    fn row(phase: Phase) -> Row {
        Plan::default()
            .row(
                "buttons[i0]",
                "Control",
                vec![("i0".into(), "17".into())],
                phase,
            )
            .unwrap()
    }
    #[test]
    fn indexed_control_and_readback_check_the_same_parent() {
        let w = Target::Observed(Box::new(Widget {
            parent: "panels[i0]".into(),
            positioned: true,
            creator: Some(Creator::Indexed {
                function: "New".into(),
                args: vec!["@caption".into(), "@tint".into(), "\"@field\"".into()],
            }),
            ..Default::default()
        }));
        let owner = indexed("panels[i0]", "Dialog", &["i0".into()]);
        let save = row(Phase::Save);
        let x = w.emit(&save, &save.key_line, None).unwrap();
        assert!(x.checks.join("").contains(&owner));
        assert!(x
            .checks
            .join("")
            .contains("!UMSL48_HasCaption(k) || !UMSL48_HasTint(k)"));
        assert!(x.links.join("").contains(&owner));
        assert!(x.readback.join("").contains(&owner));
        let load = row(Phase::Prepare);
        let x = w.emit(&load, &load.key_line, None).unwrap();
        assert!(x.code.contains(&owner));
        assert!(x
            .code
            .contains("New(panels[i0],UMSL48_Caption(k),UMSL48_Tint(k),\"@field\")"));
        assert!(x.checks.is_empty());
    }
    #[test]
    fn save_and_load_protect_borrowed_children_from_reuse() {
        let w = Target::Observed(Box::new(Widget {
            parent: "window".into(),
            creator: Some(Creator::Loop {
                low: 2,
                high: 8,
                code: "NewChild();".into(),
            }),
            ..Default::default()
        }));
        let claim = Slot {
            kind: "Control".into(),
            borrowed: true,
            replay_parent: "window".into(),
            ..Default::default()
        };
        for phase in [Phase::Save, Phase::Prepare] {
            let row = row(phase);
            let out = w.emit(&row, &row.key_line, Some(&claim)).unwrap();
            assert!(out.code.contains("WasZero49"));
            assert!(!out.code.contains("NewChild();"));
            if row.save() {
                assert!(out.checks.join("").contains("i0<2 || i0>=8"));
            } else {
                assert!(out.code.contains("c_invalidDialogControlId"));
            }
        }
    }
    #[test]
    fn vacant_slot_never_touches_a_live_handle() {
        let t = Target::Vacant("i0==1".into());
        for phase in [Phase::Save, Phase::Prepare] {
            let row = row(phase);
            let out = t.emit(&row, &row.key_line, None).unwrap();
            assert!(!out.code.contains("Destroy"));
            if row.save() {
                assert!(out.checks.join("").contains("VacantRecord"));
            } else {
                assert_eq!(out.code, "if (i0==1) { buttons[i0]=0; }");
            }
        }
    }
}
