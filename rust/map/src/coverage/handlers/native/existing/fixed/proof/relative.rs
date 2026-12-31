//! A relative startup dialog may depend on one independently proven scalar
//! root. Prove the edge in the original MapInit order, not declaration order.
use super::{offset, rows, Index, Names, Value, Window};
use std::collections::BTreeMap;

impl Index<'_> {
    // Cursor ownership is local to the original factory. Resolve its direct
    // MapInit invocation so two startup callbacks cannot be ordered by accident.
    pub(super) fn startup_point(&self, getter: usize) -> Option<(usize, usize)> {
        let owner = offset(&self.calls.get(&getter)?[2])?;
        let name = self.functions.get(owner)?[2].as_str()?;
        if self.init.contains_key(name) {
            return Some((owner, getter));
        }
        let mut sites = self.calls.iter().filter(|(_, c)| c[3] == name);
        let (&pos, call) = sites.next()?;
        let handler = offset(&call[2])?;
        (sites.next().is_none()
            && self
                .init
                .contains_key(self.functions.get(handler)?[2].as_str()?))
        .then_some((handler, pos))
    }

    pub(super) fn publication(&self, path: &str) -> Option<usize> {
        let mut sites = rows(self.widgets, "assignmentAxes").filter(|r| r[0] == path);
        let getter = offset(&sites.next()?[2])?;
        sites.next().is_none().then_some(getter)
    }

    pub(in super::super) fn relative(
        &mut self,
        path: &str,
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
    ) -> Option<Window> {
        const SET: &str = "DialogSetPositionRelative";
        if path.contains('[')
            || imports.contains(SET)
            || self
                .functions
                .iter()
                .any(|f| f[2] == SET || f[2] == "DialogLastCreated")
        {
            return None;
        }
        let getter = self.publication(path)?;
        let i = self.position(getter)?;
        // The entire setter must be the next statement. Never infer a
        // relationship from another branch or a nearby unrelated getter.
        if self.at(i + 3) != ";" || self.at(i + 4) != SET || self.at(i + 5) != "(" {
            return None;
        }
        let site = self.terms.get(i + 4)?.start;
        let call = self.calls.get(&site)?;
        if call[3] != SET || call[4] != 6 || call[2] != self.calls.get(&getter)?[2] {
            return None;
        }
        let end = offset(&call[1])?;
        let last = self.terms.partition_point(|t| t.start < end);
        if last <= i + 6 || self.at(last - 1) != ")" || self.at(last) != ";" {
            return None;
        }
        let args = self.terms[i + 6..last - 1]
            .split(|t| t.text == ",")
            .collect::<Vec<_>>();
        let [child, _, root, _, _, _] = args.as_slice() else {
            return None;
        };
        if args.iter().any(|arg| arg.is_empty()) || self.terms[last - 1].end != end {
            return None;
        }
        let spelling =
            |tokens: &[super::Token<'_>]| tokens.iter().map(|t| t.text).collect::<String>();
        let parent = spelling(root);
        let first = spelling(child);
        if first == "DialogLastCreated()" {
            let cursor = self.calls.get(&child.first()?.start)?;
            if cursor[3] != "DialogLastCreated" || cursor[4] != 0 || cursor[2] != call[2] {
                return None;
            }
        }
        if (first != path && first != "DialogLastCreated()")
            || parent == path
            || parent.contains('[')
            || fixed.get(&parent)?.anchored()
        {
            return None;
        }
        let parent_name = parent.split('.').next()?;
        if !ums_galaxy::transfer::names::labels(&Names::from([parent_name.to_owned()]), "")
            .ok()?
            .is_empty()
        {
            return None;
        }
        // Reject shadowing by a local or formal, and additional references
        // in setters, even when the ordinary effects summary collapsed them.
        let subject = path.split('.').next()?;
        for (n, t) in self.terms.iter().enumerate() {
            if (t.text == parent_name || t.text == subject)
                && n > 0
                && self.terms[n - 1].kind == ums_galaxy::Kind::Name
                && self.functions.iter().any(|f| {
                    offset(&f[0]).is_some_and(|a| a < t.start)
                        && offset(&f[1]).is_some_and(|b| b > t.start)
                })
            {
                return None;
            }
        }
        for (&pos, other) in &self.calls {
            let method = other[3].as_str()?;
            if pos == site || !matches!(method, SET | "DialogSetPosition" | "DialogSetFullscreen") {
                continue;
            }
            let start = self.position(pos)?;
            let end = offset(&other[1])?;
            let stop = self.terms.partition_point(|t| t.start < end);
            if self
                .terms
                .get(start..stop)?
                .iter()
                .any(|t| t.text == subject)
            {
                return None;
            }
        }
        let (handler, child_at) = self.startup_point(getter)?;
        let (other, parent_at) = self.startup_point(self.publication(&parent)?)?;
        if handler != other || parent_at >= child_at {
            return None;
        }
        // Only a call at this offset may escape the ordinary absolute-only
        // rule. Restore it even when the lifetime proof rejects the field.
        self.anchor_site = Some(site);
        let result = self.prove(path, &[], imports);
        self.anchor_site = None;
        let mut window = result.or_else(|| {
            trace!("{path}: failed startup proof for relative parent {parent}");
            None
        })?;
        window.anchor = Some(parent);
        Some(window)
    }

    // The editor may finish a layout factory with a detached text refresh.
    // Require a uniquely assigned callback and a closed non-suspending call
    // graph. Never exempt a blocking call, a second constructor, or a cursor
    // read in the callback just because it was launched asynchronously.
    pub(super) fn final_refresh(&self, factory: &Value, pos: usize, imports: &Names) -> bool {
        self.refresh_proof(factory, pos, imports).is_some()
    }

    fn refresh_proof(&self, factory: &Value, pos: usize, imports: &Names) -> Option<()> {
        if pos <= self.anchor_site?
            || imports.contains("TriggerExecute")
            || self.functions.iter().any(|f| f[2] == "TriggerCreate")
        {
            return None;
        }
        let call = self.calls.get(&pos)?;
        if call[3] != "TriggerExecute" || call[4] != 3 || !self.detached_action(pos, call) {
            return None;
        }
        let i = self.position(pos)?;
        let trigger = self.at(i + 2);
        if ![",", "false", ",", "false", ")", ";", "}"]
            .iter()
            .enumerate()
            .all(|(n, word)| self.at(i + n + 3) == *word)
            || self
                .calls
                .range(pos + 1..offset(&factory[1])?)
                .next()
                .is_some()
            || imports.contains(trigger)
        {
            return None;
        }
        let [assign] = self.writes.get(trigger)?.as_slice() else {
            return None;
        };
        let a = *assign;
        if self.at(a + 1) != "TriggerCreate"
            || self.at(a + 2) != "("
            || self.at(a + 4) != ")"
            || self.at(a + 5) != ";"
            || imports.contains("TriggerCreate")
        {
            return None;
        }
        if self.calls.get(&self.terms[a + 1].start)?[3] != "TriggerCreate" {
            return None;
        }
        let callback = self.at(a + 3).strip_prefix('"')?.strip_suffix('"')?;
        if self.functions.iter().filter(|f| f[2] == callback).count() != 1 {
            return None;
        }
        let mut work = vec![callback];
        let mut seen = Names::new();
        while let Some(name) = work.pop() {
            if !seen.insert(name.to_owned()) {
                continue;
            }
            if imports.contains(name) || self.suspended.contains(name) {
                return None;
            }
            let mut defs = self.functions.iter().filter(|f| f[2] == name);
            if let Some(def) = defs.next() {
                if defs.next().is_some() {
                    return None;
                }
                for (_, c) in self.calls.range(offset(&def[0])?..offset(&def[1])?) {
                    work.push(c[3].as_str()?);
                }
            } else if !matches!(
                name,
                "libNtve_gf_SetDialogItemText"
                    | "IntToText"
                    | "PlayerGroupSingle"
                    | "StringExternal"
                    | "FixedToText"
                    | "IntToFixed"
                    | "FixedToInt"
                    | "Round"
            ) {
                return None;
            }
        }
        Some(())
    }
}
