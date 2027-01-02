//! Choose one owner per field and phase. A registered control can also have
//! a native type, but must never fall back to writing a session-local ID.
use super::{binding_key, events::Events, fill, Names, Phase, Plan, Routes, Row, Statement, PARTS};
use crate::codecs::{LIVE, TYPES};

#[derive(Default)]
pub struct Widgets {
    pub index: bool,
    pub copies: Names,
    pub seat_children: Names,
    pub heads: Names,
    pub selectors: Names,
    pub clicks: Names,
    pub shared: Names,
    pub images: Names,
    pub grids: Names,
    pub rebuild: Names,
    pub observed: Names,
    pub isolated: Names,
    pub borrowed: Names,
    pub external: Names,
    pub provider_windows: Routes,
    pub dialogs: Names,
    pub dormant: Routes,
    pub click_ids: Names,
    pub aliases: Names,
    pub unbound: Names,
}

#[derive(Default)]
pub struct Router {
    pub widgets: Widgets,
    pub events: Events,
    pub visuals: bool,
    pub cinema: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    Skip,
    Inline(String),
    Shared,
    Native,
    Alias,
    Registered,
    IndexGrid,
    Prepare,
    Control,
    Window,
}

impl Router {
    fn candidate(&self, plan: &Plan, row: &Row) -> bool {
        let t = row.kind.as_str();
        let p = &row.path;
        if row.phase == Phase::Refresh {
            return matches!(t, "Control" | "Dialog" | "trigger");
        }
        if row.phase == Phase::Prepare
            && !matches!(t, "timer" | "TimerWindow" | "Dialog" | "Control")
        {
            return false;
        }
        let ui = plan.expanded
            && ((matches!(t, "Control" | "Dialog")
                && matches!(row.phase, Phase::Save | Phase::Prepare))
                || (t == "Dialog" && self.widgets.dialogs.contains(p)));
        ui || self.events.fixed.contains_key(p)
            || self.events.managed.contains_key(p)
            || plan.derived.contains_key(p)
            || plan.static_refs.contains_key(p)
            || plan.literal_handles.contains_key(p)
            || TYPES.iter().chain(LIVE).any(|(kind, _)| *kind == t)
            || (plan.expanded && t == "sound")
            || (self.visuals && t == "actor" && plan.visual_paths.contains(&row.family))
            || plan.geometries.contains_key(p)
            || plan.bindings.contains(t)
            || plan.absent.contains(p)
            || matches!(
                t,
                "Objective" | "playergroup" | "timer" | "text" | "bitmask"
            )
            || (self.cinema && t == "Cutscene")
    }

    pub fn route(&self, plan: &Plan, row: &Row) -> Result<(Route, Statement), String> {
        let w = &self.widgets;
        let p = &row.path;
        let t = row.kind.as_str();
        let v = &row.field;
        let key = &row.key;
        let save = row.save();
        let prepare = row.phase == Phase::Prepare;
        let skip = || Ok((Route::Skip, Statement::default()));
        let mut out = Statement::default();
        if w.copies.contains(p) || (prepare && w.seat_children.contains(p)) {
            return skip();
        }
        if w.heads.contains(p) || w.selectors.contains(p) || w.clicks.contains(p) {
            if !save {
                return skip();
            }
            let code = if w.heads.contains(p) {
                format!("    if (!UMSF49_Head{key}(0)) {{ return; }}")
            } else {
                let id = binding_key(p, "Control");
                if w.selectors.contains(p) {
                    format!("    if (!UMSF49_Selector{id}(0)) {{ return; }}")
                } else {
                    format!("    UMS_SaveInt(\"{id}\",1+UMSF49_Matches{id}({p}));")
                }
            };
            return Ok((Route::Inline(code), out));
        }
        if w.shared.contains(p) {
            return Ok((Route::Shared, out));
        }
        if !matches!(row.phase, Phase::Save | Phase::Restore)
            && (plan.derived.contains_key(p)
                || plan.static_refs.contains_key(p)
                || plan.literal_handles.contains_key(p)
                || (t == "TimerWindow" && plan.absent.contains(p)))
        {
            return skip();
        }
        let index = row.phase == Phase::Refresh && w.index;
        let grid_index = index && w.grids.contains(p);
        let slot_index = index
            && t == "Control"
            && (w.rebuild.contains(p)
                || (w.observed.contains(p) && w.borrowed.contains(&row.family)));
        let external = w.external.contains(&row.family);
        let registered = w.grids.contains(p) || w.observed.contains(p) || w.isolated.contains(p);
        if !save
            && !prepare
            && (w.images.contains(p) || (!grid_index && !slot_index && (registered || external)))
        {
            return skip();
        }
        if !self.candidate(plan, row) {
            return skip();
        }

        if let Some(handle) = plan.handle(row)? {
            return Ok((Route::Native, handle));
        }
        let route = if w.click_ids.contains(p) {
            out.code = match row.phase {
                Phase::Save => format!("UMS_SaveInt(k,{v});"),
                Phase::Prepare => fill(PARTS["click"], &[("v", v)]),
                _ => String::new(),
            };
            Route::Native
        } else if w.aliases.contains(p) {
            Route::Alias
        } else if external
            && matches!(t, "Dialog" | "Control")
            && w.provider_windows.contains_key(p)
        {
            let name = &w.provider_windows[p];
            let stage = if save { 0 } else { 2 };
            out.code = format!("if (!{name}Window({stage})) {{ return; }}");
            if !row.axes.is_empty() {
                out.code = format!("if (i0==0 && !{name}Window({stage})) {{ return; }}");
            }
            if save {
                out.checks
                    .push(format!("    if (!{name}Window(1)) {{ return false; }}"));
            }
            Route::Native
        } else if external {
            let control = t == "Control";
            if save {
                row.check(&mut out.checks, [format!(
                    r#"if (!UMSL51_ExternalRecord(k,{control})) {{ DataTableSetString(true,"UMS.Block","Invalid external UI record "+k); return false; }}"#
                )]);
                out.report.push(format!("ExternalRecord51\t{t}\t{p}\tPresence and saved seat records checked. Lifetime owned by dependency."));
            }
            out.code = format!("UMSL47_ExternalWidget(k,{v},{control},{save});");
            Route::Native
        } else if slot_index {
            if !w.rebuild.contains(p) {
                out.report.push(format!("BorrowedControl48\t{p}\t{key}"));
            }
            out.code = format!("if (UMSL47_Owns(k,true,{v})) {{ UMSW_Track(k,{v}); }}");
            Route::Native
        } else if grid_index {
            Route::IndexGrid
        } else if w.unbound.contains(p) || registered {
            Route::Registered
        } else if plan.expanded && prepare {
            Route::Prepare
        } else if plan.expanded
            && t == "Control"
            && matches!(row.phase, Phase::Save | Phase::Restore)
        {
            Route::Control
        } else if matches!(t, "Dialog" | "Control") {
            Route::Window
        } else {
            out = if t == "trigger" {
                self.events.emit(row)
            } else {
                plan.statement(row)?
            };
            Route::Native
        };
        Ok((route, out))
    }

    pub fn opening(
        &self,
        plan: &Plan,
        row: &Row,
        stmt: &mut Statement,
    ) -> Result<Vec<String>, String> {
        let mut lines = row.begin();
        let mut checks = plan.preflight(row)?;
        if let Some(kind) = self.widgets.dormant.get(&row.path).filter(|_| row.save()) {
            let sentinel = if kind == "Dialog" {
                "c_invalidDialogId"
            } else {
                "c_invalidDialogControlId"
            };
            let args = [
                ("v", row.field.as_str()),
                ("sentinel", sentinel),
                ("path", &row.path),
            ];
            lines.push(format!("{}{}", row.pad, fill(PARTS["dormant"], &args)));
            checks.extend([row.key_line.clone(), fill(PARTS["dormantCheck"], &args)]);
        }
        checks.append(&mut stmt.checks);
        stmt.checks = checks;
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_can_index_borrowed_controls_without_a_second_restore() {
        let mut r = Router::default();
        r.widgets.index = true;
        r.widgets.observed.insert("items[i0]".into());
        r.widgets.borrowed.insert("items[]".into());
        let p = Plan {
            expanded: true,
            ..Default::default()
        };
        for (phase, expected) in [
            (Phase::Refresh, Route::Native),
            (Phase::Save, Route::Registered),
            (Phase::Restore, Route::Skip),
            (Phase::Prepare, Route::Registered),
        ] {
            let row = p
                .row(
                    "items[i0]",
                    "Control",
                    vec![("i0".into(), "5".into())],
                    phase,
                )
                .unwrap();
            let (route, out) = r.route(&p, &row).unwrap();
            assert_eq!(route, expected);
            if phase == Phase::Refresh {
                assert!(out.code.contains("UMSW_Track"));
                assert_eq!(out.report.len(), 1);
            }
        }
    }

    #[test]
    fn preflight_reads_each_external_seat_before_restore() {
        let mut r = Router::default();
        let p = Plan {
            expanded: true,
            ..Default::default()
        };
        r.widgets.external.insert("record.items[]".into());
        for (kind, control) in [("Dialog", false), ("Control", true)] {
            let row = p
                .row(
                    "record.items[i0]",
                    kind,
                    vec![("i0".into(), "9".into())],
                    Phase::Save,
                )
                .unwrap();
            let (route, out) = r.route(&p, &row).unwrap();
            assert_eq!(route, Route::Native);
            let checks = out.checks.join("\n");
            assert!(checks.contains("while (i0<9)") && checks.contains(&row.key_line));
            assert!(checks.contains(&format!("UMSL51_ExternalRecord(k,{control})")));
            assert!(out
                .code
                .contains(&format!("record.items[i0],{control},true")));
            assert_eq!(out.report.len(), 1);
        }
    }

    #[test]
    fn copy_and_shared_ownership_precede_native_integer_storage() {
        let mut r = Router::default();
        let p = Plan::default();
        let row = p.row("id", "int", vec![], Phase::Save).unwrap();
        r.widgets.shared.insert("id".into());
        assert_eq!(r.route(&p, &row).unwrap().0, Route::Shared);
        r.widgets.copies.insert("id".into());
        assert_eq!(r.route(&p, &row).unwrap().0, Route::Skip);
    }
}
