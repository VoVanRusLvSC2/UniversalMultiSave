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
            report: visual.report,
            ..Default::default()
        })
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
        self.facts = ast.rewind_facts(
            &source,
            refs.points.iter().copied().map(i64::from).collect(),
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
