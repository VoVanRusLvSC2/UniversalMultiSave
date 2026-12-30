//! Recover the published sibling order for editor factories with multiple
//! array destinations. Losing one cell requires repairing the following
//! siblings too, even if those individual handles still exist.
use super::super::Schedule;
use super::{read, strings, Builders, Module};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::transfer::{art, pipeline::Field, registry::layout::declaration};

const MISSING: &str = " Relative drawing order of factory siblings is unverified.";
type Run = (String, Vec<String>, String, usize, usize);

struct Owner<'a> {
    parent: &'a str,
    calls: usize,
    kind: String,
}

struct Group {
    runs: Vec<art::Run>,
    bindings: art::Builders,
    edits: Vec<(usize, String)>,
    notes: Vec<String>,
}

struct Slots<'a> {
    order: Vec<String>,
    fields: HashMap<String, (usize, &'a Field)>,
}

impl<'a> Slots<'a> {
    fn new(schedule: &'a Schedule) -> Result<Self, String> {
        let mut order = Vec::new();
        let mut fields = HashMap::new();
        let mut unique = HashSet::new();
        for &idx in &schedule.prepare {
            let item = schedule
                .fields
                .get(idx)
                .ok_or("Missing branch preparation field")?;
            if !matches!(item.kind.as_str(), "Control" | "Dialog") {
                continue;
            }
            let name = declaration(&item.path);
            // Concrete projections of the same family cannot share a repair.
            if unique.insert(name.clone()) {
                fields.insert(name, (order.len(), item));
            } else {
                fields.remove(&name);
            }
            order.push(item.path.clone());
        }
        Ok(Self { order, fields })
    }
}

impl Builders {
    pub(in super::super) fn bind_branches(
        &mut self,
        module: &Module,
        schedule: &mut Schedule,
    ) -> Result<Vec<String>, String> {
        let live = &module.inventory.dialogs["live"];
        if live["branchRuns"].is_null()
            || module
                .state
                .plan
                .storage
                .roots
                .contains("umsBranchRepair49")
            || module.linking.imports.contains("umsBranchRepair49")
        {
            return Ok(vec![]);
        }
        let runs: Vec<Run> = read(&live["branchRuns"])?;
        if runs.is_empty() {
            return Ok(vec![]);
        }
        self.bind_order(schedule, &strings(&live["report"])?, &runs)
    }

    fn bind_order(
        &mut self,
        schedule: &mut Schedule,
        report: &[String],
        runs: &[Run],
    ) -> Result<Vec<String>, String> {
        let mut owners = BTreeMap::<&str, HashMap<&str, Owner<'_>>>::new();
        let mut displaced = HashSet::new();
        for row in report {
            let parts = row.split('\t').collect::<Vec<_>>();
            match parts.as_slice() {
                ["BranchOwner49", "Control", path, parent, helper, count, maker, _] => {
                    let kind = maker
                        .strip_prefix("libNtve_gf_CreateDialogItem")
                        .ok_or("Invalid branch maker")?;
                    let record = Owner {
                        parent,
                        calls: count.parse().map_err(|_| "Invalid branch count")?,
                        kind: format!("c_triggerControlType{kind}"),
                    };
                    if owners
                        .entry(helper)
                        .or_default()
                        .insert(path, record)
                        .is_some()
                    {
                        return Err(format!("Duplicate branch owner for {path}"));
                    }
                }
                ["Displaced48", "Control", path, ..] => {
                    displaced.insert(*path);
                }
                _ => {}
            }
        }
        let slots = Slots::new(schedule)?;
        let mut groups = Vec::new();
        let mut bindings = art::Builders::new();
        let mut edits = Vec::new();
        let mut notes = Vec::new();
        for (helper, family) in owners {
            let ordered = runs.iter().filter(|r| r.0 == helper).collect::<Vec<_>>();
            let Some(group) = self.group(&family, &ordered, &slots, &displaced) else {
                continue;
            };
            for (p, b) in group.bindings {
                if bindings.insert(p.clone(), b).is_some() {
                    return Err(format!("Overlapping branch families for {p}"));
                }
            }
            groups.push(group.runs);
            notes.extend(group.notes);
            edits.extend(group.edits);
        }

        // Commit the verdicts only when the corresponding code has a unique
        // insertion point before the first prepared member of each family.
        let repairs = art::repairs(&slots.order, &groups, &bindings)?;
        if repairs.len() != groups.len()
            || repairs.keys().any(|k| schedule.branches.contains_key(k))
        {
            return Err("Missing or overlapping branch repair".into());
        }
        schedule.branches.extend(repairs);
        for (index, note) in edits {
            self.notes[index] = note;
        }
        self.notes.extend_from_slice(&notes);
        Ok(notes)
    }

    fn group(
        &self,
        owners: &HashMap<&str, Owner<'_>>,
        ordered: &[&Run],
        slots: &Slots<'_>,
        displaced: &HashSet<&str>,
    ) -> Option<Group> {
        let total = ordered
            .iter()
            .try_fold(0usize, |sum, r| sum.checked_add(r.4))?;
        let parent = owners.values().next()?.parent;
        let (host_index, host) = slots.fields.get(parent)?;
        if host.kind != "Dialog" || host.path != parent || !host.axes.is_empty() || total < 2 {
            return None;
        }
        let mut result = Group {
            runs: vec![],
            bindings: art::Builders::new(),
            edits: vec![],
            notes: vec![],
        };
        let mut callbacks = HashSet::new();
        for &(helper, members, callback, start, count) in ordered {
            let end = start.checked_add(*count)?;
            if *count == 0
                || end > i32::MAX as usize
                || members.len() < 2
                || callback.is_empty()
                || !callbacks.insert(callback)
            {
                return None;
            }
            let mut paths = Vec::new();
            for member in members {
                let (index, field) = slots.fields.get(member)?;
                let [(axis, extent)] = field.axes.as_slice() else {
                    return None;
                };
                let path = &field.path;
                let owner = owners.get(path.as_str())?;
                let (link, control) = self.split.get(path)?;
                let (kind, p, codec) = control.built.as_ref()?;
                if field.kind != "Control"
                    || index <= host_index
                    || axis != "i0"
                    || end > extent.parse::<usize>().ok()?
                    || owner.calls != total
                    || owner.parent != parent
                    || owner.kind != *kind
                    || !link.built
                    || !link.rebuild
                    || link.parent != parent
                    || link.kind.as_ref() != Some(kind)
                    || p != parent
                    || codec != "Raw48"
                    || displaced.contains(path.as_str())
                    || link.displaced
                {
                    return None;
                }
                if result
                    .bindings
                    .insert(path.clone(), (kind.clone(), p.clone()))
                    .is_some()
                {
                    return None;
                }
                let prefix = format!("Partial\tControl\t{path}\tBuilder stock control.");
                let (idx, row) = self
                    .notes
                    .iter()
                    .enumerate()
                    .find(|(_, s)| s.starts_with(&prefix))?;
                let detail = row.strip_prefix("Partial")?.strip_suffix(MISSING)?;
                result.edits.push((
                    idx,
                    format!("Supported{detail} Ordered sibling suffix reconstruction."),
                ));
                paths.push(path.clone());
            }
            result.notes.push(format!(
                "BranchRun49\t{helper}\t{callback}\t{start}\t{count}\t{}",
                paths.join("\t")
            ));
            result.runs.push((*start, *count, paths));
        }
        (owners.len() == result.bindings.len()).then_some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_galaxy::transfer::{owners, registry::packed::owners::branches, surface};
    fn family() -> (Builders, Schedule, Vec<String>, Vec<Run>) {
        let mut b = Builders::default();
        let mut rows = vec![];
        let mut fields = vec![Field {
            kind: "Dialog".into(),
            path: "window".into(),
            axes: vec![],
        }];
        for (name, kind) in [
            ("art", "Image"),
            ("click", "Button"),
            ("secondArt", "Image"),
            ("secondClick", "Button"),
        ] {
            let path = format!("{name}[i0]");
            let native = format!("c_triggerControlType{kind}");
            fields.push(Field {
                kind: "Control".into(),
                path: path.clone(),
                axes: vec![("i0".into(), "6".into())],
            });
            b.split.insert(
                path.clone(),
                (
                    owners::Owner {
                        parent: "window".into(),
                        kind: Some(native.clone()),
                        rebuild: true,
                        built: true,
                        ..Default::default()
                    },
                    surface::Control {
                        built: Some((native.clone(), "window".into(), "Raw48".into())),
                        ..Default::default()
                    },
                ),
            );
            b.notes.push(format!(
                "Partial\tControl\t{path}\tBuilder stock control. Tested.{MISSING}"
            ));
            b.notes.push(format!("BuilderControl49\tControl\t{path}\twindow\t{native}\tRaw48\tDialogControlSetVisible"));
            rows.push(format!("BranchOwner49\tControl\t{path}\twindow\tmake\t5\tlibNtve_gf_CreateDialogItem{kind}\tDialogControlSetVisible"));
        }
        let schedule = Schedule {
            fields,
            common: vec![0, 1, 2, 3, 4],
            prepare: vec![0, 3, 4, 1, 2],
            bounds: Default::default(),
            branches: Default::default(),
            live: Default::default(),
            images: Default::default(),
        };
        let runs = vec![
            (
                "make".into(),
                vec!["click[]".into(), "art[]".into()],
                "Start".into(),
                1,
                3,
            ),
            (
                "make".into(),
                vec!["secondClick[]".into(), "secondArt[]".into()],
                "Next".into(),
                4,
                2,
            ),
        ];
        (b, schedule, rows, runs)
    }

    #[test]
    fn one_interleaved_repair_precedes_the_first_prepared_member() {
        let (mut b, mut schedule, mut rows, runs) = family();
        let notes = b.bind_order(&mut schedule, &rows, &runs).unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(schedule.branches.len(), 1);
        let code = schedule.branches["secondArt[i0]"].join("\n");
        assert!(code.find("click[i0]").unwrap() < code.find("art[i0]").unwrap());
        assert!(code.find("art[i0]").unwrap() < code.find("secondClick[i0]").unwrap());
        assert_eq!(
            b.notes
                .iter()
                .filter(|s| s.starts_with("Supported\t"))
                .count(),
            4
        );
        rows.extend(b.notes);
        let verify = |block: &str| {
            let source = format!("void UMS_AutoPrepareFields() {{ {block} }}");
            let words = ums_galaxy::tokens(&source)
                .map(|t| t.unwrap().text)
                .collect::<Vec<_>>();
            branches::verify(&words, &rows)
        };
        assert!(!verify(&code).unwrap().is_empty());
        assert!(verify(&code.replace("click[i0]", "art[i0]")).is_err());
    }

    #[test]
    fn incomplete_or_conflicting_family_cannot_upgrade_one_sibling() {
        for mutation in 0..9 {
            let (mut b, mut schedule, mut rows, mut runs) = family();
            match mutation {
                0 => {
                    runs.pop();
                }
                1 => runs[0].3 = usize::MAX,
                2 => runs[1].4 = 3,
                3 => runs[0].1[1] = "secondArt[]".into(),
                4 => schedule.fields[2].axes[0].1 = "2".into(),
                5 => rows.push("Displaced48\tControl\tart[i0]\twindow\t1".into()),
                6 => schedule.prepare.swap(0, 1),
                7 => b.notes[0] = "Partial\tControl\tart[i0]\tUnknown writes".into(),
                _ => b.split.get_mut("click[i0]").unwrap().1.built = None,
            }
            let before = b.notes.clone();
            assert!(b
                .bind_order(&mut schedule, &rows, &runs)
                .unwrap()
                .is_empty());
            assert!(schedule.branches.is_empty());
            assert_eq!(b.notes, before);
        }
    }
}
