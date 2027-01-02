//! Keep the pre-observation source for registration facts. A generated
//! pause guard must not be mistaken for an author-supplied event condition.
use super::{expanded, Analysis, Failure, Manifest};
use crate::gui::{document, presentation::Options};
use serde_json::{json, Value};
use ums_galaxy::events::rewind::{Facts, Listener};

#[derive(Default)]
pub struct Plan {
    original: String,
    pub(super) repaint: String,
    per_player_repaint: Option<String>,
    pub(super) report: String,
    pub(super) placement_report: String,
    pub(super) conditions: usize,
    pub(super) guards: usize,
    pub(super) facts: Facts,
    pub(super) placed: Vec<Listener>,
}

impl Plan {
    pub fn prepare(
        ast: &mut Analysis,
        out: &mut expanded::Output,
        cinema: bool,
        vision: bool,
        refs: &Manifest,
    ) -> Result<Self, Failure> {
        let options = Options {
            cinema,
            vision,
            doodads: refs.doodads.iter().copied().collect(),
        };
        let (visual, edits) = document::visual(
            ast,
            &out.xml,
            &out.code,
            &out.runtime.frames.script,
            options,
        )?;
        out.stage(edits)?;
        let original = std::mem::replace(&mut out.code, visual.code);
        out.runtime.frames.script = visual.runtime;
        Ok(Self {
            original,
            repaint: visual.repaint,
            per_player_repaint: visual.per_player_repaint,
            report: visual.report,
            ..Default::default()
        })
    }

    pub fn camera(&mut self, sites: usize) {
        // Dynamic bounds can be observed even without a constant camera
        // action to replace. Both cases need an exact observer inventory.
        if sites > 0 {
            self.report.push_str(&format!(
                "CameraBounds49\t{sites}\tObserved camera bounds\n"
            ));
        }
        if let Some(repaint) = self.per_player_repaint.take().filter(|_| sites > 0) {
            self.repaint = repaint;
            self.report.push_str(&format!(
                "CameraStage49\t{sites}\tPer-player checkpoint takes precedence over constant camera replay\n"
            ));
        }
    }

    // The map and its generated workers share one placement namespace.
    // Instrument them together before publishing the script, after actor
    // ownership has been decided from the original expressions.
    pub fn placements(
        &mut self,
        ast: &mut Analysis,
        out: &mut expanded::Output,
        refs: &Manifest,
        folder: &std::path::Path,
    ) -> Result<(), Failure> {
        let (code, workers, report) = crate::doodads::project(
            ast,
            std::mem::take(&mut out.code),
            std::mem::take(&mut out.runtime.frames.script),
            refs.doodads.iter().copied().collect(),
            Some(folder),
        )?;
        out.code = code;
        out.runtime.frames.script = workers;
        self.report.push_str(&report);
        self.placement_report = report;
        Ok(())
    }

    pub fn finish(
        &mut self,
        ast: &mut Analysis,
        out: &mut expanded::Output,
        refs: &Manifest,
    ) -> Result<(), Failure> {
        let mut source = std::mem::take(&mut self.original);
        source.push('\n');
        source.push_str(&out.runtime.frames.script);
        self.facts = ast.rewind_with_placements(
            &source,
            refs.points.iter().copied().map(i64::from).collect(),
            refs.regions.ids.iter().copied().map(i64::from).collect(),
            refs.units.iter().copied().map(i64::from).collect(),
        )?;
        let verified = refs.units.iter().map(i32::to_string).collect();
        self.placed = ums_galaxy::events::rewind::placed(&self.facts, &verified);
        let (code, count, patch) =
            document::conditions(&out.xml, &out.code).map_err(Failure::InvalidPlan)?;
        out.stage(patch)?;
        self.conditions = count;
        let (code, count, patch) =
            document::pause(&out.xml, &code, "").map_err(Failure::InvalidPlan)?;
        out.stage(patch)?;
        self.guards = count;
        out.code = code;
        Ok(())
    }

    pub fn artifact(&self) -> Value {
        json!({"repaint":self.repaint,"report":self.report,"placedConditions":self.conditions,
            "pauseGuards":self.guards,"originalEvents":self.facts,"placedListeners":self.placed})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::{frontend, Compiler};
    use ums_recovery::query::Policy;

    #[test]
    fn only_a_complete_camera_transaction_can_replace_the_constant_stage() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let code = "include \"TriggerLibs/NativeLib\"\nvoid Reset(){CameraSetBounds(PlayerGroupAll(),RegionEntireMap(),true);}";
        let worker = "void Move(region box){CameraSetBounds(PlayerGroupSingle(2),box,false);}";
        let (_, journal) = ast
            .observe_actions(code, false, &Default::default())
            .unwrap();
        assert_eq!(journal.recipes.len(), 1);
        for (include, covered) in [
            (
                "void Show(region r){CameraSetBounds(PlayerGroupAll(),r,true);}",
                true,
            ),
            (
                "void CameraSetBounds(playergroup g,region r,bool option){}",
                false,
            ),
            ("void Broken({CameraSetBounds()", false),
        ] {
            let sites = ast
                .camera_bounds(vec![code.into(), worker.into(), include.into()])
                .unwrap()
                .map_or(0, |(_, count)| count);
            assert_eq!(sites, if covered { 3 } else { 0 });
            let (repaint, per_player_repaint) =
                ums_galaxy::presentation::gui::replay_variants(vec![], journal.recipes.clone());
            let mut plan = Plan {
                repaint,
                per_player_repaint,
                ..Plan::default()
            };
            plan.camera(sites);
            assert_eq!(plan.repaint.contains("void UMSR_Stage()"), !covered);
            assert_eq!(plan.report.contains("CameraStage49\t"), covered);
            assert_eq!(plan.report.contains("CameraBounds49\t3\t"), covered);
            let mut dynamic = Plan::default();
            dynamic.camera(sites);
            assert_eq!(dynamic.report.contains("CameraBounds49\t3\t"), covered);
            assert!(!dynamic.report.contains("CameraStage49\t"));
            assert!(plan.repaint.contains("CameraSetBounds("));
        }
    }
}
