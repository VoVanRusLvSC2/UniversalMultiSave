//! Cross-check packed UI evidence independently of the compiler's live
//! registry. Each approved operation must have exactly one executable call
//! at the right phase and binding key.
use super::coverage::{self, Role};
use crate::{
    keys::binding_key,
    transfer::{owners::grid_key, profiles, Names, Routes},
};
use std::collections::{HashMap, HashSet};

pub mod builders;
pub mod calls;
pub mod claims;
pub mod clicks;
pub mod grids;
pub mod images;
pub mod indexed;
pub mod journals;
pub mod lists;
pub mod owners;
pub mod panels;
pub mod parked;
pub mod private;
pub mod selections;
pub mod selectors;
pub mod shared;
pub mod speed;
pub mod staged;
pub mod stock;
pub mod workers;

pub(super) const PREP: &str = "UMSX_Prepare";
pub(super) const CHECK: &str = "UMS_AutoCheckFields";
pub(super) const SAVE: &str = "UMS_AutoSave";
pub(super) const RESET: &str = "UMS_AutoPrepareFields";

fn key(path: &str, role: &str) -> String {
    format!("\"{}\"", binding_key(path, role))
}
type Targets = HashMap<(&'static str, String), String>;
type Links = HashSet<(String, String)>;

#[derive(Default)]
pub struct Witness {
    windows: Targets,
    empty: Targets,
    hosts: Routes,
    registered: Targets,
    builders: Targets,
    anchors: Targets,
    grids: Targets,
    literal: Routes,
    lists: Routes,
    shared_lists: Routes,
    pub selections: Names,
    pub child_lists: Routes,
    pub check_lists: bool,
    check_direct_edits: bool,
    pub private_only: bool,
}

fn targets(table: &mut Targets, key: &str, restore: String, check: String) -> Result<(), String> {
    if table.insert((PREP, key.into()), restore).is_some() {
        return Err(format!("Duplicate registered key {key}"));
    }
    table.insert((CHECK, key.into()), check);
    Ok(())
}

#[derive(Default)]
struct Index<'a> {
    lines: HashSet<&'a str>,
    groups: HashMap<&'a str, Vec<Vec<&'a str>>>,
}

impl<'a> Index<'a> {
    fn new(rows: &'a [String]) -> Self {
        let mut index = Self::default();
        for row in rows {
            let Some((tag, _)) = row.split_once('\t') else {
                continue;
            };
            match tag {
                "WidgetPreflight"
                | "StockPosition"
                | "LiveControl48"
                | "Supported"
                | "Partial"
                | "BuilderControl49"
                | "RegisteredControl49"
                | "RegisteredWindow49"
                | "FamilyHistory50"
                | "RefreshMeter50"
                | "CursorGuard49"
                | "BranchOwner49"
                | "OwnedPosition"
                | "RegisteredPointer49"
                | "RegisteredChecked49"
                | "RegisteredSelection50"
                | "ChildSelection69"
                | "ListWriters50"
                | "BuilderEvent49"
                | "BuilderCheckbox49"
                | "BuilderAnchor49"
                | "WindowPreset"
                | "ChildPresence48"
                | "ProjectedChild48"
                | "SplitChild48"
                | "SharedList50"
                | "BuilderRows50"
                | "ListLayout50" => {}
                _ => continue,
            }
            index.lines.insert(row);
            index
                .groups
                .entry(tag)
                .or_default()
                .push(row.split('\t').collect());
        }
        index
    }
    fn group(&self, tag: &str) -> impl Iterator<Item = &[&'a str]> {
        self.groups
            .get(tag)
            .into_iter()
            .flatten()
            .map(Vec::as_slice)
    }
    fn claims(&self, tag: &str, role: &str, reason: &str) -> Names {
        self.group(tag)
            .filter(|r| r.get(1) == Some(&role) && r.get(3).is_some_and(|s| s.starts_with(reason)))
            .map(|r| r[2].to_owned())
            .collect()
    }
    fn controls(&self, tag: &str) -> Names {
        self.group(tag)
            .filter(|r| r.len() >= 3 && r[1] == "Control")
            .map(|r| r[2].to_owned())
            .collect()
    }
    fn window_claims(&self, rows: &[String], w: &mut Witness) -> Result<(), String> {
        let mut claimed = self.claims("Supported", "Dialog", "Registered window surface.");
        let mut literals = Names::new();
        for row in self.group("RegisteredWindow49") {
            let [_, role, path, effects] = *row else {
                return Err("Invalid registered window".into());
            };
            let k = key(path, role);
            if role != "Dialog" || effects.is_empty() || !literals.insert(path.into()) {
                return Err(format!("Bad registered dialog {path}"));
            }
            if !self
                .lines
                .contains(format!("WidgetPreflight\tDialog\t{path}\t-").as_str())
            {
                return Err(format!(
                    "Missing registered window factory preflight {path}"
                ));
            }
            claimed.remove(path);
            for phase in [SAVE, RESET] {
                w.empty.insert((phase, k.clone()), path.into());
            }
            targets(
                &mut w.windows,
                &k,
                format!("k,{path},false"),
                "k,0,true".into(),
            )?;
        }
        w.hosts = coverage::relative_checks(rows, &literals)?;
        if !claimed.is_subset(&coverage::families(rows, &literals, Role::Dialog)) {
            return Err("Missing registered dialog evidence".into());
        }
        Ok(())
    }
    fn controls_and_lists(
        &self,
        rows: &[String],
        w: &mut Witness,
        writers: &Names,
    ) -> Result<(), String> {
        let positioned = self.controls("OwnedPosition");
        let mut links = HashMap::new();
        for row in self.group("WidgetPreflight") {
            if row.len() < 4 {
                return Err("Invalid widget preflight".into());
            }
            if let Some(old) = links.insert(row[2], row[3]) {
                if old != row[3] {
                    return Err(format!("Conflicting widget preflight {}", row[2]));
                }
            }
        }
        let mut pointer = HashMap::new();
        for row in self.group("RegisteredPointer49") {
            if let [_, "Control", name, ..] = *row {
                *pointer.entry(name).or_insert(0usize) += 1;
            }
        }
        let checked = self.controls("RegisteredChecked49");
        let mut supported = self.claims("Supported", "Control", "Registered stock control.");
        let mut selections = self.controls("RegisteredSelection50");
        if !selections.is_disjoint(writers) {
            return Err("Ambiguous list binding".into());
        }
        let mut coverage = Names::new();
        for row in self.group("RegisteredControl49") {
            let [_, role, child, parent, native, effects] = *row else {
                return Err("Invalid registered control".into());
            };
            let kind = native.strip_prefix("c_triggerControlType").unwrap_or("");
            let count = pointer.get(child).copied().unwrap_or_default();
            if effects.starts_with("pointer:") != (count > 0)
                || (count > 0
                    && (!matches!(kind, "Button" | "EditBox")
                        || !effects.starts_with(&format!("pointer:{count}:"))))
            {
                return Err(format!("Missing or mismatched pointer route for {child}"));
            }
            if (kind == "CheckBox") != checked.contains(child) {
                return Err(format!(
                    "Missing or mismatched registered check route for {child}"
                ));
            }
            let list = matches!(kind, "Pulldown" | "ListBox");
            if list != (selections.remove(child) || writers.contains(child)) {
                return Err("Missing or mismatched registered list route".into());
            }
            if role != "Control"
                || effects.is_empty()
                || !positioned.contains(child)
                || links.get(child) != Some(&parent)
                || links.get(parent) != Some(&"-")
                || !matches!(
                    kind,
                    "Label" | "Image" | "Button" | "CheckBox" | "EditBox" | "ListBox" | "Pulldown"
                )
            {
                return Err(format!("Incomplete registered factory for {child}"));
            }
            if !coverage.insert(child.to_owned()) {
                return Err(format!("Duplicate registered factory for {child}"));
            }
            supported.remove(child);
            let k = key(child, role);
            if list {
                w.selections.insert(child.into());
                w.lists.insert(k.clone(), format!("k,{child},{native}"));
            }
            targets(
                &mut w.registered,
                &k,
                format!("k,{child},{parent},{native},false"),
                format!("k,0,0,{native},true"),
            )?;
        }
        if !selections.is_empty() {
            return Err("Missing or mismatched registered list route".into());
        }
        if !supported.is_subset(&coverage::families(rows, &coverage, Role::Control)) {
            return Err("Missing registered control evidence".into());
        }
        Ok(())
    }
    fn meters(&self) -> Result<Names, String> {
        let mut meters = Names::new();
        for row in self.group("RefreshMeter50") {
            let [_, "Control", name, parent] = *row else {
                return Err("Invalid retained meter record".into());
            };
            let mut matching = self
                .group("BuilderControl49")
                .filter(|r| r.get(2..4) == Some(&[name, parent]));
            let Some([_, _, _, _, "c_triggerControlTypeProgressBar", "Child", actions]) =
                matching.next()
            else {
                return Err(format!("Incomplete meter initialization {name}"));
            };
            let writes = actions.split(',').map(String::from).collect();
            if !meters.insert(name.into())
                || matching.next().is_some()
                || !profiles::Meter::Retained.accepts(
                    &["DialogControlCreate".into()],
                    &writes,
                    false,
                    false,
                    &writes,
                )
            {
                return Err(format!("Unverified retained meter {name}"));
            }
            let mut history = self
                .group("FamilyHistory50")
                .filter(|r| r.get(1..3) == Some(&["Dialog", parent]));
            let verdict = if let Some(row) = history.next() {
                if history.next().is_some()
                    || !row.get(3).is_some_and(|s| s.split(',').any(|v| v == name))
                {
                    return Err(format!("Orphaned retained meter {name}"));
                }
                format!("Supported\tControl\t{name}\tRetained progress range.")
            } else {
                format!("Partial\tControl\t{name}\tMeter properties checked. Generation history pending.")
            };
            let status = verdict.split('\t').next().unwrap();
            if self
                .group(status)
                .filter(|r| r.get(2) == Some(&name) && r.join("\t").starts_with(&verdict))
                .count()
                != 1
            {
                return Err(format!("Incorrect meter coverage {name}"));
            }
        }
        Ok(meters)
    }

    fn builders(
        &self,
        mixed: &Names,
        routes: &Links,
        writers: &Names,
        w: &mut Witness,
    ) -> Result<(), String> {
        let meters = self.meters()?;
        let mut supported = self.claims("Supported", "Control", "Builder stock control.");
        supported.extend(meters.iter().cloned());
        let mut cursor = self
            .group("CursorGuard49")
            .filter_map(|r| r.get(2).copied())
            .collect::<HashSet<_>>();
        let mut branches = HashMap::new();
        for row in self.group("BranchOwner49") {
            let [_, "Control", child, parent, helper, calls, maker, effects] = *row else {
                return Err("Invalid branch factory".into());
            };
            let kind = maker
                .strip_prefix("libNtve_gf_CreateDialogItem")
                .unwrap_or("");
            if helper.is_empty()
                || calls.parse::<usize>().unwrap_or_default() < 2
                || !matches!(kind, "Button" | "Image")
                || !matches!(
                    effects,
                    "DialogControlSetVisible" | "DialogControlSetEnabled,DialogControlSetVisible"
                )
                || branches
                    .insert(
                        child,
                        (parent, format!("c_triggerControlType{kind}"), effects),
                    )
                    .is_some()
            {
                return Err(format!("Invalid branch factory for {child}"));
            }
            cursor.insert(child);
        }
        supported.extend(
            self.claims("Partial", "Control", "Builder stock control.")
                .into_iter()
                .filter(|s| cursor.contains(s.as_str())),
        );
        let mut events = HashSet::new();
        let mut selections = HashSet::new();
        for row in self.group("ChildSelection69") {
            let [_, "Control", child, _, callback, target, _] = *row else {
                return Err("Invalid list subscription".into());
            };
            if target != child || child.contains('[') || !selections.insert((child, callback)) {
                return Err(format!("Invalid list subscription for {child}"));
            }
        }
        let mut list_events = HashSet::new();
        for row in self.group("BuilderEvent49") {
            let [_, "Control", child, callback] = *row else {
                return Err("Invalid builder listener".into());
            };
            let selection = selections.contains(&(child, callback));
            if !supported.contains(child)
                || (!selection && !routes.contains(&(child.into(), callback.into())))
            {
                return Err(format!("Unverified builder listener {child} in {callback}"));
            }
            if selection {
                list_events.insert(child);
            } else {
                events.insert(child);
            }
        }
        let checkboxes = self
            .group("BuilderCheckbox49")
            .filter_map(|r| match *r {
                [_, "Control", name, .., "libNtve_gf_CreateDialogItemCheckBox"] => Some(name),
                _ => None,
            })
            .collect::<HashSet<_>>();
        let mut siblings = HashMap::new();
        for row in self.group("BuilderAnchor49") {
            let [_, "Control", child, target] = *row else {
                return Err("Invalid sibling claim".into());
            };
            if siblings.insert(child, target).is_some() {
                return Err("Invalid sibling claim".into());
            }
        }
        let mut presets = HashSet::new();
        for row in self.group("WindowPreset") {
            let [_, parent, _, _, pairs] = *row else {
                return Err("Invalid window preset".into());
            };
            presets.extend(pairs.split(',').map(|pair| (parent, pair)));
        }
        let mut claims = HashMap::new();
        for tag in ["ChildPresence48", "ProjectedChild48", "SplitChild48"] {
            for row in self.group(tag) {
                if row.get(1) != Some(&"Control") {
                    continue;
                }
                let [_, _, field, owner] = *row else {
                    return Err("Invalid parent route".into());
                };
                if claims.insert(field, (tag, owner)).is_some() {
                    return Err(format!("Duplicate parent route for {field}"));
                }
            }
        }
        let roots = self
            .group("BuilderControl49")
            .filter_map(|r| match *r {
                [_, _, child, parent, _, "Child", effects]
                    if !effects
                        .split(',')
                        .any(|s| s == "DialogControlSetPositionRelative") =>
                {
                    Some((child, parent))
                }
                _ => None,
            })
            .collect::<HashSet<_>>();
        for row in self.group("BuilderControl49") {
            let [_, "Control", child, parent, native, codec, effects] = *row else {
                return Err("Invalid builder row".into());
            };
            let kind = native.strip_prefix("c_triggerControlType").unwrap_or("");
            let projected = codec == "Raw48";
            let Some(&(route, owner)) = claims.get(child) else {
                return Err(format!("Missing parent route for {child}"));
            };
            if let Some((origin, stock, actions)) = branches.get(child) {
                if route != "SplitChild48"
                    || !projected
                    || *origin != parent
                    || stock != native
                    || *actions != effects
                {
                    return Err(format!("Branch factory mismatch for {child}"));
                }
            }
            let writes = effects.split(',').map(String::from).collect::<Names>();
            if list_events.contains(child) && !matches!(kind, "Pulldown" | "ListBox") {
                return Err(format!("Selection handler attached to non-list {child}"));
            }
            if kind == "EditBox" {
                if codec != "Child"
                    || child.contains('[')
                    || effects.split(',').count() != 3
                    || !profiles::direct_edit_contract(&writes)
                {
                    return Err(format!("Unverified direct edit input for {child}"));
                }
                w.check_direct_edits = true;
            }
            if matches!(kind, "ListBox" | "Pulldown") {
                if codec != "Child"
                    || child.contains('[')
                    || events.contains(child)
                    || (list_events.contains(child) && writers.contains(child))
                    || !profiles::list_contract(&writes, writers.contains(child))
                {
                    return Err(format!("Unverified stock list properties for {child}"));
                }
                w.child_lists.insert(child.into(), native.into());
            }
            if kind == "ProgressBar" && !meters.contains(child) {
                let maker = ["DialogControlCreate".into()];
                let allowed = profiles::covered(
                    kind,
                    &maker,
                    &Names::from(["libNtve_gf_SetDialogItemFillColor".into()]),
                );
                if projected {
                    let seat = child.strip_suffix("[i0]").is_some_and(|p| !p.contains('['))
                        && !parent.contains('[')
                        && writes.contains("DialogControlSetVisible");
                    if child.contains('[') && !seat
                        || events.contains(child)
                        || !profiles::SETUP.is_subset(&writes)
                        || !writes.is_subset(&profiles::ALLOWED)
                    {
                        return Err(format!(
                            "Unverified projected progress properties for {child}"
                        ));
                    }
                } else if codec != "Child"
                    || !writes.contains("DialogControlSetPosition")
                    || !writes.contains("DialogControlSetSize")
                    || !writes.is_subset(&allowed)
                {
                    return Err(format!("Unverified progress properties for {child}"));
                }
            }
            if !matches!(codec, "Child" | "Raw48")
                || effects.is_empty()
                || !supported.remove(child)
                || owner != parent
                || projected == (route == "ChildPresence48")
                || !self
                    .lines
                    .contains(format!("StockPosition\tControl\t{child}").as_str())
                || checkboxes.contains(child) != (kind == "CheckBox")
                || (!mixed.contains(child)
                    && !matches!(
                        kind,
                        "Label"
                            | "Image"
                            | "Button"
                            | "CheckBox"
                            | "ProgressBar"
                            | "EditBox"
                            | "ListBox"
                            | "Pulldown"
                    ))
            {
                return Err(format!("Incomplete parent builder for {child}"));
            }
            let k = key(child, "Control");
            if writes.contains("DialogControlSetPositionRelative") {
                let target = siblings
                    .remove(child)
                    .ok_or_else(|| format!("Missing sibling for {child}"))?;
                if projected {
                    if target.is_empty() || target==child || !matches!(claims.get(target),Some(("SplitChild48"|"ProjectedChild48",host)) if *host==parent) ||
                       kind!="Image" || target.matches('[').count()!=child.matches('[').count() ||
                       !self.lines.contains(format!("LiveControl48\tControl\t{target}\t{parent}\tc_triggerControlTypeButton").as_str()){
                        return Err(format!("Unverified grid sibling for {child}"))
                    }
                    let grid = grid_key(target)?;
                    targets(
                        &mut w.grids,
                        &k,
                        format!("k,{grid},{target},false"),
                        format!("k,{grid},0,true"),
                    )?;
                } else {
                    if !roots.contains(&(target, parent))
                        || !presets.contains(&(parent, &format!("{child}>{target}")))
                    {
                        return Err(format!("Unverified builder sibling for {child}"));
                    }
                    let stamp = key(target, "Control");
                    targets(
                        &mut w.anchors,
                        &k,
                        format!("k,{stamp},{target},false"),
                        format!("{k},{stamp},0,true"),
                    )?;
                }
            }
            let restore = format!("k,{child},{parent},{native},false,{projected}");
            if projected {
                targets(
                    &mut w.builders,
                    &k,
                    restore,
                    format!("k,0,0,{native},true,true"),
                )?;
            } else if w.builders.insert((PREP, k.clone()), restore).is_some()
                || w.literal
                    .insert(k.clone(), format!("{k},0,0,{native},true,false"))
                    .is_some()
            {
                return Err(format!("Duplicate parent builder for {child}"));
            }
        }
        if !supported.is_empty() || !siblings.is_empty() {
            return Err("Missing parent builder evidence".into());
        }
        Ok(())
    }
}

impl Witness {
    pub fn from_rows(rows: &[String], mixed: &Names, routes: &Links) -> Result<Self, String> {
        let index = Index::new(rows);
        let mut witness = Self::default();
        coverage::verify_sequences(rows)?;
        index.window_claims(rows, &mut witness)?;
        let writers = index.controls("ListWriters50");
        index.builders(mixed, routes, &writers, &mut witness)?;
        index.controls_and_lists(rows, &mut witness, &writers)?;
        witness.private_only = witness.windows.is_empty()
            && witness.registered.is_empty()
            && witness.builders.is_empty();
        for row in index.group("SharedList50") {
            let [_, _, path, _, kind, _] = *row else {
                return Err("Invalid shared list".into());
            };
            let k = key(path, "Control");
            if witness.lists.contains_key(&k)
                || witness
                    .shared_lists
                    .insert(k, format!("k,p,{kind}"))
                    .is_some()
            {
                return Err(format!("Duplicate list capture {path}"));
            }
        }
        for (path, kind) in &witness.child_lists {
            let k = key(path, "Control");
            if witness.lists.contains_key(&k)
                || witness
                    .shared_lists
                    .insert(k, format!("k,{path},{kind}"))
                    .is_some()
            {
                return Err(format!("Duplicate list capture {path}"));
            }
        }
        witness.check_lists = !witness.selections.is_empty()
            || !witness.child_lists.is_empty()
            || !writers.is_empty()
            || index.groups.contains_key("BuilderRows50")
            || index.groups.contains_key("ListLayout50");
        Ok(witness)
    }
}
