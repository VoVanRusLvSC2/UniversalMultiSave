//! Callback evidence is scoped to an include. Resolve it only after the
//! final trigger names and concrete or projected cell paths are known.
use super::layout::declaration;
use crate::transfer::{Names, Routes};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
type Counts = HashMap<String, usize>;
type Comparisons = BTreeMap<(String, String, &'static str), usize>;

pub fn signature(events: &[String]) -> Option<String> {
    let mut keys = events.to_vec();
    keys.sort();
    keys.dedup();
    (!keys.is_empty()
        && keys.len() == events.len()
        && keys
            .iter()
            .all(|s| matches!(s.as_str(), "Click" | "MouseEnter" | "MouseExit")))
    .then(|| keys.join("+"))
}

/// A concrete control ID in any subscription on the same trigger becomes
/// stale on rebuild. Only an exhaustive wildcard set can be retained.
pub fn wildcards(totals: Vec<(String, usize)>, listeners: Vec<(String, String)>) -> Routes {
    let mut counts = HashMap::new();
    for (name, count) in totals {
        counts.entry(name).and_modify(|n| *n = 0).or_insert(count);
    }
    let mut groups = HashMap::<String, Vec<String>>::new();
    for (who, event) in listeners {
        groups.entry(who).or_default().push(event);
    }
    groups
        .into_iter()
        .filter_map(|(who, events)| {
            if counts.get(&who) != Some(&events.len()) {
                return None;
            }
            Some((who, signature(&events)?))
        })
        .collect()
}

/// Retain the selector order. Two distinct ordinals may map to different
/// engine players on load, so a set comparison cannot prove equivalence.
pub(crate) fn active_binding(event: &str) -> Option<String> {
    let parts = event.strip_prefix("Click@")?.split(',');
    let mut seen = std::collections::BTreeSet::new();
    let mut selectors = vec![];
    for value in parts {
        let n = value.parse::<i32>().ok()?;
        if n <= 0 || n.to_string() != value || !seen.insert(n) {
            return None;
        }
        selectors.push(format!(
            "TriggerAddEventDialogControl,PlayerGroupActive(),{n}"
        ));
    }
    Some(selectors.join(";"))
}

pub fn registered_wildcards(
    totals: Vec<(String, usize)>,
    listeners: Vec<(String, String)>,
) -> Routes {
    let mut tagged: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    let mut listeners_per_owner = Counts::new();
    for (owner, event) in &listeners {
        *listeners_per_owner.entry(owner.clone()).or_default() += 1;
        let Some((pos, value)) = event
            .strip_prefix("ActiveClick:")
            .and_then(|v| v.split_once(':'))
        else {
            continue;
        };
        if let Ok(pos) = pos.parse::<usize>() {
            if !value.contains(',') {
                tagged
                    .entry(owner.clone())
                    .or_default()
                    .push((pos, value.into()));
            }
        }
    }
    let mut result = wildcards(totals.clone(), listeners);
    for (owner, mut entries) in tagged {
        let mut counts = totals.iter().filter(|(who, _)| who == &owner);
        if listeners_per_owner[&owner] != entries.len()
            || counts.next().map(|(_, n)| *n) != Some(entries.len())
            || counts.next().is_some()
        {
            continue;
        }
        entries.sort();
        if entries.windows(2).any(|p| p[0].0 == p[1].0) {
            continue;
        }
        let seats = entries
            .into_iter()
            .map(|(_, value)| value)
            .collect::<Vec<_>>()
            .join(",");
        let event = format!("Click@{seats}");
        if active_binding(&event).is_some() {
            result.insert(owner, event);
        }
    }
    result
}

#[derive(Default)]
pub struct Events {
    pub pointers: Arc<Routes>,
    pub checks: Arc<Counts>,
    pub selections: Arc<Counts>,
    pub scalar: Vec<(String, String, String)>,
    pub indexed: Vec<(String, String)>,
    pub reverse: Vec<(String, String)>,
}

/// The journal and row payloads are already serialized in the UMS report
/// format. Retain the localized text and its exact escaping.
#[derive(Clone, Default)]
pub struct Rows {
    pub labels: String,
    pub selected: i32,
    pub publication: usize,
    pub layout: Option<String>,
    pub writers: Option<String>,
}

#[derive(Clone)]
pub enum Binding {
    Pointer(Comparisons, Arc<Routes>),
    Checked(BTreeMap<(String, String), usize>, Arc<Counts>),
    List(BTreeMap<String, usize>, Arc<Counts>, Rows),
}

fn target_allowed(path: &str, dynamic: bool) -> bool {
    let (base, index) = if let Some((head, tail)) = path.split_once('[') {
        let Some(slot) = tail.strip_suffix(']') else {
            return false;
        };
        (head, Some(slot))
    } else {
        (path, None)
    };
    let word = |c: char| c.is_alphanumeric() || c == '_';
    !base.is_empty()
        && base.chars().all(|c| word(c) || c == '.')
        && index.is_none_or(|slot| {
            !slot.is_empty()
                && (slot.bytes().all(|b| b.is_ascii_digit())
                    || dynamic
                        && (slot.as_bytes()[0].is_ascii_alphabetic() || slot.starts_with('_'))
                        && slot.chars().all(word))
        })
}

impl Events {
    /// Projected stock buttons share the same ordered startup selectors
    /// and mapped-player snapshot as registered buttons.
    pub fn projected_active(
        &self,
        path: &str,
        callbacks: &Names,
        owners: &Owners,
    ) -> Option<Vec<String>> {
        let binding = self.pointer(&declaration(path), callbacks)?;
        let rows = binding.resolve(path, owners, true, "Button")?;
        if rows.is_empty()
            || !rows
                .iter()
                .all(|row| row.starts_with("RegisteredPointer49\t") && row.contains("\tClick@"))
        {
            return None;
        }
        Some(
            rows.into_iter()
                .map(|r| r.replacen("RegisteredPointer49\t", "ProjectedPointer49\t", 1))
                .collect(),
        )
    }

    fn pointer(&self, name: &str, callbacks: &Names) -> Option<Binding> {
        let mut tests = Comparisons::new();
        if !name.contains('[') {
            for (f, target, slot) in &self.scalar {
                if callbacks.contains(f) && target == name && slot.is_empty() {
                    *tests
                        .entry((f.clone(), target.clone(), "Forward"))
                        .or_default() += 1;
                }
            }
        }
        for (pairs, direction) in [(&self.indexed, "Forward"), (&self.reverse, "Reverse")] {
            for (f, target) in pairs {
                if callbacks.contains(f) && declaration(target) == name {
                    if !target_allowed(target, true) {
                        return None;
                    }
                    *tests
                        .entry((f.clone(), target.clone(), direction))
                        .or_default() += 1;
                }
            }
        }
        if self.pointers.is_empty()
            || tests.keys().map(|(f, _, _)| f.clone()).collect::<Names>() != *callbacks
        {
            return None;
        }
        Some(Binding::Pointer(tests, self.pointers.clone()))
    }
    fn checked(&self, name: &str, callbacks: &Names) -> Option<Binding> {
        if self.checks.is_empty()
            || callbacks.is_empty()
            || !name.ends_with("[]")
            || name.matches('[').count() != 1
        {
            return None;
        }
        let mut tests = BTreeMap::new();
        for (f, target) in &self.indexed {
            if callbacks.contains(f) && declaration(target) == name {
                *tests.entry((f.clone(), target.clone())).or_default() += 1;
            }
        }
        if tests.keys().map(|(f, _)| f.clone()).collect::<Names>() != *callbacks {
            return None;
        }
        Some(Binding::Checked(tests, self.checks.clone()))
    }
    fn list(&self, name: &str, callbacks: &Names, rows: &Rows) -> Option<Binding> {
        if callbacks.is_empty() != (rows.labels == "[]")
            || (!callbacks.is_empty() && self.selections.is_empty())
        {
            return None;
        }
        let mut tests = BTreeMap::new();
        for f in callbacks {
            let count = self
                .scalar
                .iter()
                .filter(|(who, target, slot)| who == f && target == name && slot.is_empty())
                .count();
            if count == 0 {
                return None;
            }
            tests.insert(f.clone(), count);
        }
        Some(Binding::List(tests, self.selections.clone(), rows.clone()))
    }
}

/// Reverse index keeps ambiguous callbacks separate from missing ones.
#[derive(Default)]
pub struct Owners(Routes, Routes);
impl Owners {
    pub fn from_triggers(triggers: &Routes) -> Self {
        let mut unique = Routes::new();
        for (id, callback) in triggers {
            unique
                .entry(callback.clone())
                .and_modify(|id| id.clear())
                .or_insert_with(|| id.clone());
        }
        Self(unique, Routes::new())
    }
    pub fn with_player_bindings<'a>(mut self, notes: impl IntoIterator<Item = &'a str>) -> Self {
        for row in notes {
            let Some(data) = row.strip_prefix("PlayerBinding\t") else {
                continue;
            };
            let fields = data.split('\t').collect::<Vec<_>>();
            if let [owner, callback, selectors] = fields.as_slice() {
                if self.owner(callback) == Some(*owner) {
                    self.1
                        .entry((*owner).into())
                        .and_modify(|s| s.clear())
                        .or_insert_with(|| (*selectors).into());
                }
            }
        }
        self
    }
    pub(crate) fn owner(&self, f: &str) -> Option<&str> {
        self.0.get(f).map(String::as_str).filter(|s| !s.is_empty())
    }
    pub(crate) fn listener(&self, f: &str, counts: &Counts) -> Option<&str> {
        let name = self.owner(f)?;
        (counts.get(name) == Some(&1)).then_some(name)
    }
}

impl Binding {
    pub fn journaled(&self) -> bool {
        matches!(self,Self::List(_,_,rows) if rows.writers.is_some())
    }

    /// Buffer the entire proof before committing it to the report. A bad
    /// second callback must not leave a valid-looking first route behind.
    pub fn resolve(
        &self,
        path: &str,
        owners: &Owners,
        projected: bool,
        kind: &str,
    ) -> Option<Vec<String>> {
        let mut output = vec![];
        match self {
            Self::Pointer(tests, listeners) => {
                let mut simple = kind == "Button" && !path.contains('[');
                let mut routes = vec![];
                for ((f, target, direction), count) in tests {
                    if projected {
                        if declaration(path) != declaration(target) {
                            return None;
                        }
                    } else if !target_allowed(target, false) {
                        return None;
                    } else if path != target {
                        continue;
                    }
                    let id = owners.owner(f)?;
                    let event = listeners.get(id)?;
                    if event.starts_with("Click@")
                        && (kind != "Button" || owners.1.get(id)? != &active_binding(event)?)
                    {
                        return None;
                    }
                    simple &= event == "Click" && *direction == "Forward";
                    routes.push((
                        format!("Control\t{path}\t{id}\t{f}\t{target}\t{count}"),
                        event,
                        direction,
                    ));
                }
                if routes.is_empty() {
                    return None;
                }
                for (line, event, direction) in routes {
                    output.push(if simple {
                        format!("RegisteredClick49\t{line}")
                    } else {
                        format!("RegisteredPointer49\t{line}\t{event}\t{direction}")
                    });
                }
            }
            Self::Checked(tests, counts) => {
                for ((f, target), count) in tests {
                    let id = owners.listener(f, counts)?;
                    output.push(format!(
                        "RegisteredChecked49\tControl\t{path}\t{id}\t{f}\t{target}\t{count}"
                    ));
                }
            }
            Self::List(tests, counts, rows) => {
                for (label, data) in [
                    ("ListLayout50", &rows.layout),
                    ("ListWriters50", &rows.writers),
                ] {
                    if let Some(data) = data {
                        output.push(format!("{label}\tControl\t{path}\t{data}"));
                    }
                }
                let pos = if rows.publication == 0 {
                    String::new()
                } else {
                    format!("\t{}", rows.publication)
                };
                output.push(format!(
                    "RegisteredRows50\tControl\t{path}\t{}\t{}{pos}",
                    rows.selected, rows.labels
                ));
                for (f, count) in tests {
                    let id = owners.listener(f, counts)?;
                    output.push(format!(
                        "RegisteredSelection50\tControl\t{path}\t{id}\t{f}\t{path}\t{count}"
                    ));
                }
            }
        }
        Some(output)
    }
}

pub struct Summary {
    pub name: String,
    pub makers: Vec<String>,
    pub writes: Vec<String>,
    pub callbacks: Names,
    pub escaped: bool,
    pub baseline: Vec<String>,
}

pub type Origin = (String, Vec<String>, Vec<String>);
pub struct Claim {
    pub name: String,
    pub origin: Origin,
    pub binding: Option<Binding>,
}

impl Claim {
    pub fn private_worker(&self) -> bool {
        let (native, changes, baseline) = &self.origin;
        let kind = native
            .strip_prefix("c_triggerControlType")
            .unwrap_or(native);
        let writes = changes.iter().cloned().collect::<Names>();
        self.binding.is_none()
            && writes.is_subset(&crate::transfer::profiles::registered(
                kind,
                &writes,
                &baseline.iter().cloned().collect(),
            ))
    }
}

impl super::Registry {
    pub fn claims(
        &self,
        effects: Vec<Summary>,
        events: &Events,
        lists: &HashMap<String, Rows>,
        outside: &str,
        occupied: Option<&Names>,
    ) -> Vec<Claim> {
        effects
            .into_iter()
            .filter_map(|row| {
                let Summary {
                    name,
                    makers,
                    writes,
                    callbacks,
                    escaped,
                    baseline,
                } = row;
                let root = name.split(['[', '.']).next()?;
                let entry = self.controls.get(&name)?;
                if root.is_empty()
                    || outside.contains(root)
                    || escaped
                    || makers.len() != 1
                    || !entry.gap(false).is_empty()
                {
                    return None;
                }
                let native = entry.kinds().into_iter().next()?;
                let kind = native
                    .strip_prefix("c_triggerControlType")
                    .unwrap_or(&native);
                let stock = makers[0] == format!("libNtve_gf_CreateDialogItem{kind}");
                let raw = makers[0] == "DialogControlCreate" && !name.contains('[');
                let binding = match kind {
                    "ListBox" | "Pulldown" if raw && entry.sites.len() == 1 => {
                        Some(events.list(&name, &callbacks, lists.get(&name)?)?)
                    }
                    "EditBox"
                        if raw
                            && baseline
                                .iter()
                                .any(|b| b == "libNtve_gf_SetDialogItemEditorValue") =>
                    {
                        if callbacks.is_empty() {
                            None
                        } else {
                            Some(events.pointer(&name, &callbacks)?)
                        }
                    }
                    "Button" if stock && !callbacks.is_empty() => {
                        Some(events.pointer(&name, &callbacks)?)
                    }
                    "CheckBox" if stock => Some(events.checked(&name, &callbacks)?),
                    "Button" | "Label" | "Image" if stock && callbacks.is_empty() => None,
                    _ => return None,
                };
                if binding.is_some() && occupied?.contains(&name) {
                    return None;
                }
                Some(Claim {
                    name,
                    origin: (native, writes, baseline),
                    binding,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinal_click_requires_all_subscriptions_and_exact_startup_order() {
        let total = vec![("t".into(), 2)];
        let event = |pos, seat| ("t".into(), format!("ActiveClick:{pos}:{seat}"));
        let proof = |a, b| registered_wildcards(total.clone(), vec![a, b]);
        assert!(proof(event(1, 1), event(2, 1)).is_empty());
        assert!(proof(event(1, 1), event(1, 2)).is_empty());
        assert!(proof(event(1, 1), ("t".into(), "Click".into())).is_empty());
        assert!(registered_wildcards(total.clone(), vec![event(4, 1)]).is_empty());
        let events = Events {
            pointers: proof(event(20, 2), event(10, 1)).into(),
            indexed: vec![("F".into(), "items[i]".into())],
            ..Default::default()
        };
        let trigger = Routes::from([("t".into(), "F".into())]);
        let proof = events
            .pointer("items[]", &Names::from(["F".into()]))
            .unwrap();
        let startup = |ids: &str| {
            let row = format!("PlayerBinding\tt\tF\t{}", active_binding(ids).unwrap());
            Owners::from_triggers(&trigger).with_player_bindings([row.as_str()])
        };
        assert!(proof
            .resolve(
                "items[i0]",
                &Owners::from_triggers(&trigger),
                true,
                "Button"
            )
            .is_none());
        assert!(proof
            .resolve("items[i0]", &startup("Click@2,1"), true, "Button")
            .is_none());
        assert!(proof
            .resolve("items[i0]", &startup("Click@1,2"), true, "Button")
            .unwrap()[0]
            .ends_with("Click@1,2\tForward"));
        let project =
            |ids| events.projected_active("items[i0]", &Names::from(["F".into()]), &startup(ids));
        assert!(project("Click@2,1").is_none());
        assert_eq!(
            project("Click@1,2").unwrap(),
            ["ProjectedPointer49\tControl\titems[i0]\tt\tF\titems[i]\t1\tClick@1,2\tForward"]
        );
    }
    #[test]
    fn mixed_subscription_and_duplicate_event_are_not_wildcards() {
        let totals = vec![("t".into(), 2)];
        let event = ("t".into(), "Click".into());
        assert!(wildcards(totals.clone(), vec![event.clone()]).is_empty());
        assert!(wildcards(totals.clone(), vec![event.clone(), event.clone()]).is_empty());
        assert_eq!(
            wildcards(totals, vec![("t".into(), "MouseEnter".into()), event])["t"],
            "Click+MouseEnter"
        );
    }
    #[test]
    fn dynamic_target_needs_a_full_family_and_one_owner() {
        let events = Events {
            pointers: Routes::from([("t".into(), "Click".into())]).into(),
            reverse: vec![("F".into(), "cells[i]".into())],
            ..Default::default()
        };
        let proof = events
            .pointer("cells[]", &Names::from(["F".into()]))
            .unwrap();
        let mut triggers = Routes::from([("t".into(), "F".into())]);
        let good = Owners::from_triggers(&triggers);
        assert!(proof.resolve("cells[1]", &good, false, "Button").is_none());
        assert!(
            proof.resolve("cells[i0]", &good, true, "Button").unwrap()[0]
                .ends_with("Click\tReverse")
        );
        triggers.insert("other".into(), "F".into());
        assert!(proof
            .resolve(
                "cells[i0]",
                &Owners::from_triggers(&triggers),
                true,
                "Button"
            )
            .is_none());
    }
}
