//! A helper can leave its result exposed via LastCreated even after the
//! named field has been published. Check both channels independently.
use super::{
    offset, HashSet, Index, Names, Value, CHECK, CURSOR, EDIT, IMAGE, LABEL, PANEL, SLIDER,
};

impl Index<'_> {
    pub(super) fn cursor_tail(&self, getter: usize, kind: &str, imports: &Names) -> Option<()> {
        let i = self.position(getter)?;
        let f = self.containing(i)?;
        let stop = offset(&f[1])?;
        let mut next = i + 4;
        if next >= self.terms.len() {
            return None;
        }
        if kind == PANEL {
            let alias = self.at(next);
            if self.span_text(next + 1, next + 6)? != "=DialogControlLastCreated();" {
                return None;
            }
            let mut declared = false;
            for k in
                self.position(offset(&f[0])?)? + 1..self.terms.partition_point(|t| t.start < stop)
            {
                if self.at(k) != alias || k == next {
                    continue;
                }
                if k < next {
                    if self.at(k - 1) == "int" && self.at(k + 1) == ";" && !declared {
                        declared = true;
                    } else if self.span_text(k + 1, k + 4)? != "=c_invalidDialogControlId;" {
                        return None;
                    }
                } else if !self.panel_borrow(k, imports) {
                    return None;
                }
            }
            if !declared {
                return None;
            }
            next += 6;
        }
        if self.at(next) == "return" && self.span_text(next, next + 4)? == "returntrue;}" {
            return Some(());
        }
        let from = self.terms.get(next)?.start;
        let call = self.calls.get(&from)?;
        if self.wrapped_factory(call, imports)? {
            return None;
        }
        let end = offset(&call[1])?;
        for (&pos, nested) in self.calls.range(from + 1..end) {
            let name = nested[3].as_str()?;
            if !self.stock_action(name, imports)
                || nested[4] != 0
                || !matches!(
                    name,
                    "DialogLastCreated" | "DialogControlLastCreated" | "IntLoopCurrentDeprecated"
                )
            {
                return None;
            }
            if name == "DialogControlLastCreated"
                && !self.panel_borrow(self.position(pos)?, imports)
            {
                return None;
            }
        }
        Some(())
    }

    fn panel_borrow(&self, i: usize, imports: &Names) -> bool {
        i >= 6
            && self.at(i - 1) == ","
            && self.at(i - 3) == ","
            && self.at(i - 5) == "("
            && self.at(i + if self.at(i) == "DialogControlLastCreated" {
                3
            } else {
                1
            }) == ","
            && self
                .calls
                .get(&self.terms[i - 6].start)
                .is_some_and(|call| self.wrapped_factory(call, imports) == Some(false))
    }

    // Reject whole-record copies, hidden references, non-sentinel writes
    // and calls where the widget isn't the complete first argument.
    pub(super) fn wrapped_uses(
        &self,
        path: &str,
        kind: &str,
        getters: &HashSet<usize>,
        triggers: &Value,
        imports: &Names,
    ) -> Option<()> {
        let base = path.strip_suffix("[i0]").unwrap_or(path);
        let (root, member) = base.split_once('.')?;
        let mut declared = false;
        let mut initial = 0;
        let mut seen = HashSet::new();
        for (i, t) in self.terms.iter().enumerate() {
            if t.text != root {
                continue;
            }
            if i == 0 || self.at(i - 1) == "." {
                return None;
            }
            if self.at(i + 1) == ";"
                && !declared
                && self.at(i - 1) != "return"
                && self.containing(i).is_none()
            {
                declared = true;
                continue;
            }
            if self.at(i + 1) != "." {
                return None;
            }
            if self.at(i + 2) != member {
                continue;
            }
            let mut end = i + 3;
            if base != path {
                if self.at(end) != "[" {
                    return None;
                }
                let close = (end + 1..self.terms.len()).find(|&j| self.at(j) == "]")?;
                if close != end + 2 && self.span_text(end + 1, close)? != CURSOR {
                    return None;
                }
                end = close + 1;
            }
            if self.at(end) == "=" {
                let rhs = self.terms.get(end + 1)?;
                if getters.contains(&rhs.start)
                    && self.span_text(end + 1, end + 5)? == "DialogControlLastCreated();"
                {
                    seen.insert(rhs.start);
                } else if self.span_text(end + 1, end + 3)? == "c_invalidDialogControlId;"
                    && self.containing(i)?[2] == "InitGlobals"
                {
                    initial += 1;
                } else {
                    return None;
                }
                continue;
            }
            let before = i >= 4 && self.span_text(i - 4, i)? == "EventDialogControl()==";
            let after = self.span_text(end, end + 4).as_deref() == Some("==EventDialogControl()");
            if before || after {
                if (before && self.at(end) != ")")
                    || (after && self.at(i - 1) != "(")
                    || !self.stock_action("EventDialogControl", imports)
                    || !self.stock_action("TriggerAddEventDialogControl", imports)
                {
                    return None;
                }
                let event = match kind {
                    SLIDER => "c_triggerControlEventTypeValueChanged",
                    CHECK => "c_triggerControlEventTypeChecked",
                    EDIT => "c_triggerControlEventTypeTextChanged",
                    _ => return None,
                };
                self.stock_listener(self.containing(i)?[2].as_str()?, event, triggers)?;
                continue;
            }
            if i < 2 || self.at(i - 1) != "(" || self.at(end) != "," {
                return None;
            }
            let call = self.calls.get(&self.terms[i - 2].start)?;
            let name = call[3].as_str()?;
            if !self.stock_action(name, imports) {
                return None;
            }
            match (kind, name, offset(&call[4])?) {
                (LABEL, "libNtve_gf_SetDialogItemText" | "DialogControlSetVisible", 3)
                | (IMAGE, "DialogControlFadeTransparency", 4)
                | (IMAGE, "libNtve_gf_SetDialogItemColor", 3)
                | (CHECK, "libNtve_gf_DialogItemIsChecked", 2)
                | (CHECK, "libNtve_gf_SetDialogItemChecked", 3)
                | (EDIT, "libNtve_gf_DialogItemEditValue", 2)
                | (EDIT, "libNtve_gf_SetDialogItemEditorValue", 3) => {}
                _ => return None,
            }
        }
        (declared && initial == 1 && seen == *getters).then_some(())
    }
}
