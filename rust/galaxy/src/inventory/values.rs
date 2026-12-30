//! Fallback codecs for fields with no more specific owner. Status is an
//! output of a selected codec, never an input to trigger or UI promotion.
use super::policy::{Declarations, Field, Widgets};
use crate::{
    codecs,
    transfer::{registry::layout::declaration, Names, Routes},
};
use std::collections::HashMap;

pub struct ObjectiveMember {
    pub slots: Vec<String>,
    pub factories: Vec<String>,
    pub chain: Vec<String>,
}

#[derive(Default)]
pub struct Values {
    pub actors: Names,
    pub conditional: Names,
    pub single_use: Names,
    pub cinema: bool,
    pub members: HashMap<String, ObjectiveMember>,
    pub boards: Names,
    pub retiring: Names,
    pub checked: Names,
    pub clock_ages: Routes,
    pub startup: Names,
    pub retired: Names,
    pub windows: Windows,
}

#[derive(Default)]
pub struct Windows {
    pub direct: Names,
    pub checked: Routes,
    pub conflicts: Names,
    pub owned: Names,
    pub records: Routes,
    pub clocks: Routes,
    pub layouts: Routes,
}

#[derive(Debug, PartialEq)]
pub enum Role {
    Ordinary,
    Absent,
    Dispatch,
    Live,
    Builder,
}
pub struct Plan {
    pub role: Role,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Supported,
    Partial,
    Unsupported,
}
impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Supported => "Supported",
            Self::Partial => "Partial",
            Self::Unsupported => "Unsupported",
        }
    }
}
use Status::*;

impl Windows {
    fn describe(
        &self,
        path: &str,
        family: &str,
        recipe: bool,
        notes: &mut Vec<String>,
    ) -> (Status, String) {
        let mut mode = Partial;
        let mut reason = "Visibility on an existing window".to_owned();
        if self.direct.contains(path) {
            reason =
                "AST guarded window, timer binding, existence and per-player visibility".into();
        }
        if let Some(clock) = self.checked.get(path) {
            mode = Supported;
            reason=format!("Private countdown window. Presence and per-player visibility checked against {clock}");
        }
        if self.conflicts.contains(family) && !self.direct.contains(path) {
            reason="Conflicting timer window constructors. Cannot choose a clock or layout for recreation.".into();
        }
        if !recipe {
            return (mode, reason);
        }
        if !self.owned.contains(family) {
            return (mode, "Generated builder and per-player visibility".into());
        }
        notes.push(format!("WindowVacancy49\tTimerWindow\t{path}\t{family}"));
        let Some(clock) = self.clocks.get(path) else {
            return (mode,"Owned window. Constructor, vacancy and visibility checked. Clock and property closure pending".into());
        };
        if let Some(record) = self.records.get(family) {
            notes.push(format!("WindowRecord50\tTimerWindow\t{path}\t{record}"));
        }
        if let Some(layout) = self.layouts.get(path) {
            notes.push(format!("WindowLayout49\tTimerWindow\t{path}\t{layout}"));
        }
        notes.push(format!("WindowClock49\tTimerWindow\t{path}\t{clock}"));
        (Supported,"Owned window. Fixed localized constructor, startup timer binding, vacancy and per-seat visibility checked. Timer binding verified through constructor journal".into())
    }
}

impl Values {
    fn timer(&self, field: &Field) -> (Status, String) {
        if self.retired.contains(&field.path) {
            return (Supported,"Private countdown timer. Recreate or retire, verify presence, duration, remaining time and logical pause".into());
        }
        if self.startup.contains(&field.path) {
            let label = if field.axes.is_empty() {
                "Single startup timer"
            } else {
                "Startup timer array"
            };
            return (
                Supported,
                format!(
                    "{label}. Observed interval, clock, remaining time and logical pause checked"
                ),
            );
        }
        (
            Partial,
            "Observed start, clock and period. Unobserved timers retain pause only.".into(),
        )
    }

    pub fn select(
        &self,
        decl: &Declarations,
        ui: &Widgets,
        field: &Field,
        kind: &str,
        managed: bool,
        recipes: &Names,
    ) -> Result<Plan, String> {
        let path = field.path.as_str();
        let name = declaration(path);
        let mut notes = Vec::new();
        let mut role = Role::Ordinary;
        let expanded = decl.expanded;
        let (mode, reason) = match kind {
            "Objective" if managed => {
                if let Some(ObjectiveMember {
                    slots,
                    factories,
                    chain,
                }) = self.members.get(&name)
                {
                    notes.push(format!(
                        "ObjectiveMember50\tObjective\t{path}\t{}\t{}\t{}",
                        slots.join(","),
                        factories.join(","),
                        chain.join(",")
                    ));
                }
                (
                    Supported,
                    "Managed objective with text, state, visibility and lifetime".to_owned(),
                )
            }
            "Objective" if expanded => {
                let detail = "Live objective text, state, priority, primary, audience and visibility. Lifetime not proven";
                (Partial, detail.into())
            }
            "actor" if expanded && self.actors.contains(&name) => {
                let mut detail="AST factory and observed transform messages. Recipe, replayed handle and journal order checked. Observed facing, default loops and bracket transitions replayed. Animation phase and actor lifetime estimated.".to_owned();
                if self.conditional.contains(&name) {
                    detail.push_str(
                        " Conditional factory. Unregistered last actor reported at capture.",
                    );
                }
                (Partial, detail)
            }
            "sound" if expanded => {
                let detail = "Tracked playback and host or position. Offset estimated. Expired and untracked handles become null.";
                (Partial, detail.into())
            }
            "revealer" => {
                let leaf = path.rsplit('.').next().unwrap().split('[').next().unwrap();
                if expanded && self.single_use.contains(leaf) {
                    role = Role::Absent;
                    (
                        Partial,
                        "Absent only. A non-null handle blocks capture.".into(),
                    )
                } else {
                    (Unsupported, partial(kind).unwrap().into())
                }
            }
            "int" if self.checked.contains(path) => (
                Supported,
                "Private board slot. Checked identity, observed cells, sort and per-player flags"
                    .into(),
            ),
            "int" if self.boards.contains(&name) => {
                let detail = "Board slots and observed text, header, icon, font, color, anchor and visibility";
                (Partial, detail.into())
            }
            "fixed" if expanded && self.clock_ages.contains_key(path) => {
                let (_, size) = field
                    .axes
                    .first()
                    .ok_or_else(|| format!("Clock age has no indexed storage at {path}"))?;
                notes.push(format!(
                    "ClockAge50\tfixed\t{path}\t{}\t{size}",
                    self.clock_ages[path]
                ));
                (
                    Supported,
                    "Relative timestamp restored against the provider's native clock".into(),
                )
            }
            "timer" if expanded => self.timer(field),
            "TimerWindow" => {
                self.windows
                    .describe(path, &name, recipes.contains(&name), &mut notes)
            }
            "Cutscene" if self.cinema => {
                let detail = "Tracked scene slot, estimated cursor or named bookmark";
                (Partial, detail.into())
            }
            _ => {
                if let Some(limit) = partial(kind) {
                    if expanded && kind == "trigger" {
                        role = Role::Dispatch
                    }
                    if expanded && codecs::UI.contains(&kind) {
                        role = Role::Live
                    }
                    if kind == "Dialog" && ui.builders.contains(path) {
                        role = Role::Builder
                    }
                    (Partial, limit.into())
                } else if codecs::policy(kind) == "ValueCodec" {
                    (Supported, "Typed checkpoint value".into())
                } else {
                    (
                        Unsupported,
                        "No safe value decoder or live handle binding".into(),
                    )
                }
            }
        };
        if self.retiring.contains(path) {
            notes.push(format!("BoardRelease50\tint\t{path}\t{name}"))
        }
        if role != Role::Builder {
            notes.push(format!("{}\t{kind}\t{path}\t{reason}", mode.label()));
        }
        Ok(Plan { role, notes })
    }
}
fn partial(kind: &str) -> Option<&'static str> {
    codecs::PARTIAL
        .iter()
        .find_map(|&(tag, reason)| (kind == tag).then_some(reason))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actor_identity_checks_do_not_prove_visual_lifetime() {
        let field = Field {
            path: "team[i0].flag".into(),
            kind: "actor".into(),
            axes: vec![("i0".into(), "8".into())],
        };
        let decl = Declarations {
            expanded: true,
            ..Default::default()
        };
        let mut values = Values::default();
        values.actors.insert("team[].flag".into());
        for conditional in [false, true] {
            if conditional {
                values.conditional.insert("team[].flag".into());
            }
            let plan = values
                .select(
                    &decl,
                    &Widgets::default(),
                    &field,
                    "actor",
                    false,
                    &Names::new(),
                )
                .unwrap();
            let [note] = plan.notes.as_slice() else {
                panic!("expected exactly one actor receipt")
            };
            assert!(note.starts_with("Partial\tactor\tteam[i0].flag\t"));
            assert!(note.contains("actor lifetime estimated"));
            assert_eq!(note.contains("Conditional factory"), conditional);
        }
    }

    #[test]
    fn window_needs_both_verified_family_and_exact_clock() {
        let mut windows = Windows::default();
        windows.owned.insert("hud[]".into());
        windows.clocks.insert("hud[1]".into(), "timer".into());
        let mut notes = Vec::new();
        assert!(windows.describe("hud[0]", "hud[]", true, &mut notes).0 == Partial);
        assert!(windows.describe("hud[1]", "hud[]", false, &mut notes).0 == Partial);
        assert!(windows.describe("hud[1]", "hud[]", true, &mut notes).0 == Supported);
        assert_eq!(notes.len(), 3);
        assert!(notes.last().unwrap().ends_with("\thud[1]\ttimer"));
    }
}
