//! A record may publish different sets of cells from several constructors.
//! Admit only complete owner groups with literal, bounded secondary axes.
use super::{root, surface, BTreeMap, Existing, Names, Output, Phase, Row, Schedule};
use ums_galaxy::frames::panel_children::grids::{self, Cells, Grid};

impl Existing {
    pub(in super::super) fn panel_grids(
        &mut self,
        map: &mut String,
        frames: &mut String,
        source: &str,
        schedule: &Schedule,
        excluded: &Names,
    ) -> Result<Vec<String>, String> {
        let mut candidates = BTreeMap::<String, Cells>::new();
        let mut rejected = Names::new();
        for (path, owner) in &self.checked_children {
            let w = &owner.owner;
            let info = (|| {
                if !path.ends_with("[i1]")
                    || excluded.contains(root(w))
                    || self.checked_child(path).is_none()
                    || self.codec(path) != "existing-v1"
                    || self.codec(w) != "existing-v1"
                {
                    return None;
                }
                let kind = match owner.native {
                    "c_triggerControlTypeButton" => 'B',
                    "c_triggerControlTypeImage" => 'I',
                    _ => return None,
                };
                let f = schedule.fields.iter().find(|f| f.path == *path)?;
                let width = f.axes.get(1)?.1.parse::<usize>().ok()?;
                if !(1..=48).contains(&width) {
                    return None;
                }
                Some((kind, width))
            })();
            if let Some(record) = info {
                candidates
                    .entry(w.clone())
                    .or_default()
                    .insert(path.clone(), record);
            } else {
                rejected.insert(w.clone());
            }
        }
        candidates.retain(|w, _| !rejected.contains(w));
        self.grids = grids::install(
            map,
            frames,
            source,
            &candidates,
            !self.panels.is_empty() || !self.variants.is_empty(),
        )?;
        Ok(self
            .grids
            .iter()
            .filter(|(k, f)| **k == f.window)
            .map(|(_, f)| f.note())
            .collect())
    }

    pub(super) fn grid_helpers(&self, lines: &mut Vec<String>) {
        if !self.grids.is_empty() {
            super::super::install_helper(lines, grids::GRID);
            for (p, g) in &self.grids {
                if *p == g.window {
                    lines.push(g.table());
                }
            }
        }
    }
}

pub(super) fn step(g: &Grid, row: &Row, index: bool) -> Result<Output, String> {
    let mut out = Output::default();
    let w = &g.window;
    if row.phase == Phase::Refresh {
        out.code = surface::refresh(row, index);
    } else if row.path == *w {
        match row.phase {
            Phase::Save => {
                out.code = g.capture(0);
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&g.capture(1))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&g.capture(2))?);
                out.report.push(format!("Supported\tDialog\t{w}\tClosed grid layouts. Row order, helper artwork, occupied slots and model journal checked. Fade timing estimated."));
            }
            Phase::Prepare => out.code = g.restore(),
            Phase::Restore => {}
            _ => unreachable!(),
        }
    } else if row.phase == Phase::Save {
        out.report.push(format!("Supported\tControl\t{}\tIndexed child cells in {w}. Vacancies, aliases and click targets checked.",row.path));
    }
    Ok(out)
}
