//! Recovery can omit a family-wide effect summary for mixed stock arrays.
//! Recheck every direct use against the type of the exact destination. In
//! particular a wildcard listener may compare buttons and lists in one OR.
use super::{
    children::{Slots, BUTTON, LIST, PULLDOWN, UNIT_MODEL},
    offset, rows, Index, Names, Value,
};
use std::collections::BTreeSet;

const CLICK: &str = "c_triggerControlEventTypeClick";
const SELECT: &str = "c_triggerControlEventTypeSelectionChanged";

impl Index<'_> {
    pub(super) fn stock_listener(
        &self,
        callback: &str,
        expected: &str,
        triggers: &Value,
    ) -> Option<()> {
        self.verified_listener(callback, expected, triggers, false)
    }

    pub(super) fn verified_listener(
        &self,
        callback: &str,
        expected: &str,
        triggers: &Value,
        button_only: bool,
    ) -> Option<()> {
        let mut handles = rows(triggers, "fixed").filter(|row| row[1] == callback);
        let handle = handles.next()?[0].as_str()?;
        if handles.next().is_some() {
            return None;
        }
        let mut events = BTreeSet::new();
        for (&pos, call) in self
            .calls
            .iter()
            .filter(|(_, r)| r[3] == "TriggerAddEventDialogControl")
        {
            let at = self.position(pos)?;
            if self.at(at + 2) != handle {
                continue;
            }
            let event = self.at(at + 8);
            let accepted = if button_only {
                matches!(event, CLICK | "c_triggerControlEventTypeChecked")
            } else {
                match expected {
                    "c_triggerControlEventTypeChecked" | "c_triggerControlEventTypeTextChanged" => {
                        matches!(
                            event,
                            "c_triggerControlEventTypeChecked"
                                | "c_triggerControlEventTypeTextChanged"
                        )
                    }
                    "c_triggerControlEventTypeValueChanged" => event == expected,
                    _ => matches!(event, CLICK | SELECT),
                }
            };
            if !accepted
                || call[4] != 4
                || !events.insert(event)
                || ![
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
                .all(|(j, s)| self.at(at + 1 + j) == s)
            {
                return None;
            }
        }
        let registrations = vec!["TriggerAddEventDialogControl"; events.len()].join(", ");
        let prefix = format!(
            "Supported\ttrigger\t{handle}\tSingle startup binding {callback}, {registrations}."
        );
        (events.contains(expected)
            && rows(triggers, "report")
                .filter(|s| s.as_str().is_some_and(|v| v.starts_with(&prefix)))
                .count()
                == 1)
            .then_some(())
    }

    pub(super) fn exact_terms(&self, from: usize, words: &[&str]) -> bool {
        words
            .iter()
            .enumerate()
            .all(|(n, &word)| self.at(from + n) == word)
    }

    pub(super) fn stock_uses(
        &self,
        base: &str,
        slots: &Slots,
        triggers: &Value,
        imports: &Names,
        rec: Option<&Value>,
    ) -> Option<()> {
        if base.contains('.')
            || slots.is_empty()
            || imports.contains("EventDialogControl")
            || imports.contains("TriggerAddEventDialogControl")
        {
            return None;
        }
        let mut listeners = BTreeSet::new();
        let mut declared = false;
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == base)
        {
            if i == 0 || self.at(i - 1) == "." {
                return None;
            }
            if self.at(i - 1) == "]" && self.at(i + 1) == ";" && !declared {
                declared = true;
                continue;
            }
            if self.at(i + 1) != "[" {
                return None;
            }
            let end = (i + 2..self.terms.len()).find(|&n| self.at(n) == "]")? + 1;
            // All writes, including the invalid sentinel, are reconciled
            // against getter offsets by children() independently.
            if self.at(end) == "=" {
                continue;
            }
            let literal = (end == i + 4)
                .then(|| self.at(i + 2).parse::<usize>().ok())
                .flatten();
            let kind = if let Some(index) = literal {
                *slots.get(&index)?
            } else if slots.values().all(|&k| k == BUTTON)
                && (end == i + 4 && self.terms[i + 2].kind == ums_galaxy::Kind::Name
                    || end == i + 6
                        && self.exact_terms(i + 2, &["IntLoopCurrentDeprecated", "(", ")"]))
            {
                BUTTON
            } else {
                return None;
            };
            let before = i >= 4 && self.exact_terms(i - 4, &["EventDialogControl", "(", ")", "=="]);
            let after = self.exact_terms(end, &["==", "EventDialogControl", "(", ")"]);
            if before || after {
                if (before && !matches!(self.at(end), ")" | ";" | "||" | "&&"))
                    || (after && !matches!(self.at(i - 1), "(" | "return" | "||" | "&&"))
                {
                    return None;
                }
                let event = match kind {
                    BUTTON => CLICK,
                    LIST | PULLDOWN => SELECT,
                    _ => return None,
                };
                let index = if before { i - 4 } else { end + 1 };
                let call = self.calls.get(&self.terms[index].start)?;
                let f = self.functions.get(offset(&call[2])?)?[2].as_str()?;
                if call[3] != "EventDialogControl"
                    || call[4] != 0
                    || self.functions.iter().any(|f| f[2] == "EventDialogControl")
                {
                    return None;
                }
                if listeners.insert((f, event)) {
                    self.stock_listener(f, event, triggers)?;
                }
                continue;
            }
            if i < 2 || self.at(end) != "," {
                return None;
            }
            // The fourth slot is an anchor, not the control being moved.
            if kind == BUTTON
                && i >= 12
                && self.exact_terms(
                    i - 12,
                    &[
                        "DialogControlSetPositionRelative",
                        "(",
                        "DialogControlLastCreated",
                        "(",
                        ")",
                        ",",
                        "PlayerGroupAll",
                        "(",
                        ")",
                        ",",
                    ],
                )
                && self.at(i - 1) == ","
                && self.terms[i - 2].kind == ums_galaxy::Kind::Name
            {
                let method = self.at(i - 12);
                let call = self.calls.get(&self.terms[i - 12].start)?;
                if call[3] != method
                    || call[4] != 7
                    || imports.contains(method)
                    || self.functions.iter().any(|f| f[2] == method)
                {
                    return None;
                }
                continue;
            }
            let name = self.at(i - 2);
            let call = self.calls.get(&self.terms[i - 2].start)?;
            if literal.is_none()
                || self.at(i - 1) != "("
                || imports.contains(name)
                || self.functions.iter().any(|f| f[2] == name)
                || call[3] != name
            {
                return None;
            }
            let supported = match (name, call[4].as_u64()?) {
                (
                    "DialogControlSetVisible"
                    | "DialogControlSetEnabled"
                    | "libNtve_gf_SetDialogItemTooltip",
                    3,
                )
                | ("DialogControlSetSize", 4)
                | ("DialogControlSetPosition", 5) => true,
                ("DialogControlGetSelectedItem", 2)
                | ("DialogControlAddItem" | "DialogControlSelectItem", 3) => {
                    matches!(kind, LIST | PULLDOWN)
                }
                ("libNtve_gf_SetDialogItemCamera" | "libNtve_gf_SetDialogItemUnitLink", 3) => {
                    kind == UNIT_MODEL
                }
                ("libNtve_gf_SetDialogItemText", 3) => {
                    matches!(kind, BUTTON | "c_triggerControlTypeLabel")
                }
                ("libNtve_gf_SetDialogItemImage", 3) => {
                    matches!(kind, BUTTON | "c_triggerControlTypeImage")
                }
                _ => false,
            };
            if !supported {
                return None;
            }
        }
        if let Some(rec) = rec {
            for callback in rec[3].as_array()? {
                if !listeners.iter().any(|(f, _)| callback == *f) {
                    return None;
                }
            }
        }
        declared.then_some(())
    }
}
