//! Reuse the per-record owner analysis. Only take over complete families:
// every published button must have a checked parent and a click listener.
use super::{root, surface, BTreeMap, Existing, Names, Output, Phase, Row};
use ums_galaxy::frames::panel_children::variants::{self, Family};

impl Existing {
    pub(in super::super) fn panel_variants(
        &mut self,
        map: &mut String,
        frames: &mut String,
        source: &str,
        excluded: &Names,
    ) -> Result<Vec<String>, String> {
        let mut candidates = BTreeMap::<String, Names>::new();
        let mut rejected = Names::new();
        for (path, owner) in &self.checked_children {
            let w = &owner.owner;
            if !path.ends_with("[i1]")
                && owner.native == "c_triggerControlTypeButton"
                && self.checked_child(path).is_some()
                && self.codec(path) == "existing-v1"
                && self.codec(w) == "existing-v1"
                && !excluded.contains(root(w))
            {
                candidates
                    .entry(w.clone())
                    .or_default()
                    .insert(path.clone());
            } else {
                rejected.insert(w.clone());
            }
        }
        candidates.retain(|w, _| !rejected.contains(w));
        self.variants =
            variants::install(map, frames, source, &candidates, !self.panels.is_empty())?;
        Ok(self
            .variants
            .iter()
            .filter(|(k, f)| **k == f.window)
            .map(|(_, f)| f.note())
            .collect())
    }
}

pub(super) fn step(f: &Family, row: &Row, index: bool) -> Result<Output, String> {
    let mut out = Output::default();
    let w = &f.window;
    if row.phase == Phase::Refresh {
        out.code = surface::refresh(row, index);
    } else if row.path == *w {
        match row.phase {
            Phase::Save => {
                out.code = f.capture(0);
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&f.capture(1))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&f.capture(2))?);
                out.report.push(format!("Supported\tDialog\t{w}\tIndexed dialog with checked base and extension paths. Stock children replayed in order. Fade timing estimated."));
            }
            Phase::Prepare => out.code = f.restore(),
            Phase::Restore => {}
            _ => unreachable!(),
        }
    } else if row.phase == Phase::Save {
        out.report.push(format!("Supported\tControl\t{}\tLast published button for {w}. Membership, owner and click listeners checked.",row.path));
    }
    Ok(out)
}
