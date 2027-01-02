//! A temporary int passed to a child constructor is a borrow. A stored
//! reference, another write or an event subscription is an escape. Resolve
//! this distinction only for whole statements in known startup callbacks.
use super::{offset, Index, Names, Token};
use std::collections::HashSet;

fn takes_parent(method: &str) -> bool {
    matches!(
        method,
        "DialogControlCreate"
            | "libCamp_gf_CreateDialogItemInGrid"
            | "libNtve_gf_CreateDialogItemLabel"
            | "libNtve_gf_CreateDialogItemButton"
            | "libNtve_gf_CreateDialogItemCheckBox"
            | "libNtve_gf_CreateDialogItemImage"
    )
}

impl Index<'_> {
    // Both direct LastCreated reads and local aliases must occupy the
    // complete argument. Reject arithmetic, comparisons and indirect calls.
    fn argument(&self, pos: usize) -> Option<(&str, usize)> {
        let actual = self.terms.get(pos)?.start;
        let (&start, call) = self.calls.range(..actual).next_back()?;
        if offset(&call[1])? <= actual {
            return None;
        }
        let args = self.terms.get(self.position(start)? + 2..pos)?;
        if !args.is_empty() && args.last()?.text != "," {
            return None;
        }
        let slot = args.iter().filter(|t| t.text == ",").count();
        Some((call[3].as_str()?, slot))
    }

    // LastCreated may still be used after the handle was copied into a
    // field. A relative anchor or alias here escapes windowEffects(path).
    pub(super) fn cursor(
        &self,
        origin: usize,
        end: usize,
        publications: &HashSet<usize>,
        imports: &Names,
    ) -> Option<()> {
        let mut checked = HashSet::new();
        for (&pos, call) in self.calls.range(origin + 1..end) {
            if call[3] == "DialogCreate" {
                break;
            }
            if call[3] != "DialogLastCreated" || publications.contains(&pos) {
                continue;
            }
            let i = self.position(pos)?;
            if !matches!(self.at(i + 3), "," | ")") {
                return None;
            }
            let (method, slot) = self.argument(i)?;
            if self.anchor_site.is_some()
                && matches!(method, "DialogSetPosition" | "DialogSetFullscreen")
            {
                return None;
            }
            if slot == 0
                && method == "DialogSetPositionRelative"
                && i >= 2
                && self.anchor_site == Some(self.terms[i - 2].start)
            {
                continue;
            }
            if !checked.insert((method, slot)) {
                continue;
            }
            let property = matches!(
                method,
                "DialogSetVisible"
                    | "DialogSetImageVisible"
                    | "DialogSetImage"
                    | "DialogSetPosition"
                    | "DialogSetTransparency"
                    | "DialogSetSize"
                    | "DialogSetEnabled"
                    | "DialogSetFullscreen"
            );
            if property
                && slot == 0
                && !imports.contains(method)
                && !self.functions.iter().any(|f| f[2] == method)
            {
                continue;
            }
            if !self.forwarded(method, slot, imports) {
                return None;
            }
        }
        Some(())
    }

    fn body(&self, first: usize, last: usize) -> Option<&[Token<'_>]> {
        let start = self.position(first)?;
        self.terms
            .get(start..self.terms.partition_point(|t| t.start < last))
    }

    /// Check the exact formal parameter, not just the presence of a child
    /// creation somewhere in a helper. Other consumers invalidate the proof.
    pub(super) fn forwarded(&self, helper: &str, index: usize, imports: &Names) -> bool {
        if imports.contains(helper) || self.suspended.contains(helper) {
            return false;
        }
        if takes_parent(helper) {
            return index == 0 && !self.functions.iter().any(|f| f[2] == helper);
        }
        let mut defs = self.functions.iter().filter(|f| f[2] == helper);
        let Some(f) = defs.next() else { return false };
        if defs.next().is_some() {
            return false;
        }
        let Some(body) = offset(&f[0])
            .zip(offset(&f[1]))
            .and_then(|(a, b)| self.body(a, b))
        else {
            return false;
        };
        let Some(formals) = body.iter().position(|t| t.text == ")") else {
            return false;
        };
        let Some(params) = body.get(2..formals) else {
            return false;
        };
        let Some([kind, param]) = params.split(|t| t.text == ",").nth(index) else {
            return false;
        };
        if kind.text != "int" {
            return false;
        }
        let mut count = 0;
        for (i, t) in body.iter().enumerate().skip(formals + 1) {
            if t.text != param.text {
                continue;
            }
            if i < 2
                || body[i - 1].text != "("
                || !takes_parent(body[i - 2].text)
                || imports.contains(body[i - 2].text)
                || self.functions.iter().any(|f| f[2] == body[i - 2].text)
                || body.get(i + 1).is_none_or(|t| t.text != ",")
                || self
                    .calls
                    .get(&body[i - 2].start)
                    .is_none_or(|r| r[3] != body[i - 2].text)
            {
                return false;
            }
            count += 1;
        }
        count > 0
    }

    fn local_parent(&self, alias: usize, imports: &Names) -> Option<()> {
        let local = self.terms.get(alias)?;
        let f = self.functions.iter().find(|f| {
            offset(&f[0]).is_some_and(|p| p < local.start)
                && offset(&f[1]).is_some_and(|p| p > local.start)
        })?;
        let handler = f[2].as_str()?;
        self.init_handler(handler, imports)?;
        if self.suspended.contains(handler)
            || !matches!(self.at(alias.checked_sub(1)?), ";" | "{" | "}")
        {
            return None;
        }
        let body = self.body(offset(&f[0])?, offset(&f[1])?)?;
        let mut declared = false;
        let mut checked = HashSet::new();
        for (i, t) in body.iter().enumerate() {
            if t.text != local.text {
                continue;
            }
            if !declared {
                if i == 0
                    || body[i - 1].text != "int"
                    || body.get(i + 1)?.text != ";"
                    || t.start >= local.start
                {
                    return None;
                }
                declared = true;
                continue;
            }
            if t.start == local.start {
                continue;
            }
            if t.start < local.start || !matches!(body.get(i + 1)?.text, "," | ")") {
                return None;
            }
            let (method, slot) = self.argument(self.position(t.start)?)?;
            if checked.insert((method, slot)) && !self.forwarded(method, slot, imports) {
                return None;
            }
        }
        declared.then_some(())
    }

    pub(super) fn borrowed_only(&self, family: &str, imports: &Names) -> Option<()> {
        let name = family.strip_suffix("[]")?;
        if name.contains(['.', '[']) {
            return None;
        }
        let mut count = 0;
        for (i, t) in self.terms.iter().enumerate() {
            if t.text != name {
                continue;
            }
            if self.at(i + 1) != "[" {
                if i > 0 && self.at(i - 1) == "]" && self.at(i + 1) == ";" {
                    continue;
                }
                return None;
            }
            let mut j = i + 2;
            let mut depth = 1;
            while depth > 0 {
                match self.terms.get(j)?.text {
                    "[" => depth += 1,
                    "]" => depth -= 1,
                    _ => {}
                }
                j += 1;
            }
            if self.at(j) == "=" {
                continue;
            }
            if i > 1
                && self.at(i - 1) == "("
                && matches!(self.at(i - 2), "DialogSetVisible" | "DialogIsVisible")
                && self.at(j) == ","
            {
                continue;
            }
            if i < 2 || self.at(i - 1) != "=" || self.at(j) != ";" {
                return None;
            }
            self.local_parent(i - 2, imports)?;
            count += 1;
        }
        (count > 0).then_some(())
    }
}
