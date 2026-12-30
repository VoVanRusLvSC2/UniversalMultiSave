//! Finalize registered control and window claims. Classification belongs
//! to typed field slots, never to the wording of a diagnostic.
use crate::transfer::Names;
use std::collections::{BTreeMap, HashMap};

pub type Controls = BTreeMap<String, (String, String, String)>;
pub type Windows = BTreeMap<String, String>;
pub type Updates = (Vec<(usize, String)>, Vec<String>);

#[derive(Clone, Copy, Hash, Eq, PartialEq, Ord, PartialOrd, Debug)]
pub enum Role {
    Control,
    Dialog,
}
impl Role {
    pub fn parse(role: &str) -> Option<Self> {
        match role {
            "Control" => Some(Self::Control),
            "Dialog" => Some(Self::Dialog),
            _ => None,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Control => "Control",
            Self::Dialog => "Dialog",
        }
    }
}
#[derive(Default)]
struct Activity {
    factories: usize,
    live: usize,
    panel: Option<String>,
    replay: Option<String>,
}

impl Activity {
    fn summary(&self) -> String {
        if self.factories > 0 {
            let mut reason = format!(
                "Reconstruction routes: {}. Properties outside the journal remain unverified.",
                self.factories
            );
            if self.live > 0 {
                reason.push_str(&format!(" {} additional live-only slots.", self.live))
            }
            return reason;
        }
        if let Some(worker) = &self.replay {
            return format!("Worker binding recreated with {worker}. Independent child reconstruction remains unverified.");
        }
        if let Some(panel) = &self.panel {
            return format!("Template child repair under a surviving panel {panel}. Sibling order and parent recreation remain unverified.");
        }
        "No reconstruction route. Restore requires a surviving registered instance.".into()
    }
}

/// A terminal concrete index may stand for one cell of a family. Preserve
/// enclosing members and all outer dimensions in the lookup.
fn family(path: &str) -> Option<String> {
    let (base, last) = path.strip_suffix(']')?.rsplit_once('[')?;
    (!last.is_empty() && last.bytes().all(|c| c.is_ascii_digit())).then(|| format!("{base}[i0]"))
}

fn covered_cells(path: &str, guard: &str, covered: &Names) -> bool {
    let Some(base) = path.strip_suffix("[i0]") else {
        return false;
    };
    let compact = guard.replace(' ', "");
    let mut previous = None;
    for cell in compact.split("&&") {
        let Some(index) = cell.strip_prefix("i0!=") else {
            return false;
        };
        let Ok(value) = index.parse::<usize>() else {
            return false;
        };
        if value.to_string() != index
            || previous.is_some_and(|last| last >= value)
            || !covered.contains(&format!("{base}[{index}]"))
        {
            return false;
        }
        previous = Some(value);
    }
    previous.is_some()
}

pub fn families(rows: &[String], covered: &Names, role: Role) -> Names {
    let mut seen = Names::new();
    let mut result = Names::new();
    for row in rows {
        if !row.starts_with("VacantSlot48\t") {
            continue;
        }
        let mut fields = row.splitn(4, '\t').skip(1);
        let (Some(kind), Some(path), Some(guard)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if kind != role.label() {
            continue;
        }
        if !seen.insert(path.into()) {
            result.remove(path);
            continue;
        }
        if covered_cells(path, guard, covered) {
            result.insert(path.into());
        }
    }
    result
}

#[derive(Default)]
struct Coverage {
    frame_fields: Names,
    records: HashMap<(Role, String), Activity>,
    panels: Vec<(String, Vec<String>)>,
    claims: Names,
    shells: Names,
}

impl Coverage {
    fn read(rows: &[String]) -> Result<Self, String> {
        let mut table = Coverage::default();
        for row in rows {
            let mut parts = row.splitn(4, '\t');
            let (Some(key), Some(role), Some(path), Some(value)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if key == "PanelRows50" {
                let Some((children, _)) = value.split_once('\t') else {
                    return Err(format!("Missing panel children for {path}"));
                };
                table.panels.push((
                    path.to_owned(),
                    children.split(',').map(String::from).collect(),
                ));
                continue;
            }
            if key == "PanelShell50" {
                let Some(shell) = value.split('\t').nth(1) else {
                    return Err(format!("Missing panel shell for {path}"));
                };
                table.shells.insert(shell.into());
                continue;
            }
            let Some(role) = Role::parse(role) else {
                continue;
            };
            match key {
                "FrameField50" if role == Role::Control => {
                    if value.split('\t').count() != 5 || !table.frame_fields.insert(path.to_owned())
                    {
                        return Err(format!("Invalid frame control contract for {path}"));
                    }
                }
                "DirectClaim48" | "BorrowedSlot48" if role == Role::Control => {
                    table.claims.insert(path.into());
                }
                "ObservedCell48" | "WidgetPreflight" => {
                    for member in std::iter::once(path.to_owned()).chain(family(path)) {
                        let entry = table.records.entry((role, member)).or_default();
                        if key == "ObservedCell48" {
                            entry.live += 1;
                        } else {
                            entry.factories += 1;
                        }
                    }
                }
                "PanelRepair49" => {
                    table.records.entry((role, path.into())).or_default().panel =
                        Some(value.split('\t').next().unwrap().into())
                }
                "BorrowedReplay49" => {
                    table.records.entry((role, path.into())).or_default().replay =
                        Some(value.into())
                }
                _ => {}
            }
        }
        Ok(table)
    }
}

// A borrowed member must have a unique continuation for each source
// callback. Check the same manifest before classification and after linking.
pub(crate) fn frame_borrows(rows: &[String]) -> Result<Vec<[&str; 4]>, String> {
    use std::collections::HashSet;
    let paths = |tag: &str| {
        rows.iter()
            .filter_map(|s| s.strip_prefix(tag)?.split_once('\t').map(|r| r.0))
            .collect::<HashSet<_>>()
    };
    let mut pending = paths("FrameField50\tControl\t");
    let borrowed = paths("BorrowedSlot48\tControl\t");
    pending.retain(|p| borrowed.contains(p));
    let mut workers = HashMap::new();
    for row in rows
        .iter()
        .filter_map(|r| r.strip_prefix("WaitControl48\t"))
    {
        let parts = row.split('\t').collect::<Vec<_>>();
        let &[owner, callback, local, cell] = parts.as_slice() else {
            return Err("Malformed wait control".into());
        };
        workers
            .entry((callback, local))
            .and_modify(|v| *v = None)
            .or_insert(Some((owner, cell)));
    }
    let mut result = vec![];
    let mut seen = HashSet::new();
    for row in rows
        .iter()
        .filter_map(|r| r.strip_prefix("FrameBorrow50\t"))
    {
        let parts = row.split('\t').collect::<Vec<_>>();
        let &["Control", path, number, csv] = parts.as_slice() else {
            return Err("Malformed borrowed member".into());
        };
        let bad = || format!("Invalid borrowed window member {path}");
        if !pending.remove(path) || number.parse::<usize>() != Ok(csv.split(',').count()) {
            return Err(bad());
        }
        for item in csv.split(',') {
            let triple = item.split(':').collect::<Vec<_>>();
            let &[callback, local, mailbox] = triple.as_slice() else {
                return Err(bad());
            };
            let Some((owner, cell)) = workers.remove(&(callback, local)).flatten() else {
                return Err(bad());
            };
            if callback.is_empty()
                || local.is_empty()
                || mailbox.is_empty()
                || !owner.parse::<u32>().is_ok_and(|n| n > 0)
                || !cell
                    .strip_prefix("uwDatacontrol")
                    .and_then(|s| s.parse::<usize>().ok())
                    .is_some_and(|n| n > 0)
                || !seen.insert((owner, cell))
            {
                return Err(bad());
            }
            result.push([owner, cell, local, mailbox]);
        }
    }
    if !pending.is_empty() {
        return Err("Missing borrowed window worker record".into());
    }
    Ok(result)
}

/// Slots refer to this immutable report only. Check row identity before
/// generating edits so an earlier pass cannot promote a different field.
pub fn finalize(
    rows: &[String],
    slots: &[(usize, String, String)],
    profiles: &Controls,
    windows: &Windows,
) -> Result<Updates, String> {
    let facts = Coverage::read(rows)?;
    frame_borrows(rows)?;
    let mut pending = BTreeMap::new();
    for (i, kind, path) in slots {
        let role = Role::parse(kind).ok_or("invalid registered UI role")?;
        let expected = format!("Partial\t{kind}\t{path}\t");
        if !rows.get(*i).is_some_and(|line| line.starts_with(&expected))
            || pending.insert((role, path.clone()), *i).is_some()
        {
            return Err(format!("Conflicting registered UI claim for {path}"));
        }
    }
    let mut updates = vec![];
    for field in &facts.frame_fields {
        let slot = pending
            .remove(&(Role::Control, field.clone()))
            .ok_or_else(|| format!("Missing frame control {field}"))?;
        if !facts.claims.contains(field) || profiles.contains_key(field) {
            return Err(format!("Invalid frame control ownership for {field}"));
        }
        updates.push((slot,format!("Supported\tControl\t{field}\tLocal window member. Frame mask, generation, seat properties and placement checked. Fade interpolation approximate.")));
    }
    for (root, children) in &facts.panels {
        for field in std::iter::once(root).chain(children) {
            let slot = pending
                .remove(&(Role::Control, field.clone()))
                .ok_or_else(|| format!("Unbound members of managed panel {root}"))?;
            if !facts.shells.contains(root) || !facts.claims.contains(field) {
                return Err(format!("Unbound members of managed panel {root}"));
            }
            updates.push((slot,format!("Supported\tControl\t{field}\tClosed template row. Factory, generation, seat overrides, sibling order and anchors checked. Localized text checked by presence. Fade interpolation approximate.")));
        }
    }
    let complete_controls = families(rows, &profiles.keys().cloned().collect(), Role::Control);
    let complete_windows = families(rows, &windows.keys().cloned().collect(), Role::Dialog);
    for ((role, path), i) in pending {
        let activity = facts.records.get(&(role, path.clone()));
        let details = activity
            .map(Activity::summary)
            .unwrap_or_else(|| Activity::default().summary());
        let next=match role{
            Role::Dialog if windows.contains_key(&path)||complete_windows.contains(&path)=>
                format!("Supported\tDialog\t{path}\tRegistered window surface. Owned factory, layout, routing, flags and per-seat visibility checked. Children assessed separately."),
            Role::Control if profiles.contains_key(&path)||complete_controls.contains(&path)=>{
                let proof=if complete_controls.contains(&path){
                    "All literal cells checked. Vacant slots guarded."
                }else{"Owned factory, seat properties and placement checked."};
                let first=details.split(". ").next().unwrap();
                format!("Supported\tControl\t{path}\tRegistered stock control. {first}. {proof} Text payload presence only. Fade interpolation approximate.")
            }
            _=>format!("Partial\t{}\t{path}\tAST registered instances. {details}",role.label()),
        };
        updates.push((i, next));
    }
    let mut append = vec![];
    for (path, effects) in windows {
        append.push(format!("RegisteredWindow49\tDialog\t{path}\t{effects}"));
    }
    for (path, (native, parent, effects)) in profiles {
        append.push(format!(
            "RegisteredControl49\tControl\t{path}\t{parent}\t{native}\t{effects}"
        ));
    }
    Ok((updates, append))
}

/// The packed verifier has only the serialized report. Require one
/// publication per distinct callback and one independent builder contract.
pub fn verify_sequences(rows: &[String]) -> Result<(), String> {
    let mut retained = rows
        .iter()
        .filter(|line| line.starts_with("RetainedLabel50\t"))
        .peekable();
    if retained.peek().is_none() {
        return Ok(());
    }
    let mut counts = HashMap::new();
    let bindings = super::labels::Bindings::from_rows(rows)?;
    for row in rows {
        if row.starts_with("BuilderControl49\t") || row.starts_with("SplitChild48\t") {
            *counts.entry(row.as_str()).or_insert(0) += 1;
        }
    }
    let mut seen = Names::new();
    for entry in retained {
        let fields = entry.split('\t').collect::<Vec<_>>();
        let [_, role, path, parent, steps @ ..] = fields.as_slice() else {
            return Err("Invalid retained publication sequence".into());
        };
        let builder=format!("BuilderControl49\tControl\t{path}\t{parent}\tc_triggerControlTypeLabel\tRaw48\tDialogControlSetVisible");
        let child = format!("SplitChild48\tControl\t{path}\t{parent}");
        if *role != "Control"
            || !seen.insert((*path).into())
            || steps.len() < 2
            || steps.iter().collect::<std::collections::HashSet<_>>().len() != steps.len()
            || counts.get(builder.as_str()) != Some(&1)
            || counts.get(child.as_str()) != Some(&1)
        {
            return Err(format!(
                "Incomplete retained publication sequence for {path}"
            ));
        }
        for step in steps {
            let (callback, id) = step.split_once(':').ok_or("Invalid retained callback")?;
            if !bindings.single(callback, id) {
                return Err(format!(
                    "Unverified retained publication for {path} in {callback}"
                ));
            }
        }
    }
    Ok(())
}

pub fn relative_checks(
    rows: &[String],
    windows: &Names,
) -> Result<HashMap<String, String>, String> {
    let mut expected = HashMap::new();
    let mut guards = HashMap::new();
    for row in rows {
        let mut fields = row.split('\t');
        let (Some(kind @ ("RelativeWindow48" | "RelativeHost50")), Some("Dialog")) =
            (fields.next(), fields.next())
        else {
            continue;
        };
        let (Some(child), Some(parent), None) = (fields.next(), fields.next(), fields.next())
        else {
            return Err("Malformed relative dialog edge".into());
        };
        if kind == "RelativeHost50" {
            *guards.entry((child, parent)).or_insert(0) += 1;
        } else if windows.contains(parent) {
            *expected.entry((child, parent)).or_insert(0) += 1;
        }
    }
    if guards != expected {
        return Err("Missing relative dialog ownership evidence".into());
    }
    let mut result = HashMap::new();
    for ((child, parent), count) in guards {
        let key = format!("\"{}\"", crate::keys::binding_key(child, "Dialog"));
        if count != 1 || result.contains_key(&key) || !windows.contains(child) || child == parent {
            return Err("Ambiguous relative dialog host".into());
        }
        result.insert(
            key,
            format!("k,\"{}\"", crate::keys::binding_key(parent, "Dialog")),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn borrowed_frame_needs_every_worker_before_classification() {
        let mut rows = vec![
            "Partial\tControl\tp[i0]\tRegistered".to_owned(),
            "FrameField50\tControl\tp[i0]\t7\tint1\tc_triggerControlTypeImage\t0\tp[0]=1".into(),
            "BorrowedSlot48\tControl\tp[i0]\tclaim".into(),
            "WaitControl48\t8\tmove\ta\tuwDatacontrol2".into(),
            "FrameBorrow50\tControl\tp[i0]\t2\tmove:a:first,fade:b:second".into(),
        ];
        let valid = |rows: &[String]| {
            finalize(
                rows,
                &[(0, "Control".into(), "p[i0]".into())],
                &Controls::new(),
                &Windows::new(),
            )
            .is_ok()
        };
        assert!(!valid(&rows[..4]));
        assert!(!valid(&rows));
        rows.push("WaitControl48\t9\tfade\tb\tuwDatacontrol1".into());
        assert!(valid(&rows));
        rows.push(rows[5].clone());
        assert!(!valid(&rows));
    }

    fn proof() -> Controls {
        Controls::from([(
            "a[2]".into(),
            ("Button".into(), "win".into(), "constructor".into()),
        )])
    }
    #[test]
    fn typed_candidates_survive_rewording_without_borrowing_another_slot() {
        let rows = vec![
            "Partial\tControl\ta[2]\tnew wording".into(),
            "Partial\tControl\tother\tAST registered instances.".into(),
        ];
        let slots = vec![(0, "Control".into(), "a[2]".into())];
        let (patch, extra) = finalize(&rows, &slots, &proof(), &Windows::new()).unwrap();
        assert_eq!(patch.len(), 1);
        assert!(patch[0].1.starts_with("Supported\tControl\ta[2]\t"));
        assert_eq!(extra.len(), 1);
        assert!(finalize(
            &rows,
            &[(1, "Control".into(), "a[2]".into())],
            &proof(),
            &Windows::new()
        )
        .is_err());
    }
    #[test]
    fn family_claim_needs_every_literal_and_a_unique_guard() {
        let mut rows = vec!["VacantSlot48\tControl\ta[i0]\ti0!=1 && i0!=2".into()];
        let mut covered = Names::from(["a[2]".into()]);
        assert!(families(&rows, &covered, Role::Control).is_empty());
        covered.insert("a[1]".into());
        assert!(families(&rows, &covered, Role::Control).contains("a[i0]"));
        rows.push(rows[0].clone());
        assert!(families(&rows, &covered, Role::Control).is_empty());
    }
}
