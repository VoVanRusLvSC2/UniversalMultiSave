//! Persistent arrays need not have parallel owner arrays. Follow each literal
//! publication back to its own window, then check every read against that roster.
use super::{
    children::{Slots, BUTTON},
    declaration, offset, root, rows, Index, Names, Value, Window,
};
use std::collections::{BTreeMap, HashSet};

impl Index<'_> {
    pub(in super::super) fn indexed_buttons(
        &self,
        path: &str,
        width: usize,
        fixed: &BTreeMap<String, Window>,
        named: impl Fn(&str, &str) -> bool,
        imports: &Names,
        triggers: &Value,
    ) -> Option<BTreeMap<usize, String>> {
        let base = path.strip_suffix("[i0]")?;
        let family = declaration(path);
        if !(2..=256).contains(&width)
            || base.contains('[')
            || imports.contains(root(path))
            || ["invalidWrites", "destroyed"]
                .iter()
                .any(|k| rows(self.widgets, k).any(|s| s == &family))
            || ["widgetRetirements", "unprovenGetters"]
                .iter()
                .any(|k| rows(self.widgets, k).any(|s| s[0] == family))
            || [
                "DialogControlLastCreated",
                "DialogLastCreated",
                "libNtve_gf_CreateDialogItemButton",
            ]
            .iter()
            .any(|n| !self.stock_action(n, imports))
        {
            return None;
        }
        let mut slots = Slots::new();
        let mut owners = BTreeMap::new();
        let mut getters = HashSet::new();
        for &idx in self.writes.get(&family)? {
            let rhs = self.terms.get(idx + 1)?;
            if rhs.text == "c_invalidDialogControlId" {
                continue;
            }
            if rhs.text != "DialogControlLastCreated"
                || idx < 3
                || self.at(idx - 3) != "["
                || self.at(idx - 1) != "]"
            {
                return None;
            }
            let slot = self.at(idx - 2).parse::<usize>().ok()?;
            if slot >= width || slots.insert(slot, BUTTON).is_some() || !getters.insert(rhs.start) {
                return None;
            }
            self.literal_destination(rhs.start, &[slot])?;
            let got = self.calls.get(&rhs.start)?;
            let function = self.functions.get(offset(&got[2])?)?;
            let handler = function[2].as_str()?;
            let start = offset(&function[0])?;
            // Only a published, unconditionally created window can own the button.
            let (&window, _) = self.calls.range(start..rhs.start).rev().find(|(pos, r)| {
                r[3] == "DialogLastCreated"
                    && self
                        .position(**pos)
                        .is_some_and(|p| p > 0 && self.at(p - 1) == "=")
            })?;
            let at = self.position(window)?;
            if self.span_text(at, at + 4)? != "DialogLastCreated();" {
                return None;
            }
            let left = self.terms[..at].iter().rposition(|t| t.text == ";")? + 1;
            let name = self.span_text(left, at - 1)?;
            let (&creator, call) = self.calls.range(start..window).rev().find(|(_, r)| {
                !r[3].as_str().is_some_and(super::simple_setup) || r[3] == "DialogCreate"
            })?;
            self.direct_factory(call[3].as_str()?, imports)?;
            self.init_prefix(function, creator, rhs.start, imports)?;
            let (field, axis) = if let Some((root, index)) = name.split_once('[') {
                let n = index.strip_suffix(']')?.parse::<usize>().ok()?;
                (format!("{root}[i0]"), vec![n])
            } else {
                (name.clone(), vec![])
            };
            if imports.contains(root(&field)) {
                return None;
            }
            if let Some(w) = fixed.get(&field) {
                if *w.slots.get(&axis)? != self.terms[self.position(creator)?].line {
                    return None;
                }
            } else if !axis.is_empty() || !named(&name, handler) {
                return None;
            }
            if self.child_site(creator, rhs.start, imports)? != BUTTON {
                return None;
            }
            owners.insert(slot, name);
        }
        if owners.values().collect::<HashSet<_>>().len() < 2 {
            return None;
        }
        self.loop_consumers(base, &getters, Some(&slots), BUTTON, triggers, imports)?;
        Some(owners)
    }
}
