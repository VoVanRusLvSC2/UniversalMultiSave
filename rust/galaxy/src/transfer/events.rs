//! Startup callbacks, late-created owners and timer reconnections. Input
//! capture and bank validation must always reference the same row key.
use super::{fill, sections, Names, Phase, Routes, Row, Statement};
use std::collections::HashMap;
use std::sync::LazyLock;
static PARTS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("TriggerTransfer")));

#[derive(Default)]
pub struct Events {
    pub fixed: Routes,
    pub managed: Routes,
    pub reconnect: Routes,
    pub immediate: Routes,
    pub ticks: Names,
    pub modes: Routes,
    pub named: HashMap<String, (usize, usize)>,
    pub units: HashMap<String, (usize, bool)>,
    pub keys: HashMap<String, usize>,
    pub ranges: HashMap<String, usize>,
    pub players: HashMap<String, usize>,
    pub areas: HashMap<String, usize>,
}
impl Events {
    fn startup(&self, row: &Row, callback: &str, out: &mut Statement) {
        let v = &row.field;
        let p = &row.path;
        let error = if row.save() {
            "UMS.Block"
        } else {
            "UMS.VerifyError"
        };
        out.code = galaxy!("CheckPermanentTrigger")
            .trim()
            .replace("@error", error)
            .replace("@field", v)
            .replace("@callback", callback);
        if !row.save() {
            return;
        }
        let mut append = |check: &str, save: &str, id: usize, count: usize| {
            let emit = |body: &str| {
                body.replace("@field", v)
                    .replace("@callback", callback)
                    .replace("@id", &id.to_string())
                    .replace("@size", &count.to_string())
                    .replace("@count", &count.to_string())
            };
            out.checks.extend([row.key_line.clone(), emit(check)]);
            out.code.push('\n');
            out.code.push_str(&emit(save));
        };
        if let Some(&(id, size)) = self.named.get(p) {
            append(
                galaxy!("NamedInputCheck50"),
                galaxy!("NamedInputSave50"),
                id,
                size,
            );
        }
        if let Some(&(id, effect)) = self.units.get(p) {
            let (check, save) = if effect {
                (galaxy!("EffectInputCheck"), galaxy!("EffectInputSave"))
            } else {
                (galaxy!("UnitInputCheck50"), galaxy!("UnitInputSave50"))
            };
            append(check, save, id, 0);
        }
        if let Some(&id) = self.keys.get(p) {
            append(galaxy!("KeyInputCheck50"), galaxy!("KeyInputSave50"), id, 0);
        }
        if let Some(&size) = self.ranges.get(p) {
            append(
                galaxy!("RangePointCheck"),
                galaxy!("RangePointSave"),
                0,
                size,
            );
        } else if let Some(&size) = self.players.get(p) {
            append(
                galaxy!("PlayerEventCheck"),
                galaxy!("PlayerEventSave"),
                0,
                size,
            );
        } else if let Some(&size) = self.areas.get(p) {
            append(
                galaxy!("EventRegionCheck"),
                galaxy!("EventRegionSave"),
                0,
                size,
            );
        }
    }

    pub fn emit(&self, row: &Row) -> Statement {
        let mut out = Statement::default();
        let p = &row.path;
        let v = &row.field;
        let fixed = self.fixed.get(p);
        if let Some(callback) = fixed.filter(|_| matches!(row.phase, Phase::Save | Phase::Restore))
        {
            self.startup(row, callback, &mut out);
        } else if let Some(callback) = self
            .immediate
            .get(p)
            .filter(|_| row.phase == Phase::Refresh)
        {
            out.code = galaxy!("ImmediateTrigger")
                .trim()
                .replace("@field", v)
                .replace("@callback", callback);
        } else if let Some(callback) = self.managed.get(p) {
            out.code = if row.phase == Phase::Restore {
                if let Some(clock) = self.reconnect.get(p) {
                    fill(PARTS["reconnect"], &[("v", v), ("clock", clock)])
                } else {
                    format!("{v}=UMS_GetTrigger(k);")
                }
            } else {
                fill(PARTS["own"], &[("v", v), ("callback", callback)])
            };
        } else {
            let register = if self.ticks.contains(p) {
                "UMS_RegisterTick"
            } else {
                "UMS_RegisterTrigger"
            };
            out.code = format!("if ({v}!=null) {{ {register}(k,{v}); }}");
        }
        // A retired startup trigger must not be queried, including during
        // Refresh. Its lifetime predicate is part of checkpoint compatibility.
        if let Some(mode) = self.modes.get(p).filter(|_| fixed.is_some()) {
            if row.save() {
                out.checks.extend([
                    row.key_line.clone(),
                    fill(PARTS["modeCheck"], &[("mode", mode)]),
                ]);
                out.code = fill(PARTS["modeSave"], &[("mode", mode), ("stmt", &out.code)]);
            } else {
                out.code = format!("if ({mode}) {{ {} }}", out.code);
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::super::Plan;
    use super::*;
    #[test]
    fn late_owner_reconnects_only_when_replaced() {
        let mut events = Events::default();
        events.managed.insert("t".into(), "run".into());
        events.reconnect.insert("t".into(), "time".into());
        let row = Plan::default()
            .row("t", "trigger", vec![], Phase::Restore)
            .unwrap();
        let stmt = events.emit(&row).code;
        assert!(stmt.starts_with("if (t!=UMS_GetTrigger(k))"));
        assert_eq!(stmt.matches("ConnectTimer").count(), 1);
    }
    #[test]
    fn permanent_inputs_pair_each_check_with_its_own_key() {
        let mut events = Events::default();
        events.fixed.insert("t".into(), "run".into());
        events.modes.insert("t".into(), "enabled".into());
        events.named.insert("t".into(), (7, 4));
        events.keys.insert("t".into(), 2);
        let row = Plan::default()
            .row("t", "trigger", vec![], Phase::Save)
            .unwrap();
        let out = events.emit(&row);
        assert!(out.code.starts_with("if (enabled)"));
        assert_eq!(out.checks.iter().filter(|s| **s == row.key_line).count(), 3);
        assert!(!out.code.contains('@'));
        crate::calls::Syntax::parse(&out.code).unwrap();
    }
}
