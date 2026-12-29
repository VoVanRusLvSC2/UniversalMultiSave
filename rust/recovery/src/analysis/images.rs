//! Recover image arrays split over waits. Evidence must agree at the
//! constructor, the saved frame slot and every assignment in the source.
use super::{input, literal, Analysis, Failure, Scalar};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{
    calls::Syntax,
    frames::handoff::stage::Case,
    keys::binding_key,
    transfer::{art::Cells, dialogs, Names, Routes},
    Kind,
};

pub type Frame = (
    usize,
    String,
    Vec<(String, bool)>,
    Vec<usize>,
    Routes,
    Vec<Case>,
);
pub type Sizes = HashMap<String, usize>;
pub type Windows = (HashMap<String, usize>, Routes);
pub struct Inputs {
    pub windows: Windows,
    pub frames: Vec<Frame>,
    pub builders: Names,
    pub sizes: Sizes,
    pub external: Names,
    pub excluded: Names,
    pub conflicts: Names,
    pub edges: Names,
    pub startup: Names,
    pub report: Vec<String>,
}

#[derive(Default)]
pub struct Output {
    pub windows: dialogs::Families,
    pub lines: Vec<String>,
    pub cells: Vec<(String, Cells)>,
    pub sequences: Vec<(String, Vec<String>)>,
    pub defaults: Vec<(String, usize, String)>,
    pub report: Vec<String>,
    pub checks: Vec<String>,
}

struct Writer<'a> {
    callback: &'a str,
    selector: &'a str,
    cell: usize,
    parent: &'a str,
    frame: &'a Frame,
    step: usize,
    size: usize,
}

fn candidates<'a>(frames: &'a [Frame], builders: &Names) -> BTreeMap<&'a str, Vec<Writer<'a>>> {
    let mut found = BTreeMap::new();
    for frame in frames {
        let (_, callback, edges, steps, slots, cases) = frame;
        if callback.is_empty()
            || edges.len() != steps.len()
            || steps.windows(2).any(|p| p[0] >= p[1])
        {
            continue;
        }
        for (step, child, constructor, _, indices) in cases {
            let [(slot, size, Some(cell))] = indices.as_slice() else {
                continue;
            };
            let (Ok(cell), Ok(size)) = (cell.parse::<usize>(), size.parse::<usize>()) else {
                continue;
            };
            let Ok(index) = steps.binary_search(step) else {
                continue;
            };
            let (target, control) = &edges[index];
            if !child || !control || cell >= size {
                continue;
            }
            let Ok(target) = Syntax::parse(target) else {
                continue;
            };
            let [name, open, selector, close] = target.items.as_slice() else {
                continue;
            };
            if name.kind != Kind::Name
                || open.text != "["
                || close.text != "]"
                || selector.kind != Kind::Name
                || slots.get(selector.text) != Some(slot)
            {
                continue;
            }
            let Ok(tree) = Syntax::parse(constructor) else {
                continue;
            };
            let [ctor, open, parent, comma, kind, close] = tree.items.as_slice() else {
                continue;
            };
            if ctor.text != "DialogControlCreate"
                || open.text != "("
                || comma.text != ","
                || close.text != ")"
                || kind.text != "c_triggerControlTypeImage"
                || parent.kind != Kind::Name
            {
                continue;
            }
            if !builders.contains(parent.text)
                || !edges[..index].iter().any(|(n, c)| !c && n == parent.text)
            {
                continue;
            }
            found
                .entry(name.text)
                .or_insert_with(Vec::new)
                .push(Writer {
                    callback,
                    selector: selector.text,
                    cell,
                    parent: parent.text,
                    frame,
                    step: *step,
                    size,
                });
        }
    }
    found
}

fn sequence(
    path: &str,
    writer: &Writer,
    siblings: &HashSet<(usize, usize, String, String)>,
    arrays: &Names,
    edges: &Names,
) -> Option<Vec<String>> {
    let (owner, _, targets, steps, _, _) = writer.frame;
    let parent = writer.parent;
    if targets.len() < 3 || targets[0].0 != parent || targets[0].1 {
        return None;
    }
    let mut seen = HashSet::new();
    let mut members = vec![];
    for ((name, child), &pc) in targets.iter().zip(steps).skip(1) {
        if !child {
            return None;
        }
        let member = if pc == writer.step {
            path
        } else {
            if name.contains('[')
                || edges.contains(name)
                || arrays.contains(name)
                || !siblings.contains(&(*owner, pc, name.clone(), parent.into()))
            {
                return None;
            }
            name.as_str()
        };
        if !seen.insert(member) {
            return None;
        }
        members.push(member.to_owned());
    }
    seen.contains(path).then_some(members)
}

type Writers = Vec<(String, Vec<(String, String)>)>;

impl Analysis<'_> {
    pub fn staged_images(&mut self, source: String, input_data: Inputs) -> Result<Output, Failure> {
        let Inputs {
            windows,
            frames,
            builders,
            sizes,
            external,
            excluded,
            conflicts,
            edges,
            startup,
            report,
        } = input_data;
        let mut out = Output {
            report,
            ..Default::default()
        };
        let found = candidates(&frames, &builders);
        if found.is_empty() {
            return Ok(out);
        }
        let text = Scalar::Text(input(source));
        let names = found.keys().copied().collect::<Vec<_>>();
        let query = |value| [text.clone(), Scalar::Text(literal(&value))];
        let writers: Writers =
            serde_json::from_value(self.result("umsImageCellUses", &query(json!(names)))?)
                .map_err(|e| Failure::Query(e.to_string()))?;
        let mut supported = Names::new();
        let mut siblings = HashSet::new();
        for row in &out.report {
            let fields: Vec<_> = row.split('\t').collect();
            match fields.as_slice() {
                ["Supported", "Control", path, ..] => {
                    supported.insert((*path).into());
                }
                ["StagedChild49", "Control", name, parent, _, owner, pc, ..] => {
                    if let (Ok(owner), Ok(pc)) = (owner.parse(), pc.parse()) {
                        siblings.insert((owner, pc, (*name).into(), (*parent).into()));
                    }
                }
                _ => {}
            }
        }
        let mut admitted = vec![];
        let mut arrays = Names::new();
        let mut parents = HashMap::new();
        for (name, mut evidence) in writers {
            let path = format!("{name}[i0]");
            let Some(records) = found.get(name.as_str()) else {
                continue;
            };
            let Some(&size) = sizes.get(&path) else {
                continue;
            };
            let partial = format!("Partial\tControl\t{path}\tExisting control");
            if external.contains(&name)
                || conflicts.contains(&name)
                || excluded.contains(&path)
                || !out.report.contains(&partial)
            {
                continue;
            }
            let mut required = vec![];
            let mut distinct = HashSet::new();
            let mut cells = vec![];
            for r in records {
                if r.size != size
                    || external.contains(r.parent)
                    || conflicts.contains(r.parent)
                    || !distinct.insert(r.cell)
                {
                    break;
                }
                required.push((r.callback.to_owned(), r.selector.to_owned()));
                cells.push((r.cell, r.parent.to_owned()));
            }
            evidence.sort_unstable();
            required.sort_unstable();
            if cells.len() != records.len() || evidence != required {
                continue;
            }
            for r in records {
                let (cell, parent, owner, step) = (r.cell, r.parent, r.frame.0, r.step);
                *parents.entry(parent).or_insert(0usize) += 1;
                out.report.push(format!(
                    "ImageCell50\tControl\t{path}\t{cell}\t{parent}\t{owner}\t{step}"
                ));
            }
            cells.sort_unstable();
            arrays.insert(path.clone());
            out.cells.push((path.clone(), cells));
            admitted.push((name, path, records, size, partial));
        }
        let mut defaults = vec![];
        for (name, path, records, size, _) in &admitted {
            let mut hosts = vec![];
            for r in *records {
                let parent = r.parent;
                if parents[parent] != 1 {
                    continue;
                }
                let Some(members) = sequence(path, r, &siblings, &arrays, &edges) else {
                    continue;
                };
                let owner = r.frame.0;
                out.report.push(format!(
                    "ImageOrder50\tDialog\t{parent}\t{owner}\t{}",
                    members.join(",")
                ));
                let keys = members
                    .iter()
                    .map(|member| {
                        let key = binding_key(member, "Control");
                        if member == path {
                            format!("{key}_{}", r.cell)
                        } else {
                            key
                        }
                    })
                    .collect::<Vec<_>>();
                for pair in keys.windows(2) {
                    out.checks.push(format!(
                        "    if (!UMSF50_CellOrder(\"{}\",\"{}\")) {{ return false; }}",
                        pair[0], pair[1]
                    ));
                }
                if startup.contains(r.callback)
                    && members.iter().all(|m| m == path || supported.contains(m))
                {
                    hosts.push((r.cell, parent, r.callback));
                }
                out.sequences.push((parent.into(), members));
            }
            if hosts.len() == records.len() {
                hosts.sort_unstable();
                let owners = hosts
                    .into_iter()
                    .map(|(_, p, c)| (p, c))
                    .collect::<Vec<_>>();
                defaults.push((name, (size, owners)));
            }
        }
        if defaults.is_empty() {
            return Ok(out);
        }
        let verdicts: Vec<(String, String)> =
            serde_json::from_value(self.result("umsImageCellDefaults", &query(json!(defaults)))?)
                .map_err(|e| Failure::Query(e.to_string()))?;
        for (name, empty) in verdicts {
            let Some((_, path, records, size, partial)) = admitted.iter().find(|r| r.0 == name)
            else {
                continue;
            };
            if !defaults.iter().any(|(n, _)| **n == name)
                || !matches!(empty.as_str(), "0" | "c_invalidDialogControlId")
            {
                continue;
            }
            let mut indices = out.report.iter().enumerate().filter(|(_, r)| *r == partial);
            let Some((index, _)) = indices.next() else {
                continue;
            };
            if indices.next().is_some() {
                continue;
            }
            for row in &mut out.report {
                let Some(remaining) = row.strip_prefix("PendingControlSlot50\tControl\t") else {
                    continue;
                };
                let parts: Vec<_> = remaining.split('\t').collect();
                if let [field, cell, site, ..] = parts.as_slice() {
                    if *field == path && records.iter().any(|r| r.cell.to_string() == *cell) {
                        *row=format!("BoundControlSlot50\tControl\t{field}\t{cell}\t{site}\tFixed destination verified against the staged worker.");
                    }
                }
            }
            out.report[index]=format!("Supported\tControl\t{path}\tStaged image array. Fixed writers, unused slots, parent, sibling order, seat properties and resumed assignments checked.");
            out.report
                .push(format!("ImageArray50\tControl\t{path}\t{size}\t{empty}"));
            out.report.push(format!("Estimated\tControl.Fade\t{path}\tFade target and time checked. Interpolation approximate."));
            out.defaults.push((path.clone(), *size, empty));
        }
        // A staged parent can retire only its own concrete slot. Keeping
        // array declarations out of the sibling list avoids retiring neighbors.
        let (pending, children) = windows;
        let mut plans = BTreeMap::new();
        let mut slots = HashMap::new();
        let closed: HashSet<_> = out.defaults.iter().map(|d| d.0.as_str()).collect();
        for (_, path, records, _, _) in &admitted {
            if !closed.contains(path.as_str()) {
                continue;
            }
            for r in *records {
                if !pending.contains_key(r.parent) {
                    continue;
                }
                let Some((_, members)) = out.sequences.iter().find(|(p, _)| p == r.parent) else {
                    continue;
                };
                if members.len() < 2
                    || members
                        .iter()
                        .any(|m| m != path && children.get(m).map(String::as_str) != Some(r.parent))
                {
                    continue;
                }
                plans.insert(r.parent, (r.callback, members));
                slots.insert(r.parent, (path, r.cell));
            }
        }
        if plans.is_empty() {
            return Ok(out);
        }
        let requested = plans.iter().collect::<Vec<_>>();
        let mut eligible: Vec<String> =
            serde_json::from_value(self.result("umsImageWindowOwners", &query(json!(requested)))?)
                .map_err(|e| Failure::Query(e.to_string()))?;
        eligible.sort();
        for parent in eligible {
            let Some((path, cell)) = slots.remove(parent.as_str()) else {
                return Err(Failure::Query("Unexpected staged window".into()));
            };
            let concrete = path.replace("[i0]", &format!("[{cell}]"));
            let members = plans[parent.as_str()].1;
            let resolved = members
                .iter()
                .map(|m| {
                    if m == path {
                        concrete.clone()
                    } else {
                        m.clone()
                    }
                })
                .collect::<Vec<_>>();
            let keys =
                Routes::from([(concrete, format!("{}_{cell}", binding_key(path, "Control")))]);
            let controls = resolved.iter().cloned().collect();
            let retired = dialogs::retirement(
                vec![(parent.clone(), resolved)],
                &controls,
                &external,
                &keys,
                false,
            );
            if retired.owners.is_empty() {
                continue;
            }
            let siblings = members
                .iter()
                .filter(|m| *m != path)
                .cloned()
                .collect::<Vec<_>>();
            let row = pending[&parent];
            let entry = out
                .report
                .get_mut(row)
                .filter(|s| s.starts_with(&format!("Partial\tDialog\t{parent}\t")))
                .ok_or_else(|| {
                    Failure::InvalidPlan(format!("Stale image window candidate {parent}"))
                })?;
            *entry=format!("Supported\tDialog\t{parent}\tPrivate window with staged child. Shared image slot, sibling order, visibility and lifetime checked.");
            out.lines.extend(retired.code);
            out.report.extend(retired.notes);
            out.report.push(format!(
                "PrivateWindow49\tDialog\t{parent}\t{}",
                siblings.join(",")
            ));
            out.report
                .push(format!("ImageWindow50\tDialog\t{parent}\t{path}\t{cell}"));
            out.windows.push((parent, siblings));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame() -> Frame {
        (
            7,
            "OnStart".into(),
            vec![("panel".into(), false), ("images[i]".into(), true)],
            vec![1, 3],
            Routes::from([("i".into(), "uwDataint1".into())]),
            vec![(
                3,
                true,
                "DialogControlCreate(panel,c_triggerControlTypeImage)".into(),
                vec![],
                vec![("uwDataint1".into(), "4".into(), Some("2".into()))],
            )],
        )
    }
    #[test]
    fn child_must_follow_its_parent_and_use_the_recorded_index() {
        let parents = Names::from(["panel".into()]);
        let valid = [frame()];
        assert_eq!(candidates(&valid, &parents)["images"][0].cell, 2);
        let mut wrong_slot = frame();
        wrong_slot.4.insert("i".into(), "uwDataint2".into());
        let mut wrong_order = frame();
        wrong_order.2.reverse();
        wrong_order.5[0].0 = 1;
        let mut extra = frame();
        extra.5[0].2.push_str("+make()");
        let mut malformed = frame();
        malformed.2[1].0 = "images[i".into();
        let mut outside = frame();
        outside.5[0].4[0].2 = Some("4".into());
        let invalid = [wrong_slot, wrong_order, extra, malformed, outside];
        assert!(candidates(&invalid, &parents).is_empty());
    }
}
