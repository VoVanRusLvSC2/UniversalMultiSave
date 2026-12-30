//! The published head can point at a different seat when a save happens
//! between window and image creation. Verify both private arrays separately
//! from the source handles. Never infer their state from the head verdict.
use super::{binding_key, surface, Head, Phase, Staged};
use std::collections::BTreeMap;
use ums_galaxy::transfer::pipeline::{Field, Pipeline, Program};

fn slot(f: &Field, head: &Head) -> bool {
    matches!(&f.axes[..], [(axis, width)] if axis=="i0" && width=="16")
        && f.kind == head.kind
        && f.path.strip_suffix("[i0]") == Some(head.slots.as_str())
}

impl Staged {
    pub(in super::super) fn verify_slots(
        &self,
        pipeline: &Pipeline<'_>,
        body: &Program,
        checks: &[String],
    ) -> Result<Vec<String>, String> {
        if self.histories.is_empty() {
            return Ok(vec![]);
        }
        let mut published = BTreeMap::new();
        for (field, head) in &self.histories {
            let path = format!("{}[i0]", head.slots);
            let mut rows = pipeline.schedule.fields.iter().filter(|f| f.path == path);
            let Some(f) = rows.next() else {
                return Err(format!("Missing seat storage for {field}"));
            };
            if !slot(f, head)
                || rows.next().is_some()
                || published.insert(path, (field, head, f)).is_some()
            {
                return Err(format!("Ambiguous seat storage for {field}"));
            }
        }
        let mut verdicts = vec![];
        for (panel, (field, head, window)) in &published {
            if head.kind != "Dialog" {
                continue;
            }
            let dialog = self
                .windows
                .get(panel)
                .ok_or_else(|| format!("Missing seat owner {panel}"))?;
            let (image, args) = dialog.seat_pair.as_ref().ok_or("Missing seat pair")?;
            let (child, peer, control) = published.get(image).ok_or("Missing seat image")?;
            if peer.kind != "Control"
                || head.seat != peer.seat
                || head.worker != peer.worker
                || args.len() != 6
            {
                return Err(format!("Conflicting seat ownership for {image}"));
            }

            // Require the cursor, stage, per-seat property and head checks
            // in the actual phase lists used by the final assembly.
            let expected = template!("PlayerImageCheck")
                .replace("@width", "16")
                .replace("@window", &binding_key(panel, "Dialog"))
                .replace("@modal", &args[5])
                .replace("@image", &binding_key(image, "Control"));
            let mut valid = checks.contains(&expected)
                && checks
                    .iter()
                    .any(|line| line.trim() == "if (!UMSF48_PlayerFrames()) { return false; }");
            for (name, kind) in [(field, "Dialog"), (child, "Control")] {
                let function = format!("UMSF49_Head{}", binding_key(name, kind));
                valid &= body
                    .lines
                    .iter()
                    .filter(|l| l.contains(&format!("{function}(0)")))
                    .count()
                    == 1
                    && checks.contains(&format!("    if (!{function}(1)) {{ return false; }}"))
                    && self
                        .readback
                        .contains(&format!("    if (!{function}(2)) {{ return false; }}"));
            }
            for phase in [Phase::Save, Phase::Prepare, Phase::Restore] {
                let row = pipeline
                    .plan
                    .row(panel, "Dialog", window.axes.clone(), phase)?;
                valid &= body.confirms(pipeline, &row, &dialog.emit(pipeline.plan, &row)?)?;
            }
            let row = pipeline
                .plan
                .row(image, "Control", control.axes.clone(), Phase::Save)?;
            let capture =
                surface::Control::default().capture(pipeline.plan, &row, &row.key_line)?;
            valid &= body.confirms(pipeline, &row, &capture)?;
            for (kind, path, source) in [("Dialog", panel, field), ("Control", image, child)] {
                let status = if valid { "Supported" } else { "Partial" };
                let detail = if valid {
                    "16 private seats. Publication, empty stage, recreation, properties and head rebinding checked. Fade interpolation estimated."
                } else {
                    "Private seat history. Not all emitted transfer phases and readback guards were confirmed."
                };
                verdicts.push(format!(
                    "{status}\t{kind}\t{source}\t{detail} Private storage {path}"
                ));
                verdicts.push(format!(
                    "{status}\t{kind}\t{path}\t{detail} Source {source}"
                ));
            }
        }
        if verdicts.len() != 2 * published.len() {
            return Err("Not all seat histories have a unique pair".into());
        }
        Ok(verdicts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_slot_identity_includes_kind_and_extent() {
        let head = Head {
            worker: "start".into(),
            seat: "p".into(),
            slots: "a".into(),
            kind: "Dialog",
        };
        let mut row = Field {
            path: "a[i0]".into(),
            kind: "Dialog".into(),
            axes: vec![("i0".into(), "16".into())],
        };
        assert!(slot(&row, &head));
        row.kind = "Control".into();
        assert!(!slot(&row, &head));
        row.kind = "Dialog".into();
        row.axes[0].1 = "15".into();
        assert!(!slot(&row, &head));
    }
}
