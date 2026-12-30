//! Permanent windows give their children a stable address across sessions.
//! A single array may mix labels, buttons and sliders. Join *each* getter
//! to its own creator and literal cell, never infer a kind from a sibling.
use super::{declaration, offset, root, rows, Index, Names, Value, Window};
use std::collections::{BTreeMap, HashSet};

pub(super) type Slots = BTreeMap<usize, &'static str>;

pub(super) const BUTTON: &str = "c_triggerControlTypeButton";
pub(super) const UNIT_MODEL: &str = "c_triggerControlTypeUnitModel";
const SLIDER: &str = "c_triggerControlTypeSlider";
pub(super) const LIST: &str = "c_triggerControlTypeListBox";
pub(super) const PULLDOWN: &str = "c_triggerControlTypePulldown";

impl Index<'_> {
    // A unit model inherits both properties until the author supplies them.
    // Require two unconditional all-seat writes to this exact creator before
    // publication. Later per-player updates are checked by stock_uses.
    fn model_initializers(&self, maker: usize, getter: usize, imports: &Names) -> Option<()> {
        let mut at = self.position(maker)? + 8;
        if self.at(at) != ";" {
            return None;
        }
        let mut seen = 0;
        for _ in 0..2 {
            at += 1;
            let name = self.at(at);
            seen |= match name {
                "libNtve_gf_SetDialogItemCamera" => 1,
                "libNtve_gf_SetDialogItemUnitLink" => 2,
                _ => return None,
            };
            let site = self.calls.get(&self.terms.get(at)?.start)?;
            if site[3] != name
                || site[4] != 3
                || imports.contains(name)
                || !self.exact_terms(at + 1, &["(", "DialogControlLastCreated", "(", ")", ","])
            {
                return None;
            }
            at += 6;
            // Do not accept expressions with a hidden cursor change or yield.
            let value = self.terms.get(at)?;
            if !matches!(
                value.kind,
                ums_galaxy::Kind::Name | ums_galaxy::Kind::String
            ) {
                return None;
            }
            at += 1;
            while self.at(at) == "["
                && self.at(at + 1).parse::<usize>().is_ok()
                && self.at(at + 2) == "]"
            {
                at += 3;
            }
            if !self.exact_terms(at, &[",", "PlayerGroupAll", "(", ")", ")", ";"]) {
                return None;
            }
            at += 5;
        }
        let end = self.position(getter)?;
        // Only a literal array slot may receive this cursor.
        (seen == 3
            && at + 6 == end
            && self.at(at + 2) == "["
            && self.at(at + 4) == "]"
            && self.at(at + 5) == "=")
            .then_some(())?;
        // LastCreated remains an alias after publication. A second consumer
        // may lay out this model, but must not export or retire the cursor.
        let owner = &self.calls.get(&getter)?[2];
        for (&pos, call) in self.calls.range(getter + 1..) {
            if call[2] != *owner {
                break;
            }
            if call[3] != "DialogControlLastCreated" {
                continue;
            }
            let cursor = self.position(pos)?;
            if cursor < 2
                || self.at(cursor - 1) != "("
                || !self.exact_terms(cursor + 1, &["(", ")", ","])
            {
                return None;
            }
            let setter = self.calls.get(&self.terms[cursor - 2].start)?;
            let method = setter[3].as_str()?;
            if !matches!(
                (method, setter[4].as_u64()?),
                ("DialogControlSetSize", 4) | ("DialogControlSetPosition", 5)
            ) || imports.contains(method)
                || self.functions.iter().any(|f| f[2] == method)
            {
                return None;
            }
        }
        Some(())
    }

    pub(super) fn child_site(
        &self,
        parent: usize,
        getter: usize,
        imports: &Names,
    ) -> Option<&'static str> {
        let call = self.calls.get(&getter)?;
        if call[3] != "DialogControlLastCreated" || call[4] != 0 || parent >= getter {
            return None;
        }
        let function = self.functions.get(offset(&call[2])?)?;
        let (&start, maker) = self.calls.range(parent..getter).rev().find(|(_, r)| {
            r[3] == "DialogControlCreate"
                || r[3]
                    .as_str()
                    .is_some_and(|n| n.starts_with("libNtve_gf_CreateDialogItem"))
        })?;
        // A loop decorating earlier controls can precede this unconditional
        // child. Require the same parent cursor at its constructor, and the
        // same child cursor all the way through its publication.
        self.init_prefix(function, start, getter, imports)?;
        if self.calls.get(&parent)?[2] != call[2]
            || self
                .calls
                .range(parent + 1..start)
                .any(|(_, r)| r[3] == "DialogCreate")
            || self.functions.iter().any(|f| f[2] == maker[3])
        {
            return None;
        }
        let i = self.position(start)?;
        for (_, earlier) in self.calls.range(parent + 1..start) {
            let name = earlier[3].as_str()?;
            if self.functions.iter().any(|f| f[2] == name) {
                self.child_wrapper(name, imports)?;
            } else if !super::publisher::decoration(name)
                && !matches!(
                    name,
                    "IntLoopBegin"
                        | "IntLoopStep"
                        | "IntLoopEnd"
                        | "IntLoopDone"
                        | "IntLoopCurrentDeprecated"
                        | "DialogControlSetEnabled"
                        | "DialogControlAddItem"
                        | "DialogControlSelectItem"
                        | "libNtve_gf_SetDialogItemImage2"
                        | "libNtve_gf_SetDialogItemImageType"
                        | "TextTimeFormat"
                )
            {
                return None;
            }
        }
        if maker[2] != call[2]
            || !["(", "DialogLastCreated", "(", ")", ","]
                .into_iter()
                .enumerate()
                .all(|(j, t)| self.at(i + 1 + j) == t)
        {
            return None;
        }
        let kind = match (maker[3].as_str()?, maker[4].as_u64()?) {
            ("libNtve_gf_CreateDialogItemButton", 9) => BUTTON,
            ("libNtve_gf_CreateDialogItemLabel", 10) => "c_triggerControlTypeLabel",
            ("libNtve_gf_CreateDialogItemImage", 12) => "c_triggerControlTypeImage",
            ("DialogControlCreate", 2) if self.at(i + 7) == ")" => match self.at(i + 6) {
                UNIT_MODEL => {
                    self.model_initializers(start, getter, imports)?;
                    UNIT_MODEL
                }
                SLIDER => SLIDER,
                LIST => LIST,
                PULLDOWN => PULLDOWN,
                _ => return None,
            },
            _ => return None,
        };
        // LastCreated is an implicit cursor. Every nested call and every
        // intervening setter must preserve it. Opaque wrappers fail closed.
        let mut range = 0u8;
        for (_, site) in self.calls.range((start + 1)..getter) {
            let name = site[3].as_str()?;
            if self.functions.iter().any(|f| f[2] == name) {
                return None;
            }
            match name {
                "DialogLastCreated"
                | "DialogControlLastCreated"
                | "StringExternal"
                | "StringToText"
                | "TextTimeFormat"
                | "Color"
                | "ColorWithAlpha"
                | "PlayerGroupAll"
                | "DialogControlSetVisible"
                | "DialogControlSetEnabled"
                | "DialogControlSetPosition"
                | "DialogControlSetSize" => {}
                "libNtve_gf_SetDialogItemCamera" | "libNtve_gf_SetDialogItemUnitLink"
                    if kind == UNIT_MODEL => {}
                "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImage2"
                | "libNtve_gf_SetDialogItemImageType"
                    if kind == BUTTON && site[4] == 3 => {}
                "DialogControlAddItem" | "DialogControlSelectItem"
                    if matches!(kind, LIST | PULLDOWN) => {}
                "libNtve_gf_SetDialogItemMinimumValue" => range |= 1,
                "libNtve_gf_SetDialogItemMaximumValue" => range |= 2,
                "libNtve_gf_SetDialogItemCurrentValue" => range |= 4,
                _ => return None,
            }
        }
        (kind != SLIDER || range == 7).then_some(kind)
    }

    fn child_listener(
        &self,
        base: &str,
        slots: &Slots,
        callback: &str,
        triggers: &Value,
    ) -> Option<()> {
        let mut handles = rows(triggers, "fixed").filter(|row| row[1] == callback);
        let handle = handles.next()?[0].as_str()?;
        let prefix=format!("Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventDialogControl.");
        if handles.next().is_some()
            || rows(triggers, "report")
                .filter(|s| s.as_str().is_some_and(|v| v.starts_with(&prefix)))
                .count()
                != 1
        {
            return None;
        }
        let mut comparisons = rows(self.widgets, "indexedClicks").filter(|r| r[0] == callback);
        let target = comparisons.next()?[1].as_str()?;
        let slot = target
            .strip_prefix(base)?
            .strip_prefix('[')?
            .strip_suffix(']')?
            .parse::<usize>()
            .ok()?;
        let event = match *slots.get(&slot)? {
            BUTTON => "c_triggerControlEventTypeClick",
            SLIDER => "c_triggerControlEventTypeValueChanged",
            _ => return None,
        };
        if comparisons.next().is_some() {
            return None;
        }
        let sites = self
            .calls
            .iter()
            .filter(|(_, r)| r[3] == "TriggerAddEventDialogControl" && r[4] == 4);
        let mut matches = 0;
        for (&pos, _) in sites {
            let i = self.position(pos)?;
            if self.at(i + 2) == handle {
                if ![
                    "(",
                    handle,
                    ",",
                    "c_playerAny",
                    ",",
                    "c_invalidDialogControlId",
                    ",",
                    event,
                    ")",
                ]
                .into_iter()
                .enumerate()
                .all(|(j, t)| self.at(i + 1 + j) == t)
                {
                    return None;
                }
                matches += 1;
            }
        }
        (matches == 1).then_some(())
    }

    pub(in super::super) fn children(
        &self,
        path: &str,
        width: usize,
        parent: &str,
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
        triggers: &Value,
    ) -> Option<Slots> {
        let base = path.strip_suffix("[i0]")?;
        if width == 0
            || width > 256
            || base.contains('[')
            || imports.contains(root(path))
            || imports.contains("DialogControlLastCreated")
        {
            return None;
        }
        let aligned = parent.ends_with("[i0]");
        let parent_line = if aligned {
            None
        } else if let Some((name, index)) = parent.split_once('[') {
            let slot = index.strip_suffix(']')?.parse().ok()?;
            Some(*fixed.get(&format!("{name}[i0]"))?.slots.get(&vec![slot])?)
        } else {
            Some(*fixed.get(parent)?.slots.get(&vec![])?)
        };
        let family = declaration(path);
        let w = self.widgets;
        if ["invalidWrites", "destroyed"]
            .iter()
            .any(|k| rows(w, k).any(|s| s == &family))
            || ["widgetRetirements", "unprovenGetters"]
                .iter()
                .any(|k| rows(w, k).any(|r| r[0] == family))
        {
            return None;
        }
        let mut parents = HashSet::new();
        let mut owners = 0;
        for r in rows(w, "widgetOwners").filter(|r| r[0] == family) {
            if r[1] != "Control" {
                return None;
            }
            parents.insert(r[2].as_str()?.strip_prefix('#')?.parse::<usize>().ok()?);
            owners += 1;
        }
        if parents.is_empty() || (!aligned && parents.len() != 1) {
            return None;
        }
        let mut used = HashSet::new();
        let mut slots = Slots::new();
        let mut getters = HashSet::new();
        for r in rows(w, "assignmentAxes").filter(|r| r[0] == family) {
            let [index] = r[1].as_array()?.as_slice() else {
                return None;
            };
            let index = index.as_str()?.parse::<usize>().ok()?;
            let getter = offset(&r[2])?;
            self.literal_destination(getter, &[index])?;
            // Resolve the dialog per publication. Distinct slots may have
            // different parents. Neither source order nor equal array lengths
            // establish corresponding ownership.
            let (&origin, _) = self
                .calls
                .range(..getter)
                .rev()
                .find(|(_, r)| r[3] == "DialogCreate")?;
            let line = if let Some(line) = parent_line {
                line
            } else {
                *fixed.get(parent)?.slots.get(&vec![index])?
            };
            if !parents.contains(&origin)
                || self.terms[self.position(origin)?].line != line
                || self
                    .calls
                    .iter()
                    .filter(|(p, r)| {
                        r[3] == "DialogCreate"
                            && self
                                .position(**p)
                                .is_some_and(|i| self.terms[i].line == line)
                    })
                    .count()
                    != 1
            {
                return None;
            }
            used.insert(origin);
            let kind = self.child_site(origin, getter, imports)?;
            if index >= width || slots.insert(index, kind).is_some() || !getters.insert(getter) {
                return None;
            }
        }
        if slots.len() != owners || used != parents {
            return None;
        }
        for &idx in self.writes.get(&family)? {
            let rhs = self.terms.get(idx + 1)?;
            if getters.remove(&rhs.start) {
                if self.at(idx + 4) != ";" {
                    return None;
                }
            } else if rhs.text != "c_invalidDialogControlId"
                || self.at(idx + 2) != ";"
                || !self.functions.iter().any(|f| {
                    f[2] == "InitGlobals"
                        && offset(&f[0]).is_some_and(|a| a < rhs.start)
                        && offset(&f[1]).is_some_and(|a| a > rhs.start)
                })
            {
                return None;
            }
        }
        let mut effects = rows(w, "controlEffects").filter(|r| r[0] == family);
        let rec = effects.next();
        if effects.next().is_some() {
            return None;
        }
        if let Some(record) = rec {
            if !record[5].as_array()?.is_empty()
                || record[4].as_array()?.iter().any(|x| x != "writeout")
            {
                return None;
            }
        }
        if let Some(rec) = rec.filter(|r| {
            r[4].as_array().is_some_and(Vec::is_empty)
                && !slots
                    .values()
                    .any(|&v| matches!(v, LIST | PULLDOWN | UNIT_MODEL))
        }) {
            if rec[2].as_array()?.iter().any(|s| {
                !matches!(
                    s.as_str().unwrap_or_default(),
                    "DialogControlSetEnabled"
                        | "DialogControlSetVisible"
                        | "DialogControlSetPosition"
                        | "DialogControlSetSize"
                        | "libNtve_gf_SetDialogItemCurrentValue"
                        | "libNtve_gf_SetDialogItemText"
                )
            }) {
                return None;
            }
            for f in rec[3].as_array()? {
                self.child_listener(base, &slots, f.as_str()?, triggers)?;
            }
        } else {
            self.stock_uses(base, &slots, triggers, imports, rec)?;
        }
        getters.is_empty().then_some(slots)
    }
}
