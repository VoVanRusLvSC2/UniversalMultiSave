//! Build a single change set. Failed joins never publish partial graph edits.
use super::super::{resolve, Decision};
use super::*;
use crate::transfer::ascii_json;

#[derive(Default)]
pub struct Update {
    pub edits: Vec<(usize, String)>,
    pub records: Vec<String>,
    pub built: HashMap<String, (String, String, String)>,
    pub absolute: Names,
    pub grids: Routes,
    pub anchors: Routes,
    pub inherited: Names,
    pub samples: HashMap<String, u32>,
    pub lists: HashMap<String, usize>,
    pub scroll: Names,
}

// NativeLib initializes these three stock controls with absolute offsets.
// Only use those defaults when every operation preserves the attachment.
fn absolute_layout(ops: &Effects, native: &str) -> bool {
    let [maker] = ops.makers.as_slice() else {
        return false;
    };
    matches!(
        (maker.as_str(), native),
        (
            "libNtve_gf_CreateDialogItemLabel",
            "c_triggerControlTypeLabel"
        ) | (
            "libNtve_gf_CreateDialogItemButton",
            "c_triggerControlTypeButton"
        ) | (
            "libNtve_gf_CreateDialogItemImage",
            "c_triggerControlTypeImage"
        )
    ) && ops.escapes.is_empty()
        && ops.baseline.is_empty()
        && ops.writes.iter().all(|op| {
            matches!(
                op.as_str(),
                "DialogControlSetVisible"
                    | "DialogControlFadeTransparency"
                    | "libNtve_gf_SetDialogItemImage"
                    | "libNtve_gf_SetDialogItemTooltip"
                    | "libNtve_gf_SetDialogItemText"
            )
        })
}

impl Source {
    fn positions(&self, records: &mut Vec<String>, path: &str, parent: &str) -> Result<(), String> {
        let mut positions = self.layouts.iter().filter(|(p, ..)| p == path);
        if let Some((_, a, x, y)) = positions.next() {
            if positions.next().is_some() {
                return Err(format!("Multiple staged positions for {path}"));
            }
            records.push(format!("StagedPosition49\tControl\t{path}\t{a}\t{x}\t{y}"));
        } else {
            records.push(format!("StagedDefault49\tControl\t{path}\t{parent}"));
            for (_, a, x, y) in self.priors.iter().filter(|(p, ..)| p == path) {
                records.push(format!("PriorPosition49\tControl\t{path}\t{a}\t{x}\t{y}"));
            }
        }
        Ok(())
    }

    fn journal(&self, out: &mut Update, path: &str, index: usize) {
        let (_, _, _, labels, selected, offset, layout, writers) = &self.lists[index];
        out.lists.insert(path.into(), index);
        for (tag, record) in [("ListLayout50", layout), ("ListWriters50", writers)] {
            if let Some(data) = record {
                out.records.push(format!("{tag}\tControl\t{path}\t{data}"));
            }
        }
        let labels = ascii_json(&serde_json::json!(labels));
        out.records.push(format!(
            "BuilderRows50\tControl\t{path}\t{selected}\t{labels}\t{offset}"
        ));
    }

    pub fn compile(mut self, registry: &Registry, report: &[String]) -> Result<Update, String> {
        let links = self.join(registry, report)?;
        let mut out = Update::default();
        let routes = projection::routes(report, false);
        for edit in resolve(&mut self.evidence, report)? {
            let path = edit.path;
            let parent = edit.parent;
            let codec = if edit.projected { "Raw48" } else { "Child" };
            let key = declaration(&path);
            let facts = &self.evidence;
            let proof = match edit.decision {
                Decision::Guarded => {
                    out.edits.push((edit.index,format!("Partial\tControl\t{path}\tTyped child with runtime parent check. External call may change dialog cursor.")));
                    continue;
                }
                Decision::Mixed => {
                    let native = &facts.raw[&path];
                    if let Some(extra) = self.mixed.bind(
                        &path,
                        &parent,
                        native,
                        &facts.effects[&key],
                        report,
                        &routes,
                    ) {
                        out.edits.push((edit.index,format!("Supported\tControl\t{path}\tBuilder stock control. Per-slot type, property journal, placement and event routes checked. Fade interpolation approximate.")));
                        out.records.extend(extra);
                        out.built
                            .insert(path, (native.clone(), parent, "Raw48".into()));
                    }
                    continue;
                }
                Decision::Stock(p) => p,
            };
            let ops = &facts.effects[&key];
            let native = proof.native;
            if let Some(target) = proof.anchor {
                out.records
                    .push(format!("BuilderAnchor49\tControl\t{path}\t{target}"));
                let anchors = if edit.projected {
                    &mut out.grids
                } else {
                    &mut out.anchors
                };
                anchors.insert(path.clone(), target);
            }
            if proof.checkbox {
                out.records.push(format!(
                    "BuilderCheckbox49\tControl\t{path}\t{}",
                    ops.makers[0]
                ));
            }
            if proof.inherited {
                out.inherited.insert(path.clone());
                out.records
                    .push(format!("StagedInheritance49\tControl\t{path}\t{parent}"));
            }
            let staged = links.staged.get(&path);
            if staged.is_none()
                && !proof.inherited
                && !proof.archived
                && !proof.journal
                && proof.sample == 0
                && !self.scroll.contains_key(&path)
                && !out.anchors.contains_key(&path)
                && !out.grids.contains_key(&path)
                && !facts.guarded.contains(&path)
                && !facts.branches.contains(&path)
                && absolute_layout(ops, &native)
            {
                out.absolute.insert(path.clone());
                out.records
                    .push(format!("AbsoluteLayout47\tControl\t{path}"));
            }
            if let Some((host, trigger, owner, step, maker)) = staged {
                out.records.push(format!(
                    "StagedChild49\tControl\t{path}\t{host}\t{trigger}\t{owner}\t{step}\t{maker}"
                ));
                if maker == staged::IMAGE {
                    self.positions(&mut out.records, &path, &parent)?;
                }
            }
            if proof.journal {
                let Some(&index) = links.lists.get(&path) else {
                    return Err(format!("Missing list journal for {path}"));
                };
                self.journal(&mut out, &path, index);
            }
            if proof.sample != 0 {
                let kind = native.trim_start_matches("c_triggerControlType");
                out.samples.insert(path.clone(), proof.sample);
                out.records.push(format!(
                    "StockSample49\tControl\t{path}\t{kind}\t{}",
                    proof.sample
                ));
            }
            for peer in links.peers.get(&path).into_iter().flatten() {
                out.records
                    .push(format!("SelectionUse50\tControl\t{peer}\t{path}\t{parent}"));
            }
            if let Some(scroll) = self.scroll.get(&path) {
                out.scroll.insert(path.clone());
                out.records
                    .push(format!("ScrollFrame50\t{path}\t{}", scroll.join("\t")));
            }
            let mut events = ops.events.clone();
            events.sort();
            for callback in events {
                out.records
                    .push(format!("BuilderEvent49\tControl\t{path}\t{callback}"));
            }
            let writes = if ops.writes.is_empty() {
                "constructor".to_string()
            } else {
                ops.writes.join(",")
            };
            out.records.push(format!(
                "BuilderControl49\tControl\t{path}\t{parent}\t{native}\t{codec}\t{writes}"
            ));
            let guarded = facts.guarded.contains(&path);
            let closed = links.startup.contains(&path) && guarded && edit.projected;
            let branch = facts.branches.contains(&path);
            let status = if (guarded && !closed) || branch {
                "Partial"
            } else {
                "Supported"
            };
            let caveat = if branch {
                " Relative drawing order of factory siblings is unverified."
            } else if closed {
                " Startup-only dialog creators. Registered parent checked at capture, preflight and restore."
            } else if guarded {
                " External call may change dialog cursor."
            } else {
                ""
            };
            let mut row = if proof.archived {
                out.records
                    .push(format!("RefreshMeter50\tControl\t{path}\t{parent}"));
                format!("Partial\tControl\t{path}\tMeter properties checked. Generation history pending.")
            } else {
                format!("{status}\tControl\t{path}\tBuilder stock control. Parent, presence, type, placement and seat journal checked. Localized text presence only. Fade interpolation approximate.{caveat}")
            };
            if staged.is_some() {
                row.push_str(" Staged worker verified.");
            }
            out.edits.push((edit.index, row));
            out.built.insert(path, (native, parent, codec.into()));
        }
        Ok(out)
    }
}
