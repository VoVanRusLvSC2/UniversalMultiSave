//! Bind UI slots only after literal expansion. No surviving engine ID proves
//! ownership on its own. Save, rebuild and seat checks share this plan.
pub mod hosts;
pub mod rows;
pub(crate) mod tables;
use super::{scoped_axes as scoped, Slot};
use crate::{
    inventory::widget_sites::panels::Template,
    keys::binding_key,
    transfer::{owners::grid_key, registry::layout::declaration, Fields, Names, Routes},
};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct Evidence {
    pub borrowed: Names,
    pub direct: Names,
    pub cells: Names,
    pub branches: HashMap<String, usize>,
    pub scalar: Vec<(String, Vec<String>)>,
    pub templates: BTreeMap<String, Template>,
    pub roots: BTreeMap<String, (String, Vec<String>)>,
}
#[derive(Default)]
pub struct Plan {
    pub slots: HashMap<String, Slot>,
    pub order: HashMap<String, usize>,
    pub notes: Vec<String>,
    pub preflight: Vec<String>,
    pub verify: Vec<String>,
    pub links: Vec<String>,
}

impl Evidence {
    pub fn plan(
        &self,
        fields: &Fields,
        observed: &Names,
        isolated: &Routes,
        gaps: &Names,
        conflicts: &Names,
    ) -> Result<Plan, String> {
        let mut out = Plan::default();
        let mut replay = Routes::new();
        for (parent, members) in &self.scalar {
            for member in members {
                if self.borrowed.contains(member) {
                    if let Some(previous) = replay.insert(member.clone(), parent.clone()) {
                        if previous != *parent {
                            return Err(format!("Multiple replay owners for {member}"));
                        }
                    }
                }
            }
        }
        let mut sequence = vec![];
        for (path, kind, _) in fields {
            if gaps.contains(path) {
                continue;
            }
            let name = declaration(path);
            let mut slot = Slot {
                kind: kind.clone(),
                ..Slot::default()
            };
            if let Some(parent) = isolated.get(path) {
                if kind != "Control" || !self.direct.contains(&name) {
                    continue;
                }
                slot.parent = parent.clone();
            } else {
                if !observed.contains(path) {
                    continue;
                }
                slot.borrowed = self.borrowed.contains(&name);
                slot.branches = self.branches.get(&name).copied().unwrap_or_default();
                if !slot.borrowed
                    && slot.branches == 0
                    && !self.direct.contains(&name)
                    && !self.cells.contains(path)
                {
                    continue;
                }
                slot.replay_parent = replay.get(&name).cloned().unwrap_or_default();
            }
            if out.slots.insert(path.clone(), slot).is_none() {
                sequence.push(path);
            }
        }
        if !self.templates.is_empty() {
            self.attach(&mut out, fields, sequence, conflicts);
            out.emit(fields)?;
        }
        Ok(out)
    }

    fn attach(&self, out: &mut Plan, fields: &Fields, sequence: Vec<&String>, conflicts: &Names) {
        let positions: HashMap<_, _> = fields
            .iter()
            .enumerate()
            .filter(|(_, (_, kind, _))| kind == "Control")
            .map(|(i, (key, _, axes))| (key, (i, axes)))
            .collect();
        let mut parents = vec![];
        let mut siblings = HashMap::<String, Vec<_>>::new();
        let conflict = |path: &str| conflicts.contains(path.split('[').next().unwrap_or(path));
        for path in sequence {
            let Some((owner, kind, layout, site, block, axis, last)) =
                self.templates.get(&declaration(path))
            else {
                continue;
            };
            if !plain(&out.slots[path], true)
                || !(path.ends_with("[i0]") || path.ends_with("[i0][i1]"))
            {
                continue;
            }
            let parent = owner.replace("[]", "[i0]");
            let (Some((before, dims)), Some((after, axes))) =
                (positions.get(&parent), positions.get(path))
            else {
                continue;
            };
            if before >= after
                || dims.len() != 1
                || axes.first() != dims.first()
                || conflict(path)
                || conflict(&parent)
                || !out.slots.get(&parent).is_some_and(|s| plain(s, false))
            {
                continue;
            }
            out.notes.push(format!(
                "PanelRepair49\tControl\t{path}\t{parent}\t{kind}\t{layout}"
            ));
            let group = siblings.entry(parent.clone()).or_default();
            if group.is_empty() {
                parents.push(parent.clone());
            }
            group.push((*site, path, *block, axis, *last));
            out.slots.get_mut(path).unwrap().panel = Some((parent, kind.clone(), layout.clone()));
        }
        // A sibling order exists only within the same branch and iteration axis.
        let mut roots = vec![];
        for parent in parents {
            let group = siblings.get_mut(&parent).unwrap();
            group.sort();
            if group.len() > 1 {
                if !group
                    .windows(2)
                    .all(|p| p[0].2 == p[1].2 && p[0].3 == p[1].3 && p[0].4 < p[1].0)
                {
                    continue;
                }
                let mut order = vec![];
                for (i, item) in group.iter().enumerate() {
                    out.order.insert(item.1.clone(), i);
                    order.push(item.1.as_str());
                }
                out.notes.push(format!(
                    "PanelOrder49\tControl\t{parent}\t{}",
                    order.join(",")
                ));
            }
            let Some((host, members)) = self.roots.get(&declaration(&parent)) else {
                continue;
            };
            let mut live: Vec<_> = group.iter().map(|item| declaration(item.1)).collect();
            live.sort();
            if !conflicts.contains(host) && &live == members {
                out.slots.get_mut(&parent).unwrap().root_dialog = host.clone();
                roots.push(format!("PanelRoot49\tControl\t{parent}\t{host}"));
            }
        }
        out.notes.extend(roots);
    }
}
fn plain(slot: &Slot, allow_borrow: bool) -> bool {
    slot.kind == "Control"
        && (allow_borrow || !slot.borrowed)
        && slot.branches == 0
        && slot.parent.is_empty()
        && slot.replay_parent.is_empty()
        && slot.root_dialog.is_empty()
        && slot.panel.is_none()
}
impl Plan {
    fn emit(&mut self, fields: &Fields) -> Result<(), String> {
        for (path, _, axes) in fields {
            let Some(slot) = self.slots.get(path) else {
                continue;
            };
            let (parent, native, owner, linked, panel) =
                if let Some((parent, native, _)) = &slot.panel {
                    (
                        parent,
                        native.as_str(),
                        grid_key(parent)?,
                        !self.slots[parent].root_dialog.is_empty(),
                        false,
                    )
                } else if !slot.root_dialog.is_empty() {
                    let parent = &slot.root_dialog;
                    (
                        parent,
                        "c_triggerControlTypePanel",
                        format!("\"{}\"", binding_key(parent, "Dialog")),
                        false,
                        true,
                    )
                } else {
                    continue;
                };
            let root = if linked { owner.as_str() } else { "\"\"" };
            let key = grid_key(path)?;
            scoped(
                &mut self.links,
                axes,
                "    ",
                [format!(
                    "    UMSP50_Index({key},{path},{owner},{parent},{native},{panel});"
                )],
            );
            for (lines, call, value, save) in [
                (
                    &mut self.preflight,
                    format!("UMSP50_Record(k,{root},{panel})"),
                    "0",
                    true,
                ),
                (
                    &mut self.verify,
                    format!("UMSP50_Result(k,{path},{owner},{parent},{native},{panel})"),
                    path.as_str(),
                    false,
                ),
            ] {
                let verify=format!("        if (!{call} || !UMSP50_Seats(k,{value},{native},{save})) {{ return false; }}");
                scoped(
                    lines,
                    axes,
                    "        ",
                    [format!("        k={key};"), verify],
                );
            }
        }
        Ok(())
    }
}
