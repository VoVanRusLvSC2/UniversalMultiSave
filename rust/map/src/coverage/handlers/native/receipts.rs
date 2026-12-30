//! Project the selected runtime plan into the same value policy used by the
//! reference builder. A recognized declaration alone is never a lifetime proof.
use super::super::inventory::Inventory;
use ums_galaxy::{
    inventory::{
        policy::{Declarations, Field, Widgets},
        values::{Values, Windows},
    },
    transfer::{pipeline, registry::layout::declaration, Names, Plan},
};

#[derive(Default)]
pub(super) struct Receipts {
    values: Values,
    recipes: Names,
}

impl Receipts {
    pub(super) fn new(
        plan: &Plan,
        inventory: &Inventory,
        cinema: bool,
        conditional: Names,
    ) -> Self {
        let w = &inventory.windows;
        Self {
            recipes: plan.windows.keys().cloned().collect(),
            values: Values {
                cinema,
                conditional,
                actors: plan.visual_paths.clone(),
                boards: plan.boards.clone(),
                checked: plan.checked_boards.clone(),
                // Only complete board families are safe to clear on destruction.
                // A checked board can also be permanent, so keep the sets distinct.
                retiring: inventory.domains.retiring.clone(),
                startup: plan.startup_timers.clone(),
                retired: plan.retire_timers.clone(),
                windows: Windows {
                    direct: w.direct.keys().cloned().collect(),
                    checked: plan.checked_windows.clone(),
                    owned: plan.owned_windows.clone(),
                    clocks: plan.window_clocks.clone(),
                    layouts: inventory
                        .timer_bindings
                        .layouts
                        .clone()
                        .into_iter()
                        .collect(),
                    records: w.records.clone().into_iter().collect(),
                    conflicts: w
                        .recipes
                        .iter()
                        .filter(|(_, r)| r.is_none())
                        .map(|(k, _)| k.clone())
                        .collect(),
                },
                ..Default::default()
            },
        }
    }

    pub(super) fn describe(
        &self,
        plan: &Plan,
        f: &pipeline::Field,
    ) -> Result<Option<Vec<String>>, String> {
        if !plan.expanded || plan.absent.contains(&f.path) {
            return Ok(None);
        }
        let family = declaration(&f.path);
        let managed = match f.kind.as_str() {
            "timer" | "TimerWindow" => false,
            "actor" if self.values.actors.contains(&family) => false,
            "Cutscene" if self.values.cinema => false,
            "int" if plan.boards.contains(&family) => false,
            "Objective" => {
                plan.goals.contains(&family) && !plan.destroyed_all.contains("Objective")
            }
            _ => return Ok(None),
        };
        let row = Field {
            path: f.path.clone(),
            kind: f.kind.clone(),
            axes: f.axes.clone(),
        };
        let result = self.values.select(
            &Declarations {
                expanded: true,
                ..Default::default()
            },
            &Widgets::default(),
            &row,
            &row.kind,
            managed,
            &self.recipes,
        )?;
        Ok(Some(result.notes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(kind: &str) -> pipeline::Field {
        pipeline::Field {
            path: "value".into(),
            kind: kind.into(),
            axes: vec![],
        }
    }

    #[test]
    fn only_a_proven_retiring_board_emits_a_release() {
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let mut f = field("int");
        f.path = "board[i0]".into();
        plan.boards.insert("board[]".into());
        let mut receipts = Receipts::default();
        receipts.values.boards.clone_from(&plan.boards);
        receipts.values.checked.insert(f.path.clone());
        let before = receipts.describe(&plan, &f).unwrap().unwrap();
        assert_eq!(before.len(), 1);
        assert!(before[0].starts_with("Supported\t"));
        receipts.values.retiring.insert(f.path.clone());
        let notes = receipts.describe(&plan, &f).unwrap().unwrap();
        assert_eq!(notes[0], "BoardRelease50\tint\tboard[i0]\tboard[]");
        assert_eq!(notes[1], before[0]);
    }

    #[test]
    fn countdown_evidence_is_specific_to_the_field_and_phase() {
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let mut receipts = Receipts::default();
        let f = field("timer");
        receipts.values.startup.insert("other".into());
        assert!(receipts.describe(&plan, &f).unwrap().unwrap()[0].starts_with("Partial\t"));
        receipts.values.startup.insert(f.path.clone());
        assert!(receipts.describe(&plan, &f).unwrap().unwrap()[0].starts_with("Supported\t"));
        plan.absent.insert(f.path.clone());
        assert!(receipts.describe(&plan, &f).unwrap().is_none());
    }

    #[test]
    fn destroying_all_objectives_invalidates_managed_proof() {
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let receipts = Receipts::default();
        let f = field("Objective");
        plan.goals.insert(f.path.clone());
        assert!(receipts.describe(&plan, &f).unwrap().unwrap()[0].starts_with("Supported\t"));
        plan.destroyed_all.insert(f.kind.clone());
        assert!(receipts.describe(&plan, &f).unwrap().unwrap()[0].starts_with("Partial\t"));
    }

    #[test]
    fn window_needs_both_a_factory_and_clock_to_claim_owned_restore() {
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let mut receipts = Receipts::default();
        let f = field("TimerWindow");
        receipts.recipes.insert(f.path.clone());
        receipts.values.windows.owned.insert(f.path.clone());
        assert!(receipts
            .describe(&plan, &f)
            .unwrap()
            .unwrap()
            .last()
            .unwrap()
            .starts_with("Partial\t"));
        receipts
            .values
            .windows
            .clocks
            .insert(f.path.clone(), "clock".into());
        let notes = receipts.describe(&plan, &f).unwrap().unwrap();
        assert!(notes
            .iter()
            .any(|r| r == "WindowClock49\tTimerWindow\tvalue\tclock"));
        assert!(notes.last().unwrap().starts_with("Supported\t"));
    }
}
