//! Select non-owning aliases only after their owner has a storage plan.
//! Emit the readback and its evidence together, never a partial promotion.
use super::{volume, Selection};
use crate::{
    keys::binding_key,
    packed::tokens,
    transfer::{art_order::fingerprint, Axes, Names},
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub use crate::transfer::Fields;
pub type Plans = Vec<(String, Selection)>;
pub type Links = BTreeMap<String, String>;
pub type Uses = HashMap<String, Vec<String>>;

pub struct Pages {
    dialogs: BTreeMap<String, usize>,
    candidates: BTreeMap<String, usize>,
}
fn root(path: &str) -> String {
    path.split('[').next().unwrap_or(path).into()
}
pub type PageEdit = (usize, usize, usize, String, Option<String>);

impl Pages {
    pub fn new(rows: &Fields, windows: &Names, reserved: &Names) -> Option<Self> {
        let mut dialogs = BTreeMap::new();
        let mut erased = vec![];
        for (i, (path, kind, _)) in rows.iter().enumerate() {
            if path.contains('.') {
                continue;
            }
            if kind == "Dialog" {
                dialogs.insert(root(path), i);
            } else if kind == "int" && !reserved.contains(path) {
                erased.push((root(path), i));
            }
        }
        if !dialogs
            .values()
            .any(|&i| windows.contains(&rows[i].0) && !rows[i].2.is_empty())
        {
            return None;
        }
        let mut candidates = dialogs.clone();
        candidates.extend(erased);
        Some(Self {
            dialogs,
            candidates,
        })
    }

    pub fn dimensions(&self, rows: &Fields) -> Vec<(String, usize)> {
        self.candidates
            .iter()
            .map(|(name, &i)| (name.clone(), rows[i].2.len()))
            .collect()
    }
    pub fn edits(
        &self,
        rows: &Fields,
        windows: &Names,
        report: &[String],
        links: Links,
        uses: Uses,
    ) -> Vec<PageEdit> {
        let mut edits = vec![];
        for (field, owner, usage) in self.bindings(rows, windows, links, uses) {
            let (path, kind, _) = &rows[field];
            let target = &rows[owner].0;
            let old = if kind == "int" {
                format!("Supported\tint\t{path}\tTyped checkpoint value")
            } else {
                format!("Partial\tDialog\t{path}\tExisting window")
            };
            let mut matching = report.iter().enumerate().filter(|(_, r)| **r == old);
            let Some((index, _)) = matching.next() else {
                continue;
            };
            if matching.next().is_some() {
                continue;
            }
            edits.push((field,owner,index,format!("Partial\tDialog\t{path}\tPage reference into {target}. Slot and presence checked. Requires restored owner."),usage));
        }
        edits
    }

    /// The native planner resolves ownership before a textual report exists.
    pub fn bindings(
        &self,
        rows: &Fields,
        windows: &Names,
        links: Links,
        uses: Uses,
    ) -> Vec<(usize, usize, Option<String>)> {
        let mut edits = vec![];
        for (dest, src) in links {
            let (Some(&field), Some(&owner)) = (self.candidates.get(&dest), self.dialogs.get(&src))
            else {
                continue;
            };
            let (path, kind, _) = &rows[field];
            let (target, _, axes) = &rows[owner];
            if (kind == "int" && !uses.contains_key(&dest))
                || !windows.contains(target)
                || windows.contains(path)
                || axes.is_empty()
                || axes
                    .iter()
                    .any(|(_, size)| !size.bytes().all(|c| c.is_ascii_digit()))
                || volume(axes).is_none()
            {
                continue;
            }
            let usage = uses.get(&dest).map(|values| {
                let names = if values.is_empty() {
                    "-".to_owned()
                } else {
                    values.join(",")
                };
                format!("PageUses50\t{path}\t{target}\t{names}")
            });
            edits.push((field, owner, usage));
        }
        edits
    }
}

pub fn emit(plans: &Plans) -> Result<(Vec<String>, Vec<String>), String> {
    let mut code = vec![];
    let mut report = vec![];
    if plans.is_empty() {
        return Ok((code, report));
    }
    code.push(galaxy!("Selection48").into());
    if plans.iter().any(|(_, p)| p.parent.is_some()) {
        code.push(galaxy!("SelectionOwner48").into());
    }
    let mut checks = BTreeMap::new();
    for (field, plan) in plans {
        if plan.native.is_some() || plan.dialog {
            let helper = plan.target_check()?;
            if checks
                .insert(&plan.target, helper.clone())
                .is_some_and(|prior| prior != helper)
            {
                return Err(format!("Conflicting selection targets for {}", plan.target));
            }
        }
        let tag = if plan.dialog {
            "DialogSelection50"
        } else {
            "SelectionBinding48"
        };
        report.push(format!(
            "{tag}\t{field}\t{}\t{}",
            plan.target,
            plan.parent.as_deref().unwrap_or("-")
        ));
    }
    code.extend(checks.into_values());
    Ok((code, report))
}

#[derive(Default)]
pub struct Evidence {
    pub helpers: Vec<String>,
    pub checks: Vec<String>,
    pub notes: Vec<String>,
    pub edits: Vec<(usize, String)>,
}

impl Evidence {
    pub fn readback(&mut self, field: &str, plan: &Selection, axes: &Axes) -> Result<bool, String> {
        let Some(helper) = plan.readback(field, axes) else {
            return Ok(false);
        };
        let role = plan.role();
        let key = binding_key(field, role);
        let digest = fingerprint(&tokens(&helper)?);
        self.helpers.push(helper);
        self.checks
            .push(galaxy!("SelectionCheck50").trim_end().replace("@key", &key));
        self.notes.push(format!(
            "SelectionReadback50\t{role}\t{field}\t{}\t{digest}",
            plan.target
        ));
        Ok(true)
    }
}

pub fn certify(plans: &Plans, fields: &Fields, report: &[String]) -> Result<Evidence, String> {
    let mut out = Evidence::default();
    let mut dims = HashMap::new();
    for (path, kind, axes) in fields {
        if matches!(kind.as_str(), "Control" | "Dialog") {
            dims.insert(path.as_str(), axes);
        }
    }
    let mut pages = HashSet::new();
    let mut pending = HashMap::new();
    let mut selected = vec![];
    for (index, line) in report.iter().enumerate() {
        let mut parts = line.split('\t');
        match parts.next() {
            Some("PageUses50") => {
                if let (Some(field), Some(target)) = (parts.next(), parts.next()) {
                    pages.insert((field, target));
                }
            }
            Some("Partial") => {
                if let (Some("Control"), Some(field)) = (parts.next(), parts.next()) {
                    pending
                        .entry(field)
                        .and_modify(|v| *v = None)
                        .or_insert(Some(index));
                }
            }
            Some("SelectionUse50") => {
                let [role, field, target, parent]: [&str; 4] = parts
                    .collect::<Vec<_>>()
                    .try_into()
                    .map_err(|_| "Invalid selection evidence")?;
                if role != "Control" {
                    return Err(format!("Invalid selection role for {field}"));
                }
                selected.push((field, target, parent));
            }
            _ => {}
        }
    }
    let mut controls = HashMap::new();
    for (field, plan) in plans {
        if !plan.dialog {
            controls.insert(field.as_str(), plan);
            continue;
        }
        let Some(axes) = dims.get(field.as_str()) else {
            continue;
        };
        if axes
            .iter()
            .any(|(_, size)| !size.bytes().all(|b| b.is_ascii_digit()))
            || !out.readback(field, plan, axes)?
        {
            continue;
        }
        let target = &plan.target;
        let old = format!("Partial\tDialog\t{field}\tPage reference into {target}. ");
        let mut prior = report
            .iter()
            .enumerate()
            .filter(|(_, r)| r.starts_with(&old));
        if let Some((index, _)) = prior.next() {
            if prior.next().is_none() && pages.contains(&(field.as_str(), target.as_str())) {
                out.edits.push((index,format!("Supported\tDialog\t{field}\tPage reference into {target}. Exact vacancy and full slot identity checked after layout. Window properties audited separately.")));
            }
        }
    }
    for (field, target, parent) in selected {
        let error = || format!("Incomplete selection binding for {field}");
        let plan = controls
            .get(field)
            .filter(|p| {
                p.native.is_some() && p.target == target && p.parent.as_deref() == Some(parent)
            })
            .ok_or_else(error)?;
        let index = pending.remove(field).flatten().ok_or_else(error)?;
        if out.readback(field, plan, dims.get(field).ok_or_else(error)?)? {
            out.edits.push((index,format!("Supported\tControl\t{field}\tSelection into {target}. Vacancy, complete peer set, type and dialog checked after refresh.")));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oversized_or_ambiguous_int_pages_are_not_retyped() {
        let mut fields = vec![
            ("page".into(), "int".into(), vec![]),
            (
                "panels[i0]".into(),
                "Dialog".into(),
                vec![("i0".into(), "2".into())],
            ),
        ];
        let windows = Names::from(["panels[i0]".into()]);
        let row = "Supported\tint\tpage\tTyped checkpoint value".to_owned();
        let detect = |fields: &Fields, report: &[String]| {
            Pages::new(fields, &windows, &Names::new()).unwrap().edits(
                fields,
                &windows,
                report,
                Links::from([("page".into(), "panels".into())]),
                Uses::from([("page".into(), vec![])]),
            )
        };
        assert_eq!(detect(&fields, std::slice::from_ref(&row)).len(), 1);
        assert!(detect(&fields, &[row.clone(), row.clone()]).is_empty());
        fields[1].2[0].1 = i32::MAX.to_string();
        assert!(detect(&fields, &[row]).is_empty());
    }
}
