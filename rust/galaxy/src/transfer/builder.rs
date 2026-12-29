//! Validate child controls as a group. A scalar sibling can only anchor
//! a later child if it received its own restoration plan in the same window.
use super::{
    profiles::{self, Meter},
    projection::{self, Effects},
    registry::layout::declaration,
    Names, Routes,
};
use std::collections::{HashMap, HashSet};

pub mod bind;

type Keys = HashSet<(String, String)>;
const RELATIVE: &str = "DialogControlSetPositionRelative";

#[derive(Default)]
#[cfg_attr(test, derive(Clone))]
pub struct Evidence {
    pub raw: Routes,
    pub projected: Routes,
    pub children: Routes,
    pub effects: HashMap<String, Effects>,
    pub kinds: HashMap<String, Names>,
    pub external: Names,
    pub guarded: Names,
    pub staged: Names,
    pub excluded: Names,
    pub branches: Names,
    pub retained: Keys,
    pub lists: Routes,
    pub delayed: HashMap<String, Vec<String>>,
    pub hosts: HashMap<String, Vec<String>>,
    pub grids: Routes,
    pub built: HashMap<String, (String, String)>,
    pub anchored: Names,
}

#[derive(Default)]
struct Inventory {
    single: Names,
    checked: Keys,
    events: Keys,
    links: HashMap<String, (String, String)>,
}

impl Inventory {
    fn new(report: &[String]) -> Result<Self, String> {
        let mut result = Self {
            events: projection::routes(report, false),
            ..Self::default()
        };
        for line in report {
            let Some((tag, tail)) = line.split_once('\t') else {
                continue;
            };
            match tag {
                "DialogLifetime"
                    if tail.ends_with("Private constructor, 1 children, explicit absence") =>
                {
                    if let Some(("Dialog", field)) = tail.split_once('\t') {
                        result
                            .single
                            .insert(field.split('\t').next().unwrap().into());
                    }
                }
                "ChildChecked49" => {
                    let mut fields = tail.split('\t');
                    if let (Some("Control"), Some(path), Some(handler)) =
                        (fields.next(), fields.next(), fields.nth(1))
                    {
                        result.checked.insert((path.into(), handler.into()));
                    }
                }
                "WindowPreset" => {
                    let parts: Vec<_> = tail.split('\t').collect();
                    let [owner, _, _, pairs] = parts.as_slice() else {
                        return Err(format!("Invalid WindowPreset: {line}"));
                    };
                    for pair in pairs.split(',') {
                        if let Some((child, target)) = pair.split_once('>') {
                            let link = (owner.to_string(), target.to_string());
                            if target.contains('>')
                                || result
                                    .links
                                    .insert(child.to_owned(), link.clone())
                                    .is_some_and(|prior| prior != link)
                            {
                                return Err(format!("Ambiguous preset anchor for {child}"));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(result)
    }
}

#[derive(Default, Debug)]
pub struct Proof {
    pub native: String,
    pub anchor: Option<String>,
    pub sample: u32,
    pub inherited: bool,
    pub checkbox: bool,
    pub archived: bool,
    pub journal: bool,
}

#[derive(Debug)]
pub enum Decision {
    Guarded,
    Mixed,
    Stock(Proof),
}

#[derive(Debug)]
pub struct Edit {
    pub index: usize,
    pub path: String,
    pub parent: String,
    pub projected: bool,
    pub decision: Decision,
}

struct Child<'a> {
    path: &'a str,
    parent: &'a str,
    projected: bool,
    facts: &'a Evidence,
    inventory: &'a Inventory,
}

fn limited(writes: &Names, allowed: &[&str]) -> bool {
    writes.iter().all(|op| allowed.contains(&op.as_str()))
}

impl Child<'_> {
    fn anchor(&self, kind: &str, writes: &Names) -> Option<String> {
        let facts = self.facts;
        if self.projected {
            if kind != "Image"
                || !limited(
                    writes,
                    &[
                        RELATIVE,
                        "DialogControlSetVisible",
                        "DialogControlSetEnabled",
                        "libNtve_gf_SetDialogItemImage",
                        "libNtve_gf_SetDialogItemDesaturated",
                    ],
                )
            {
                return None;
            }
            return facts.grids.get(self.path).cloned();
        }
        let (owner, target) = self.inventory.links.get(self.path)?;
        let hosts = facts.hosts.get(&declaration(self.path))?;
        let (window, codec) = facts.built.get(target)?;
        (owner == self.parent
            && hosts.as_slice() == std::slice::from_ref(target)
            && window == self.parent
            && codec == "Child"
            && !facts.anchored.contains(target))
        .then(|| target.clone())
    }

    fn decide(&self) -> Option<Decision> {
        let (path, parent, facts) = (self.path, self.parent, self.facts);
        if [path, parent].iter().any(|name| {
            facts
                .external
                .contains(name.split(['[', '.']).next().unwrap())
        }) {
            return None;
        }
        let name = declaration(path);
        let fact = facts.effects.get(&name)?;
        let kinds = facts.kinds.get(&name)?;
        let guarded = facts.guarded.contains(path);
        let staged = facts.staged.contains(path);
        let branch = facts.branches.contains(path);
        let excluded = facts.excluded.contains(path);
        if kinds.len() != 1 {
            return (kinds.len() > 1 && self.projected && !guarded && !branch && !excluded)
                .then_some(Decision::Mixed);
        }
        let native = kinds.iter().next()?;
        if self.projected && facts.raw.get(path) != Some(native) {
            return None;
        }
        let kind = native
            .strip_prefix("c_triggerControlType")
            .unwrap_or(native);
        let [maker] = fact.makers.as_slice() else {
            return None;
        };
        if !projection::unresolved(&facts.delayed, path, &fact.escapes).is_empty() {
            return None;
        }
        let checkbox = kind == "CheckBox" && maker == "libNtve_gf_CreateDialogItemCheckBox";
        for handler in &fact.events {
            let key = (path.to_owned(), handler.clone());
            if !self.inventory.events.contains(&key)
                || (checkbox && !self.inventory.checked.contains(&key))
            {
                return None;
            }
        }
        let writes: Names = fact.writes.iter().cloned().collect();
        let alone = self.inventory.single.contains(parent);
        let scalar = !self.projected;
        let meter = |mode: Meter| {
            kind == "ProgressBar"
                && !guarded
                && !staged
                && mode.accepts(
                    &fact.makers,
                    &writes,
                    !fact.events.is_empty(),
                    false,
                    &fact.baseline,
                )
        };
        let archived = scalar
            && meter(Meter::Retained)
            && facts.retained.contains(&(parent.into(), path.into()));
        let split = self.projected && !branch && !path.contains('[') && meter(Meter::Projected);
        let private = scalar
            && kind == "ProgressBar"
            && maker == "DialogControlCreate"
            && fact.events.is_empty()
            && !staged
            && alone
            && writes.contains("DialogControlSetPosition")
            && writes.contains("DialogControlSetSize");
        let journal = scalar && !guarded && !staged && facts.lists.get(path) == Some(native);
        if !(checkbox
            || archived
            || split
            || private
            || journal
            || matches!(kind, "Label" | "Button" | "Image"))
        {
            return None;
        }
        let mut allowed = profiles::covered(kind, &fact.makers, &fact.baseline);
        if archived || journal {
            allowed.extend(writes.iter().cloned());
        }
        // Only a private child may be recreated to discard inherited style.
        // Replacing a sibling would also change drawing order.
        let inherited = scalar
            && alone
            && fact.events.is_empty()
            && staged
            && maker == "libNtve_gf_CreateDialogItemLabel"
            && !writes.is_subset(&allowed)
            && limited(
                &writes,
                &[
                    "libNtve_gf_SetDialogItemText",
                    "libNtve_gf_SetDialogItemStyle",
                    "libNtve_gf_SetDialogItemColor",
                    "DialogControlFadeTransparency",
                ],
            );
        if inherited {
            allowed.extend([
                "libNtve_gf_SetDialogItemStyle".into(),
                "libNtve_gf_SetDialogItemColor".into(),
            ]);
        }
        let anchor = if writes.contains(RELATIVE) {
            allowed.insert(RELATIVE.into());
            Some(self.anchor(kind, &writes)?)
        } else {
            None
        };
        let sample = if self.projected && !guarded && !branch && !staged && !excluded {
            profiles::samples(kind, &fact.makers, &writes, Some(&allowed))
        } else {
            0
        };
        if sample == 0 && !writes.is_subset(&allowed) {
            return None;
        }
        Some(Decision::Stock(Proof {
            native: native.clone(),
            anchor,
            sample,
            inherited,
            checkbox,
            archived,
            journal,
        }))
    }
}

pub fn plan(mut facts: Evidence, report: &[String]) -> Result<Vec<Edit>, String> {
    resolve(&mut facts, report)
}

fn resolve(facts: &mut Evidence, report: &[String]) -> Result<Vec<Edit>, String> {
    let inventory = Inventory::new(report)?;
    let mut order = Vec::new();
    for (index, line) in report.iter().enumerate() {
        if let Some(tail) = line.strip_prefix("Partial\tControl\t") {
            let (path, reason) = tail
                .split_once('\t')
                .ok_or_else(|| format!("Missing child reason at {index}"))?;
            order.push((index, path, reason));
        }
    }
    order.sort_by_key(|(_, path, _)| inventory.links.contains_key(*path));
    let mut edits = Vec::new();
    for (index, path, reason) in order {
        let guarded = facts.guarded.contains(path);
        if guarded && reason.starts_with("Stock decoration with separate window") {
            continue;
        }
        let projected = facts.raw.contains_key(path) && facts.projected.contains_key(path);
        let parent = if projected {
            facts.projected.get(path)
        } else {
            facts
                .children
                .get(path)
                .filter(|_| reason.starts_with("Recreate under "))
        };
        let Some(parent) = parent else {
            if guarded {
                edits.push(Edit {
                    index,
                    path: path.to_owned(),
                    parent: String::new(),
                    projected,
                    decision: Decision::Guarded,
                });
            }
            continue;
        };
        let decision = Child {
            path,
            parent,
            projected,
            facts,
            inventory: &inventory,
        }
        .decide();
        let decision = match decision {
            Some(found) => found,
            None if guarded => Decision::Guarded,
            None => continue,
        };
        if !projected {
            if let Decision::Stock(proof) = &decision {
                facts
                    .built
                    .insert(path.to_owned(), (parent.clone(), "Child".into()));
                if proof.anchor.is_some() {
                    facts.anchored.insert(path.to_owned());
                }
            }
        }
        edits.push(Edit {
            index,
            path: path.to_owned(),
            parent: parent.clone(),
            projected,
            decision,
        });
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn child(facts: &mut Evidence, path: &str, kind: &str) {
        facts.children.insert(path.into(), "window".into());
        facts.kinds.insert(
            path.into(),
            Names::from([format!("c_triggerControlType{kind}")]),
        );
        facts.effects.insert(
            path.into(),
            Effects {
                makers: vec![format!("libNtve_gf_CreateDialogItem{kind}")],
                ..Effects::default()
            },
        );
    }
    #[test]
    fn host_must_be_proven_first_in_same_window() {
        let mut facts = Evidence::default();
        child(&mut facts, "icon", "Image");
        child(&mut facts, "base", "Button");
        facts.hosts.insert("icon".into(), vec!["base".into()]);
        facts
            .effects
            .get_mut("icon")
            .unwrap()
            .writes
            .push(RELATIVE.into());
        let report = [
            "Partial\tControl\ticon\tRecreate under window",
            "Partial\tControl\tbase\tRecreate under window",
            "WindowPreset\twindow\t_\t_\ticon>base",
        ]
        .map(String::from);
        let mut wrong = report.clone();
        wrong[2] = "WindowPreset\tother\t_\t_\ticon>base".into();
        assert_eq!(plan(facts.clone(), &wrong).unwrap().len(), 1);
        let edits = plan(facts.clone(), &report).unwrap();
        assert_eq!(edits.iter().map(|e| e.index).collect::<Vec<_>>(), [1, 0]);
        assert!(
            matches!(&edits[1].decision,Decision::Stock(p) if p.anchor.as_deref()==Some("base"))
        );
        facts
            .effects
            .get_mut("base")
            .unwrap()
            .escapes
            .push("Native".into());
        assert!(plan(facts, &report).unwrap().is_empty());
    }
    #[test]
    fn checkbox_requires_matching_checked_handler() {
        let mut facts = Evidence::default();
        child(&mut facts, "box", "CheckBox");
        facts
            .effects
            .get_mut("box")
            .unwrap()
            .events
            .push("Click".into());
        let mut report = [
            "Partial\tControl\tbox\tRecreate under window",
            "ChildClick49\tControl\tbox\tgt\tClick",
            "ChildChecked49\tControl\tbox\tgt\tOther",
        ]
        .map(String::from);
        assert!(plan(facts.clone(), &report).unwrap().is_empty());
        report[2] = "ChildChecked49\tControl\tbox\tgt\tClick".into();
        assert!(matches!(
            plan(facts, &report).unwrap()[0].decision,
            Decision::Stock(_)
        ));
    }
}
