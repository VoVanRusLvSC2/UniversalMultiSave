//! The parent row owns the complete allocation, including the optional
//! published button. A separate child allocator would duplicate that button.
use super::{surface, Existing, Names, Output, Phase, Row, Schedule};
use ums_galaxy::frames::panel_children::{self as panels, Panel};

impl Existing {
    pub(in super::super) fn panel_workers(
        &mut self,
        frames: &mut String,
        source: &str,
        cursors: &[String],
        schedule: &Schedule,
        excluded: &Names,
    ) -> Result<Vec<String>, String> {
        if cursors.is_empty() {
            return Ok(vec![]);
        }
        let eligible = self
            .handles
            .keys()
            .filter(|p| {
                self.codec(p) == "existing-v1"
                    && !self.builders.contains(*p)
                    && !self.fixed.contains_key(*p)
                    && self.checked_child(p).is_none()
            })
            .cloned()
            .collect();
        self.panels = panels::install(
            frames,
            source,
            cursors,
            &schedule.fields,
            &eligible,
            excluded,
        )?;
        Ok(self
            .panels
            .iter()
            .filter(|(k, p)| **k == p.window)
            .map(|(_, p)| p.note())
            .collect())
    }

    pub(super) fn panel_helpers(&self, lines: &mut Vec<String>) {
        if self.panels.is_empty()
            && self.variants.is_empty()
            && self.grids.is_empty()
            && self.suspended.is_empty()
            && self.portraits.is_empty()
            && self.boards.is_empty()
        {
            return;
        }
        for body in [
            include_str!("../../../../../../../src/ums_scenario/galaxy/StockPosition.galaxy"),
            include_str!("../../../../../../../src/ums_scenario/galaxy/WindowGraph49.galaxy"),
            include_str!("../../../../../../../src/ums_scenario/galaxy/GraphControl49.galaxy"),
            panels::RESTORE,
        ] {
            super::super::install_helper(lines, body);
        }
        self.grid_helpers(lines);
        if !self.variants.is_empty() {
            super::super::install_helper(lines, panels::variants::HELPERS);
        }
    }
}

pub(super) fn step(p: &Panel, row: &Row, index: bool) -> Result<Output, String> {
    let mut out = Output::default();
    let w = &p.window;
    let b = &p.button;
    let args = p.args();
    if row.phase == Phase::Refresh {
        out.code = surface::refresh(row, index);
    } else if row.path == *w {
        match row.phase {
            Phase::Save => {
                out.code = format!(
                    r#"UMS_SaveBool(k+"Live",{w}>0); if (!UMSF75_Children(k,{w},{b},{args},0)) {{ return; }}"#
                );
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&format!(
                    "if (!UMSF75_Children(k,0,0,{args},1)) {{ return false; }}"
                ))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&format!(
                    "if (!UMSF75_Children(k,{w},{b},{args},2)) {{ return false; }}"
                ))?);
                out.report.push(format!("Supported\tDialog\t{w}\tIndexed window and anonymous stock children. Ordered replay, membership, seat properties and delayed owner checked. Fade interpolation estimated."));
            }
            Phase::Prepare => {
                out.code = format!(
                    r#"{w}=UMSF75_Replace(k,{w},{args}); if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return; }} {b}=UMSF75_Button(k,{w},{});"#,
                    p.recipe.len()
                );
            }
            Phase::Restore => {}
            _ => unreachable!(),
        }
    } else if row.phase == Phase::Save {
        out.report.push(format!("Supported\tControl\t{b}\tPublished button in {w}. Publication flag, wildcard subscription and event cell checked."));
    }
    Ok(out)
}
