//! Runtime dependencies selected from the resolved inventory. The caller
//! interleaves region definitions and listener tables between these groups.
use super::user_fields::{self, Field};
use crate::templates::render;
use std::collections::BTreeSet;

pub mod campaign;
pub mod widgets;

pub type Family = (String, String, u8);

#[derive(Default)]
pub struct Helpers {
    pub sounds: bool,
    pub boards: bool,
    pub timer_windows: bool,
    pub private_windows: bool,
    pub owned_positions: bool,
    pub stock_positions: bool,
    pub user: Vec<Field>,
    pub motion: Vec<u32>,
    pub families: Vec<Family>,
    pub reconnect: bool,
}

#[derive(Default)]
pub struct Output {
    pub lines: Vec<String>,
    pub report: Vec<String>,
}

/// Manifest IDs can have gaps. Compress only consecutive runs, keeping the
/// original slot index even after a gap or a new range.
pub fn motion_runtime(ids: &[u32]) -> String {
    let mut intervals = vec![];
    for (i, &id) in ids.iter().enumerate() {
        if id
            .checked_add(1)
            .is_some_and(|next| ids.get(i + 1) == Some(&next))
        {
            continue;
        }
        let delta = i64::from(id) - i as i64;
        intervals.push((i, delta));
    }
    motion_codec(ids.len(), &intervals)
}

pub(super) fn motion_codec(count: usize, intervals: &[(usize, i64)]) -> String {
    let rules: Vec<_> = intervals
        .iter()
        .map(|(i, delta)| format!("    if (slot<={i}) {{ return slot+{delta}; }}"))
        .collect();
    render(
        galaxy!("PlacedMotion"),
        &[("ids", &rules.join("\n")), ("count", &count.to_string())],
    )
}

impl Helpers {
    pub fn emit(mut self) -> Output {
        let mut out = Output::default();
        let lines = &mut out.lines;
        if self.sounds {
            lines.push(format!(
                "{}\n{}",
                galaxy!("BankNumbers50").replace("@prefix", "UMSF50_Sound"),
                galaxy!("SoundRecord50")
            ));
        }
        if self.boards {
            lines.extend([
                galaxy!("PrivateBoard").into(),
                galaxy!("BoardRecord50").into(),
            ]);
        }
        if self.timer_windows {
            lines.push(galaxy!("WindowRecord49").into());
        }
        if self.private_windows {
            lines.push(galaxy!("PrivateWindow").into());
        }
        if self.owned_positions {
            lines.push(galaxy!("OwnedReadback48").into());
        }
        if self.stock_positions {
            lines.push(galaxy!("StockPosition").into());
        }
        let codecs: BTreeSet<_> = self
            .user
            .iter()
            .map(|(_, _, kind, codec)| (kind, codec))
            .collect();
        for (kind, codec) in codecs {
            lines.push(user_fields::routine(kind, codec));
        }
        for (category, field, kind, codec) in self.user {
            let proof = if codec == "Text" {
                "Applied"
            } else {
                "Readback"
            };
            out.report.push(format!(
                "UserDataField\t{kind}\t{category}.{field}\t{proof}"
            ));
        }
        if !self.motion.is_empty() {
            lines.push(motion_runtime(&self.motion));
            out.report.push(format!("PlacedMotion\tregion\t{}\tOffsets and unit attachments, including direct native targets",self.motion.len()));
        }
        if !self.families.is_empty() {
            // Longest prefix wins. Count scalars rather than UTF-8 bytes.
            self.families
                .sort_by_key(|(prefix, _, _)| std::cmp::Reverse(prefix.chars().count()));
            let rules=self.families.iter().map(|(prefix,kind,width)|format!(r#"    if (UMST47_Matches(name,"{prefix}",{width})) {{ return c_dataType{kind}; }}"#)).collect::<Vec<_>>();
            lines.push(galaxy!("TableFamilies").replace("@families", &rules.join("\n")));
        }
        if self.reconnect {
            lines.push(galaxy!("TriggerReconnect").into());
        }
        out
    }
}

#[derive(Default)]
pub struct World {
    pub actors: bool,
    pub actor_table: bool,
    pub camera: bool,
    pub mask: bool,
    pub isolated: bool,
    pub observed: bool,
    pub external: bool,
    pub reset_labels: bool,
    pub cinema: bool,
    pub campaign: bool,
}

impl World {
    pub fn isolated_io(&self) -> bool {
        self.isolated || self.observed || self.external
    }
    pub fn emit(&self, bindings: Vec<String>, shapes: Vec<String>) -> Output {
        let mut out = Output::default();
        let lines = &mut out.lines;
        if self.actors {
            lines.push(galaxy!("BankNumbers50").replace("@prefix", "UMSV47_"));
            lines.push(galaxy!("ActorState").into());
            if self.actor_table {
                lines.push(galaxy!("ActorTableState").into());
            }
        }
        lines.extend(bindings);
        if self.camera {
            lines.push(galaxy!("CameraCheckpoint49").into());
        }
        lines.extend(shapes);
        if self.mask {
            lines.push(galaxy!("MaskValue").replace("@prefix", "UMSA47_"));
        }
        if self.isolated_io() {
            lines.push(galaxy!("IsolatedUI").into());
        }
        if self.external {
            lines.push(galaxy!("ExternalWidget").into());
        }
        if self.observed {
            lines.push(galaxy!("ObservedWidget").into());
        }
        if self.reset_labels {
            lines.push(galaxy!("InheritedLabel").into());
        }
        if self.campaign {
            lines.push(campaign::options());
            out.report
                .push("CampaignAI\t36\tPublic options on active campaign computers".into());
        }
        if self.cinema {
            lines.push(galaxy!("Cinematics").into());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actor_points_are_checked_without_a_sound_module() {
        let body = World {
            actors: true,
            ..Default::default()
        }
        .emit(vec![], vec![])
        .lines
        .join("\n");
        assert!(
            body.find("bool UMSV47_Tuple(").unwrap() < body.find("bool UMSV47_Record(").unwrap()
        );
        assert!(!body.contains("UMSV47_TableRecord"));
        assert!(!body.contains("@prefix"));
    }

    #[test]
    fn only_observed_features_are_emitted() {
        assert!(Helpers::default().emit().lines.is_empty());
        let w = World {
            external: true,
            actor_table: true,
            ..Default::default()
        };
        let result = w.emit(vec![], vec![]);
        assert_eq!(
            result.lines,
            [galaxy!("IsolatedUI"), galaxy!("ExternalWidget")]
        );
    }
    #[test]
    fn slots_survive_missing_regions_and_unicode_keys() {
        let out = Helpers {
            motion: vec![3, 4, 9, 10, 11, 23],
            families: vec![
                ("漢".into(), "Int".into(), 1),
                ("ab".into(), "Fixed".into(), 2),
            ],
            ..Default::default()
        }
        .emit();
        assert_eq!(out.lines[0].matches("return slot+").count(), 3);
        for code in [
            "slot<=1) { return slot+3;",
            "slot<=4) { return slot+7;",
            "slot<=5) { return slot+18;",
        ] {
            assert!(out.lines[0].contains(code));
        }
        assert!(out.lines[1].find("\"ab\"").unwrap() < out.lines[1].find("\"漢\"").unwrap());
    }
}
