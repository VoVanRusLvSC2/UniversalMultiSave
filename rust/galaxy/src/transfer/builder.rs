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
    pub active_images: Names,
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
    selections: Keys,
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
                "ChildChecked49" | "ChildSelection69" => {
                    let mut fields = tail.split('\t');
                    if let (Some("Control"), Some(path), Some(handler)) =
                        (fields.next(), fields.next(), fields.nth(1))
                    {
                        let dest = if tag == "ChildChecked49" {
                            &mut result.checked
                        } else {
                            &mut result.selections
                        };
                        dest.insert((path.into(), handler.into()));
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
            if matches!(kind, "Pulldown" | "ListBox") {
                if !self.inventory.selections.contains(&key) {
                    return None;
                }
                continue;
            }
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
        // A shared window can own one native bar per player. Writer
        // classification has proved the seat cursor. The range is sampled
        // per seat instead of assuming an all-player constructor baseline.
        let seat = self.projected
            && !branch
            && !staged
            && !excluded
            && kind == "ProgressBar"
            && path.strip_suffix("[i0]").is_some_and(|p| !p.contains('['))
            && !parent.contains('[')
            && writes.contains("DialogControlSetVisible")
            && Meter::Seat.accepts(
                &fact.makers,
                &writes,
                !fact.events.is_empty(),
                !fact.escapes.is_empty(),
                &fact.baseline,
            );
        let split =
            seat || self.projected && !branch && !path.contains('[') && meter(Meter::Projected);
        let private = scalar
            && kind == "ProgressBar"
            && maker == "DialogControlCreate"
            && fact.events.is_empty()
            && !staged
            && alone
            && writes.contains("DialogControlSetPosition")
            && writes.contains("DialogControlSetSize");
        let journal = scalar && !guarded && !staged && facts.lists.get(path) == Some(native);
        // A live edit box can hold user-entered text different from its
        // initializer. Only direct stock boxes with an explicit initial
        // string and native geometry can use the typed edit readback.
        let edit = scalar
            && !path.contains('[')
            && !guarded
            && !staged
            && !branch
            && !excluded
            && kind == "EditBox"
            && maker == "DialogControlCreate"
            && fact
                .baseline
                .contains("libNtve_gf_SetDialogItemEditorValue")
            && profiles::direct_edit_contract(&writes);
        if !(checkbox
            || edit
            || archived
            || split
            || private
            || journal
            || matches!(kind, "Label" | "Button" | "Image"))
        {
            return None;
        }
        let mut allowed = profiles::covered(kind, &fact.makers, &fact.baseline);
        // Raw stock images use the integer rotation journal. When the
        // checkpoint predates the first write, the stock restore path
        // resets the angle to zero and removes the later bit and payload.
        // The mapped seat check rejects a remaining override, even zero.
        if self.projected
            && !guarded
            && !branch
            && !staged
            && !excluded
            && kind == "Image"
            && maker == "libNtve_gf_CreateDialogItemImage"
            && fact.events.is_empty()
            && fact.escapes.is_empty()
            // A constructor priority is independent of later rotations.
            // Require the all-seat baseline for this exact control.
            && (!writes.contains("libNtve_gf_SetDialogItemRenderPriority")
                || fact.baseline.contains("libNtve_gf_SetDialogItemRenderPriority"))
            && limited(
                &writes,
                &[
                    "DialogControlFadeTransparency",
                    "libNtve_gf_SetDialogItemRotation",
                    "libNtve_gf_SetDialogItemRenderPriority",
                ],
            )
        {
            allowed.insert("libNtve_gf_SetDialogItemRotation".into());
        }
        if archived || journal || edit {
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
        // Active players may differ from the original group at save time.
        // This is a candidate for typed seat checks, never an all-seat baseline.
        let active = scalar
            && !path.contains('[')
            && kind == "Image"
            && maker == "libNtve_gf_CreateDialogItemImage"
            && fact.events.is_empty()
            && facts.active_images.contains(&name)
            && anchor.is_none()
            && limited(
                &writes,
                &[
                    "DialogControlFadeTransparency",
                    "DialogControlSetSize",
                    "libNtve_gf_SetDialogItemDesaturated",
                    "libNtve_gf_SetDialogItemDesaturationColor",
                ],
            );
        let sample = if (self.projected || active) && !guarded && !branch && !staged && !excluded {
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
    fn projected_rotation_can_precede_or_follow_a_checkpoint() {
        let mut f = Evidence::default();
        child(&mut f, "icon", "Image");
        f.projected.insert("icon".into(), "window".into());
        f.raw
            .insert("icon".into(), "c_triggerControlTypeImage".into());
        f.effects.get_mut("icon").unwrap().writes = [
            "DialogControlFadeTransparency",
            "libNtve_gf_SetDialogItemRotation",
        ]
        .map(String::from)
        .to_vec();
        let accepts = |facts| {
            plan(facts,&["Partial\tControl\ticon\tRecreate under window".into()]).unwrap()
            .iter().any(|e| matches!(&e.decision,Decision::Stock(p) if p.native=="c_triggerControlTypeImage"))
        };
        assert!(accepts(f.clone()));
        let priority = "libNtve_gf_SetDialogItemRenderPriority";
        let mut layered = f.clone();
        layered
            .effects
            .get_mut("icon")
            .unwrap()
            .writes
            .push(priority.into());
        assert!(!accepts(layered.clone()));
        layered
            .effects
            .get_mut("icon")
            .unwrap()
            .baseline
            .insert(priority.into());
        assert!(accepts(layered));
        for case in [
            "xml", "child", "custom", "alias", "listener", "branch", "staged", "guarded",
            "external",
        ] {
            let mut bad = f.clone();
            let ops = bad.effects.get_mut("icon").unwrap();
            match case {
                "xml" => ops.makers[0] = "DialogControlCreateFromTemplate".into(),
                "child" => bad.projected.clear(),
                "custom" => ops.writes.push("CustomProperty".into()),
                "alias" => ops.escapes.push("Other".into()),
                "listener" => ops.events.push("Click".into()),
                "branch" => {
                    bad.branches.insert("icon".into());
                }
                "staged" => {
                    bad.staged.insert("icon".into());
                }
                "guarded" => {
                    bad.guarded.insert("icon".into());
                }
                _ => {
                    bad.external.insert("window".into());
                }
            }
            assert!(!accepts(bad), "{case}");
        }
    }

    #[test]
    fn direct_edit_requires_explicit_text_geometry_and_proven_events() {
        let mut f = Evidence::default();
        child(&mut f, "box", "EditBox");
        let ops = f.effects.get_mut("box").unwrap();
        ops.makers = vec!["DialogControlCreate".into()];
        ops.writes = [
            "DialogControlSetSize",
            "DialogControlSetPosition",
            "libNtve_gf_SetDialogItemEditorValue",
        ]
        .map(String::from)
        .to_vec();
        ops.baseline
            .insert("libNtve_gf_SetDialogItemEditorValue".into());
        let accept = |facts| {
            plan(facts,&["Partial\tControl\tbox\tRecreate under window".into()]).unwrap()
            .iter().any(|e|matches!(&e.decision,Decision::Stock(p) if p.native=="c_triggerControlTypeEditBox"))
        };
        assert!(accept(f.clone()));
        for what in ["empty", "size", "custom", "event", "stage", "relative"] {
            let mut bad = f.clone();
            let entry = bad.effects.get_mut("box").unwrap();
            match what {
                "empty" => entry.baseline.clear(),
                "size" => {
                    entry.writes.remove(0);
                }
                "custom" => entry.makers[0] = "DialogControlCreateFromTemplate".into(),
                "event" => entry.events.push("Click".into()),
                "stage" => {
                    bad.staged.insert("box".into());
                }
                _ => entry.writes.push("DialogControlSetPositionRelative".into()),
            }
            assert!(!accept(bad), "{what}");
        }
    }

    #[test]
    fn active_image_is_a_direct_seat_sample_only() {
        let mut facts = Evidence::default();
        child(&mut facts, "bar", "Image");
        let report = ["Partial\tControl\tbar\tRecreate under window".into()];
        facts.effects.get_mut("bar").unwrap().writes = [
            "libNtve_gf_SetDialogItemDesaturationColor",
            "libNtve_gf_SetDialogItemDesaturated",
            "DialogControlSetSize",
            "DialogControlFadeTransparency",
        ]
        .map(String::from)
        .to_vec();
        let sampled = |f: Evidence| {
            plan(f, &report)
                .unwrap()
                .iter()
                .any(|edit| matches!(&edit.decision,Decision::Stock(p) if p.sample==32768))
        };
        assert!(!sampled(facts.clone()));
        facts.active_images.insert("bar".into());
        assert!(sampled(facts.clone()));
        for bad in [
            "staged", "excluded", "branches", "guarded", "alias", "setter", "event", "maker",
        ] {
            let mut other = facts.clone();
            let effect = other.effects.get_mut("bar").unwrap();
            match bad {
                "staged" => {
                    other.staged.insert("bar".into());
                }
                "excluded" => {
                    other.excluded.insert("bar".into());
                }
                "branches" => {
                    other.branches.insert("bar".into());
                }
                "guarded" => {
                    other.guarded.insert("bar".into());
                }
                "alias" => effect.escapes.push("copy".into()),
                "setter" => effect.writes.push("libNtve_gf_SetDialogItemStyle".into()),
                "event" => effect.events.push("Click".into()),
                _ => effect.makers = vec!["DialogControlCreate".into()],
            }
            assert!(!sampled(other), "{bad}");
        }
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
