//! Library registrations are not necessarily in the map trigger table.
//! Prove the actual chain of direct calls from InitMap. A missing edge,
//! conditional registration or a second use of a trigger invalidates it.
use super::{offset, Index, Names, Value};

impl Index<'_> {
    pub(super) fn span_text(&self, lo: usize, hi: usize) -> Option<String> {
        Some(self.terms.get(lo..hi)?.iter().map(|t| t.text).collect())
    }

    pub(super) fn containing(&self, site: usize) -> Option<&Value> {
        let start = self.terms.get(site)?.start;
        self.functions.iter().find(|f| {
            offset(&f[0]).is_some_and(|x| x <= start) && offset(&f[1]).is_some_and(|x| x > start)
        })
    }

    // Return the ordered call offsets, allowing only the standard one-time
    // library guard and direct, parameterless initialization calls.
    pub(super) fn ancestry(&self, mut site: usize, imports: &Names) -> Option<Vec<usize>> {
        let mut path = vec![];
        while path.len() < 12 {
            let f = self.containing(site)?;
            let method = f[2].as_str()?;
            if imports.contains(method) {
                return None;
            }
            let origin = self.position(offset(&f[0])?)?;
            let mut first = origin + 4;
            if origin == 0
                || self.at(origin - 1) != "void"
                || self.span_text(origin + 1, first)? != "(){"
            {
                return None;
            }
            if self.at(first) == "if" {
                let flag = self.at(first + 2);
                if self.span_text(first, first + 12)?
                    != format!("if({flag}){{return;}}{flag}=true;")
                    || self.writes.get(flag)?.len() != 2
                    || self.at(*self.writes.get(flag)?.first()? + 1) != "false"
                    || self.terms.iter().filter(|t| t.text == flag).count() != 3
                {
                    return None;
                }
                first += 12;
            }
            while first < site {
                if self.span_text(first + 1, first + 4)? != "();"
                    || self.suspended.contains(self.at(first))
                {
                    return None;
                }
                first += 4;
            }
            if first != site {
                return None;
            }
            path.push(site);
            if method == "InitMap" {
                if self.calls.values().any(|r| r[3] == method) {
                    return None;
                }
                path.reverse();
                return Some(path);
            }
            let mut calls = self.calls.iter().filter(|(_, r)| r[3] == method);
            let (&caller, call) = calls.next()?;
            if calls.next().is_some()
                || call[4] != 0
                || self.terms.iter().filter(|t| t.text == method).count() != 2
            {
                return None;
            }
            site = self.position(caller)?;
            if self.span_text(site + 1, site + 4)? != "();" {
                return None;
            }
        }
        None
    }

    pub(super) fn startup_event(
        &self,
        handler: &str,
        click: bool,
        imports: &Names,
    ) -> Option<Vec<usize>> {
        let text = format!("\"{handler}\"");
        let mut matches = self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == text);
        let (q, _) = matches.next()?;
        let i = q.checked_sub(4)?;
        let handle = self.at(i);
        if matches.next().is_some()
            || self.functions.iter().filter(|f| f[2] == handler).count() != 1
            || [
                "TriggerCreate",
                "TriggerAddEventDialogControl",
                "TriggerAddEventMapInit",
                "EventDialogControl",
                "DialogControlLastCreated",
                "DialogLastCreated",
            ]
            .iter()
            .any(|&name| imports.contains(name) || self.functions.iter().any(|f| f[2] == name))
            || imports.contains(handle)
            || imports.contains(handler)
            || self.span_text(i + 1, i + 7)? != format!("=TriggerCreate({text});")
        {
            return None;
        }
        let expected = if click {
            format!("TriggerAddEventDialogControl({handle},c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);")
        } else {
            format!("TriggerAddEventMapInit({handle});")
        };
        let end = i + 7 + if click { 11 } else { 5 };
        if self.span_text(i + 7, end)? != expected || self.at(end) != "}" {
            return None;
        }
        for (j, t) in self.terms.iter().enumerate() {
            if t.text == handle
                && j != i
                && j != i + 9
                && !(j > 0 && self.at(j - 1) == "trigger" && self.at(j + 1) == ";")
            {
                return None;
            }
            if t.text == handler && (j == 0 || self.at(j - 1) != "bool") {
                return None;
            }
        }
        self.ancestry(i, imports)
    }

    pub(super) fn startup_prefix(&self, site: usize, imports: &Names) -> Option<Vec<usize>> {
        let f = self.containing(site)?;
        let begin = self.position(offset(&f[0])?)?;
        let run = self.at(begin + 6);
        let guard = (begin..site).find(|i| self.at(*i) == "if")?;
        if self.span_text(guard, guard + 10)? != format!("if(!{run}){{returntrue;}}") {
            return None;
        }
        if self
            .terms
            .get(begin..guard)?
            .iter()
            .chain(self.terms.get(guard + 10..site)?)
            .any(|t| {
                matches!(
                    t.text,
                    "for" | "while" | "switch" | "do" | "return" | "if" | "?" | "&&" | "||"
                )
            })
        {
            return None;
        }
        for (_, c) in self
            .calls
            .range(offset(&f[0])?..self.terms.get(site)?.start)
        {
            let name = c[3].as_str()?;
            if imports.contains(name)
                || self.functions.iter().any(|f| f[2] == name)
                || !matches!(
                    name,
                    "DialogCreate"
                        | "DialogLastCreated"
                        | "DialogControlLastCreated"
                        | "DialogSetVisible"
                        | "libNtve_gf_CreateDialogItemButton"
                        | "libNtve_gf_CreateDialogItemLabel"
                        | "libNtve_gf_SetDialogItemColor"
                        | "Color"
                        | "ColorWithAlpha"
                        | "PlayerGroupAll"
                        | "StringExternal"
                        | "StringToText"
                )
            {
                return None;
            }
        }
        self.startup_event(f[2].as_str()?, false, imports)
    }
}
