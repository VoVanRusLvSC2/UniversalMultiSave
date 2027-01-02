//! Value codecs for scalar fields, object handles and arrays. Specialized
//! owners take precedence over a native type's fallback representation.
use super::{fill, record, Plan, Row, Statement, PARTS};
use crate::codecs::{LIVE, TYPES};

fn lookup(table: &[(&str, &'static str)], kind: &str) -> Option<&'static str> {
    table.iter().find(|(t, _)| *t == kind).map(|p| p.1)
}

impl Plan {
    pub fn statement(&self, row: &Row) -> Result<Statement, String> {
        let mut out = Statement::default();
        let path = &row.path;
        let v = &row.field;
        let t = row.kind.as_str();
        let family = &row.family;
        let save = row.save();
        let render = |capture: &str, restore: &str| {
            fill(PARTS[if save { capture } else { restore }], &[("v", v)])
        };
        out.code = if t == "Cutscene" {
            if let Some(film) = self.owned_films.get(path) {
                if save {
                    row.check(
                        &mut out.checks,
                        [record(
                            &format!("UMSF61_Record(k,{},{})", film.overlay, film.path),
                            "Invalid cutscene record",
                        )],
                    );
                    fill(PARTS["filmSave61"], &[("v", v)])
                } else {
                    fill(PARTS["filmLoad61"], &[("v", v), ("path", &film.path)])
                }
            } else if save {
                format!("UMS_SaveInt(k,UMS_FilmSlot({v}));")
            } else {
                fill(PARTS["filmLoad"], &[("v", v)])
            }
        } else if self.expanded && t == "TimerWindow" {
            self.window(row)?
        } else if self.expanded && t == "actor" && self.visual_paths.contains(family) {
            if save {
                row.check(
                    &mut out.checks,
                    [record("UMSV47_Record(k)", "Invalid actor record")],
                );
                if self.cleanup_actors.get(path) == Some(&super::cleanup::ATTACHED) {
                    row.check(
                        &mut out.checks,
                        [record("UMSV65_Closed(k)", "Invalid attachment history")],
                    );
                    format!("UMSV65_Capture(k,{v});")
                } else if self.cleanup_actors.get(path) == Some(&super::cleanup::POINT_HISTORY) {
                    row.check(
                        &mut out.checks,
                        [record("UMSV112_Closed(k)", "Invalid point actor history")],
                    );
                    format!("UMSV112_Capture(k,{v});")
                } else if let Some(
                    kind @ (super::cleanup::MASK_POINT | super::cleanup::MASK_MODEL),
                ) = self.cleanup_actors.get(path).copied()
                {
                    let expected = if kind == super::cleanup::MASK_POINT {
                        1
                    } else {
                        5
                    };
                    row.check(
                        &mut out.checks,
                        [record(
                            &format!("UMSV113_Closed(k,{expected})"),
                            "Invalid actor audience",
                        )],
                    );
                    format!("UMSV113_Capture(k,{v},{expected});")
                } else if let Some(&kind) = self.cleanup_actors.get(path) {
                    let kind = if kind == super::cleanup::CHOICE {
                        1
                    } else {
                        kind
                    };
                    row.check(
                        &mut out.checks,
                        [record(
                            &format!("UMSV58_Closed(k,{kind})"),
                            "Invalid effect lifetime",
                        )],
                    );
                    format!("UMSV58_Capture(k,{v},{kind});")
                } else {
                    format!("UMSV47_Save(k,{v});")
                }
            } else {
                let load = match self.cleanup_actors.get(path).copied() {
                    Some(super::cleanup::ATTACHED) => "UMSV65_Load",
                    Some(super::cleanup::POINT_HISTORY) => "UMSV112_Load",
                    Some(super::cleanup::MASK_POINT | super::cleanup::MASK_MODEL) => "UMSV113_Load",
                    _ => "UMSV47_Load",
                };
                format!(
                    "{v}={load}(k); if (!UMSV47_Matches(k,{v})) {{ DataTableSetString(true,\"UMS.VerifyError\",\"Actor binding mismatch \"+k); return; }}"
                )
            }
        } else if self.expanded && t == "sound" {
            if save {
                row.check(
                    &mut out.checks,
                    [record("UMSF50_SoundRecord(k)", "Invalid sound record")],
                );
                let sizes = if row.axes.is_empty() {
                    "-".to_owned()
                } else {
                    row.axes
                        .iter()
                        .map(|(_, s)| s.as_str())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                out.report
                    .push(format!("SoundRecord50\tsound\t{path}\t{sizes}"));
                if self.owned_sounds.contains(path) {
                    format!("UMSF57_SaveVoice(k,{v});")
                } else {
                    format!("UMS_SaveInt(k,UMSX_SoundSlot({v}));")
                }
            } else {
                format!("{v}=UMSX_ReplayedSound(UMS_LoadInt(k));")
            }
        } else if t == "bitmask" {
            if save {
                format!("UMSA47_SaveMask(k,{v});")
            } else {
                format!("{v}=UMSA47_LoadMask(k);")
            }
        } else if let Some(stmt) = self.region(row, &mut out)? {
            stmt
        } else if self.bindings.contains(t) {
            if t == "bank" && self.bank_ordinals.contains_key(path) {
                self.bound_bank(row)
            } else if save {
                format!("UMS47_{t}Save(k,{v});")
            } else if matches!(t, "bank" | "doodad") {
                // A failed resolution must signal rollback before gameplay resumes.
                galaxy!("ReferenceRestore50")
                    .trim()
                    .replace("@type", t)
                    .replace("@field", v)
            } else {
                format!("{v}=UMS47_{t}Load(k,{v});")
            }
        } else if self.absent.contains(path) {
            fill(PARTS["absent"], &[("v", v), ("path", path)])
        } else if let Some(codec) = lookup(LIVE, t) {
            format!("UMS_{codec}(k,{v},{save});")
        } else if t == "timer" {
            if let Some((period, clock)) = self.provider_clocks.get(path).filter(|_| save) {
                let expected = super::windows::provider("validate", v, period, clock);
                row.check(
                    &mut out.checks,
                    [record(&format!("({expected})"), "Invalid provider clock")],
                );
            }
            self.timer(row)
        } else if matches!(t, "point" | "unitgroup") {
            fill(
                PARTS[if save { "pointSave" } else { "pointLoad" }],
                &[("v", v), ("codec", lookup(TYPES, t).unwrap())],
            )
        } else if self.empty_controls.contains(path) {
            if save {
                out.checks
                    .extend([row.key_line.clone(), fill(PARTS["emptyCheck"], &[("v", v)])]);
            }
            render("emptySave", "emptyLoad")
        } else if let Some(timer) = self.clock_ages.get(path).filter(|_| self.expanded) {
            let args = [("v", v.as_str()), ("timer", timer.as_str())];
            if save {
                let [(index, size)] = row.axes.as_slice() else {
                    return Err(format!("invalid clock dimension {path}"));
                };
                out.checks.extend([
                    format!("    {index}=0; while ({index}<{size}) {{"),
                    row.key_line.clone(),
                    fill(PARTS["clockCheck"], &args),
                    format!("        {index}+=1; }}"),
                ]);
            }
            fill(PARTS[if save { "clockSave" } else { "clockLoad" }], &args)
        } else if t == "datetime" {
            galaxy!("DateValue")
                .lines()
                .nth(usize::from(!save))
                .unwrap()
                .replace("@value", v)
        } else if let Some(codec) = lookup(TYPES, t) {
            let mut stmt = if save {
                format!("UMS_Save{codec}(k,{v});")
            } else {
                format!("{v}=UMS_Load{codec}(k);")
            };
            if t == "soundlink" && !save {
                stmt = fill(PARTS["soundLinkLoad"], &[("v", v), ("stmt", &stmt)]);
            }
            if t == "int" && self.boards.contains(family) {
                if save {
                    stmt.push_str(&format!(" UMS_SaveInt(k+\"Board\",UMSX_BoardSlot({v}));"));
                } else {
                    stmt = fill(PARTS["boardLoad"], &[("v", v)]);
                }
                if self.checked_boards.contains(path) {
                    stmt.push_str(&format!(" UMSX_PrivateBoard47(k,{v},{save});"));
                }
            }
            stmt
        } else if t == "Objective" && self.expanded {
            if let Some(first) = self.ordered_goals.first() {
                let mut code = String::new();
                if path == first {
                    if save {
                        row.check(
                            &mut out.checks,
                            [record("UMSG140_Check()", "Invalid objective sequence")],
                        );
                        code.push_str("UMSG140_Save(); ");
                    } else {
                        code.push_str("UMSG140_Load(); ");
                    }
                }
                if save {
                    row.check(
                        &mut out.checks,
                        [record("UMSG140_Valid(k)", "Invalid objective binding")],
                    );
                    code.push_str(&format!("UMS_SaveInt(k,UMSG140_Index({v}));"));
                } else {
                    code.push_str(&format!("{v}=UMSG140_Resolve(UMS_LoadInt(k));"));
                }
                code
            } else if self.goals.contains(family) && !self.destroyed_all.contains(t) {
                let mut stmt = format!("{v}=UMSX_Objective({v},k,{save});");
                if !save && self.member_goals.contains(family) {
                    stmt.push_str(&format!(" UMSF50_CheckObjective(k,{v});"));
                }
                stmt
            } else {
                if save {
                    galaxy!("LiveObjectiveSave")
                } else {
                    galaxy!("LiveObjectiveRestore")
                }
                .trim()
                .replace("@field", v)
            }
        } else if t == "Objective" {
            render("objectiveSave", "objectiveLoad")
        } else if t == "playergroup" {
            render("groupSave", "groupLoad")
        } else {
            return Err(format!(
                "missing field codec for {t} {path} in {:?}",
                row.phase
            ));
        };
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::super::Phase;
    use super::*;
    #[test]
    fn actor_checks_cover_the_same_cells_and_preserve_alias_readback() {
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let path = "effects[i0].models[i1]";
        let axes = vec![("i0".into(), "7".into()), ("i1".into(), "3".into())];
        let save = plan.row(path, "actor", axes.clone(), Phase::Save).unwrap();
        assert!(plan.statement(&save).is_err());
        plan.visual_paths.insert(save.family.clone());
        let capture = plan.statement(&save).unwrap();
        assert_eq!(capture.code, format!("UMSV47_Save(k,{path});"));
        let checks = capture.checks.join("\n");
        assert!(checks.contains("while (i0<7)"));
        assert!(checks.contains("while (i1<3)"));
        assert!(checks.contains(&save.key_line));
        assert!(checks.contains("if (!UMSV47_Record(k))"));
        assert!(checks.contains("UMS.Block"));
        let restore = plan.row(path, "actor", axes, Phase::Restore).unwrap();
        let replay = plan.statement(&restore).unwrap();
        assert!(replay.checks.is_empty());
        assert!(replay.code.starts_with(&format!(
            "{path}=UMSV47_Load(k); if (!UMSV47_Matches(k,{path}))"
        )));
        assert!(replay.code.contains("UMS.VerifyError"));
    }

    #[test]
    fn handle_readback_uses_the_same_field_after_assignment() {
        for kind in ["bank", "doodad"] {
            let mut plan = Plan::default();
            plan.bindings.insert(kind.into());
            let path = "objects[i0].handle";
            let row = plan
                .row(path, kind, vec![("i0".into(), "9".into())], Phase::Restore)
                .unwrap();
            let code = plan.statement(&row).unwrap().code;
            assert!(code.starts_with(&format!("{path}=UMS47_{kind}Load(k,{path});")));
            assert!(code.contains(&format!("if (!UMS47_{kind}Matches(k,{path}))")));
            assert!(code.contains("UMS.VerifyError"));
            assert!(!code.contains('@'));
        }
    }
    #[test]
    fn null_group_survives_default_elision() {
        let mut p = Plan::default();
        p.sparse.insert("groups[i0]".into());
        for phase in [Phase::Save, Phase::Restore] {
            let row = p
                .row(
                    "groups[i0]",
                    "unitgroup",
                    vec![("i0".into(), "513".into())],
                    phase,
                )
                .unwrap();
            let code = row
                .finish(&p.statement(&row).unwrap().code)
                .unwrap()
                .join("\n");
            if row.save() {
                assert!(code.contains("groups[i0]==null || UnitGroupCount("));
                assert!(code.contains("UMS_SaveBool(k,groups[i0]!=null);"));
            } else {
                assert!(code.contains("groups[i0]=null;"));
                assert!(code.contains("groups[i0]=UnitGroupEmpty();"));
            }
        }
    }
    #[test]
    fn missing_codec_is_never_an_adjacent_fields_write() {
        let plan = Plan::default();
        let row = plan.row("x", "unknown", vec![], Phase::Save).unwrap();
        assert!(plan.statement(&row).is_err());
    }
}
