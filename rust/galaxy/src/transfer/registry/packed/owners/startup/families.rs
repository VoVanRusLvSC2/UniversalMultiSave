//! Windows and children whose lifetime is one indivisible operation.
use super::{
    binding, binding_key, count, once, rows_of, Names, Result, Script, CELL, CHECK, RESET, RESTORE,
    SAVE,
};
use crate::transfer::startup::valid_clock;
use crate::{
    templates::render,
    transfer::{dialogs::retirement, Routes},
};
use std::collections::{HashMap, HashSet};

impl Script<'_> {
    pub(super) fn atomic(&self, families: &[Vec<&str>], atomic: &Names) -> Result<()> {
        once(self.words, galaxy!("AtomicWindow50"), "family consistency")?;
        let edges = rows_of::<4>(self.rows, "WindowEdge49")?;
        let mut clocks = HashMap::new();
        for [kind, window, handle, clock] in rows_of(self.rows, "OnceWindow50")? {
            if kind != "Dialog"
                || !atomic.contains(window)
                || !window.ends_with("[i0]")
                || clocks.insert(window, (handle, clock)).is_some()
                || !valid_clock(clock)
                || count(self.words, &format!(r#"UMSA_Once({handle},"{clock}","#))?
                    + count(self.words, &format!(r#"UMSA_RunOnce({handle},"{clock}","#))?
                    != 1
            {
                return Err(format!("Missing or duplicate single-shot timer {window}"));
            }
        }
        if !clocks.is_empty() {
            once(self.words, galaxy!("OnceWindow50"), "window clock")?;
            once(self.words, "UMSA_InstallClocks();", "clock installation")?;
            if self
                .words
                .iter()
                .filter(|&&w| w == "UMSF50_OnceWindow")
                .count()
                != 2 * clocks.len() + 1
            {
                return Err("Altered one-shot window clock validation".into());
            }
        }
        let check = self.phase(CHECK)?;
        let prepare = self.phase(RESET)?;
        let restore = self.phase(RESTORE)?;
        let save = self.phase(SAVE)?;
        for row in families {
            let ["AtomicWindow50", "Dialog", parent, csv, route @ ..] = row.as_slice() else {
                return Err("Malformed startup family".into());
            };
            let parent = *parent;
            let fail = || format!("Incomplete startup family {parent}");
            let members = csv.split(',').collect::<Vec<_>>();
            let indexed = parent.ends_with("[i0]");
            let clock = clocks.get(parent);
            let attached = if let Some((handle, _)) = clock {
                route.len() >= 3
                    && route[1] == *handle
                    && binding(self.rows, route[0], handle, "TriggerAddEventTimeElapsed")
            } else {
                route
                    .windows(2)
                    .any(|p| binding(self.rows, p[0], p[1], "TriggerAddEventMapInit"))
            };
            let mut required = members.iter().copied().collect::<HashSet<_>>();
            if !attached || route.last() != Some(&"InitMap") || members.len() != required.len() {
                return Err(fail());
            }
            for &[kind, child, owner, expression] in &edges {
                if parent == owner
                    && (kind != "Control"
                        || !required.remove(child)
                        || (indexed && (expression != parent || !child.ends_with("[i0]"))))
                {
                    return Err(fail());
                }
            }
            if !required.is_empty() {
                return Err(fail());
            }
            let children = members.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            let output = retirement(
                vec![(parent.into(), children.clone())],
                &children.into_iter().collect(),
                &Names::new(),
                &Routes::new(),
                indexed,
            );
            once(self.words, output.code.first().ok_or_else(fail)?, parent)?;
            let key = binding_key(parent, "Dialog");
            let axis = if indexed { "i0" } else { "" };
            let suffix = if indexed {
                r#"+"_"+IntToString(i0)"#
            } else {
                ""
            };
            let mut guard = String::new();
            let mut snapshot = format!(r#"UMS_SaveBool(k+"Live",{parent}>0);"#);
            if let Some((_, clock)) = clock {
                guard += &format!(r#"if(!UMSF50_OnceWindow("{clock}")){{return false;}}"#);
                snapshot += &format!(r#"if(i0==0&&!UMSF50_OnceWindow("{clock}")){{return;}}"#);
            }
            let live = if indexed {
                let prefix = format!("WindowSlots50\tDialog\t{parent}\t");
                let width = self
                    .rows
                    .iter()
                    .find_map(|s| s.strip_prefix(&prefix))
                    .ok_or_else(fail)?;
                if width.parse::<u32>().unwrap_or(0) == 0 {
                    return Err(fail());
                }
                guard += &format!("i0=0;while(i0<{width}){{");
                format!(r#""{key}"{suffix}+"Live""#)
            } else {
                format!(r#""{key}Live""#)
            };
            guard += &format!(
                r#"if(!{CELL}("{key}"{suffix},0,UMS_LoadBool({live}),true)){{return false;}}"#
            );
            let readback = format!(
                r#"if(!UMSF49_VerifyWindow(k,{parent})){{return;}}if(!{CELL}(k,{parent},UMS_LoadBool(k+"Live"),false)){{return;}}"#
            );
            once(&restore, &readback, parent)?;
            let rebuild = format!(
                r#"if({parent}<=0&&UMS_LoadBool(k+"Live")){{{parent}=UMSF49_ResolveWindow(k,{parent});}}else if(!UMS_LoadBool(k+"Live")&&{parent}>0){{UMSX_Retire{key}({axis});}}"#
            );
            let mut pos = once(&prepare, &rebuild, parent)?;
            for child in members {
                let slot = binding_key(child, "Control");
                let test = format!(
                    r#"if(!UMSF50_FamilySlot("{key}"{suffix},"{slot}"{suffix})){{return false;}}"#
                );
                once(&check, &test, child)?;
                guard += &test;
                if indexed {
                    snapshot += &render(
                        galaxy!("SeatFamilyCapture50").trim(),
                        &[("parent", parent), ("child", child)],
                    );
                }
                let assignment = format!("{child}=UMSF48_PrepareRaw(k,{child},{parent},");
                let next = once(&prepare, &assignment, child)?;
                if next <= pos {
                    return Err(format!("Reordered startup child {child}"));
                }
                pos = next;
            }
            if indexed {
                guard += "i0+=1;}";
                once(&save, &snapshot, parent)?;
            }
            once(&check, &guard, parent)?;
        }
        Ok(())
    }
}
