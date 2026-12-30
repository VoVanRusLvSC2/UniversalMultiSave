//! A setter between the constructor and the publication can leave Recovery
//! without a registered owner. Resolve a final loop label from the call spans
//! and typed helper body. Only the journaled text is restored, so even a
//! random expression in the caption is evaluated once by the original map.
use super::{
    declaration, offset, root, rows, BTreeMap, HashSet, Index, Names, Slots, Value, CURSOR, LABEL,
};

impl Index<'_> {
    pub(in super::super::super) fn caption_loop(
        &self,
        path: &str,
        width: usize,
        startup: &Value,
        imports: &Names,
        triggers: &Value,
    ) -> Option<(String, Slots)> {
        let base = path.strip_suffix("[i0]")?;
        let family = declaration(path);
        let mut pending = rows(self.widgets, "unprovenGetters").filter(|r| r[0] == family);
        let site = pending.next()?;
        if pending.next().is_some()
            || site[1] != "Control"
            || site[3] != "libNtve_gf_SetDialogItemText"
            || !(1..=256).contains(&width)
            || imports.contains(root(path))
            || [LABEL, "c_invalidDialogControlId"].iter().any(|&name| {
                imports.contains(name)
                    || self.writes.contains_key(name)
                    || self
                        .terms
                        .windows(2)
                        .any(|s| s[0].text == "int" && s[1].text == name)
            })
            || rows(self.widgets, "destroyed").any(|r| r == &family)
            || ["widgetRetirements", "registrations", "widgetOwners"]
                .iter()
                .any(|k| rows(self.widgets, k).any(|r| r[0] == family))
        {
            return None;
        }
        let getter = offset(&site[2])?;
        let g = self.position(getter)?;
        let c = self.calls.get(&getter)?;
        let func = self.functions.get(offset(&c[2])?)?;
        let (&start, _) = self
            .calls
            .range(..getter)
            .rev()
            .find(|(_, r)| r[3] == "IntLoopBegin")?;
        let (lo, hi, body, end) = self.integer_loop(func, start, getter, width, imports)?;
        let stop = offset(&func[1])?;
        self.caption_initialization(path, width, func[2].as_str()?, imports)?;
        if c[3] != "DialogControlLastCreated"
            || c[4] != 0
            || self.span_text(g + 4, self.terms.partition_point(|t| t.start < stop))?
                != "}IntLoopEnd();returntrue;}"
        {
            return None;
        }
        // The integer-loop proof excludes nested blocks and branches.
        // Match three complete statements, including the two call ends.
        let previous = |before: usize| {
            self.terms
                .get(body..before)?
                .iter()
                .rposition(|t| t.text == ";")
                .map(|n| body + n + 1)
                .or(Some(body))
        };
        let lhs = previous(g)?;
        let setter = previous(lhs.checked_sub(1)?)?;
        let make = previous(setter.checked_sub(1)?)?;
        let maker = self.terms[make].start;
        let set = self.terms[setter].start;
        let ctor = self.calls.get(&maker)?;
        let text = self.calls.get(&set)?;
        let alias = self.at(make + 4);
        if self.span_text(lhs, g)? != format!("{base}[{CURSOR}]=")
            || self.wrapped_factory(ctor, imports)?
            || self.span_text(make + 2, make + 6)? != format!("{LABEL},{alias},")
            || text[3] != "libNtve_gf_SetDialogItemText"
            || text[4] != 3
            || self.span_text(setter + 2, setter + 6)? != "DialogControlLastCreated(),"
            || self.span_text(lhs.checked_sub(6)?, lhs)? != ",PlayerGroupAll());"
            || self.terms.get(setter - 1)?.start != offset(&ctor[1])?
            || self.terms.get(lhs - 1)?.start != offset(&text[1])?
        {
            return None;
        }
        // Confirm that the original, scalar startup owner reaches this
        // exact formal, including on subsequent iterations of the loop.
        let local = (self.position(offset(&func[0])?)?..make)
            .find(|&i| self.at(i) == alias && self.at(i + 1) == "=")?;
        let stop = (local + 2..make).find(|&i| self.at(i) == ";")?;
        let owner = self.span_text(local + 2, stop)?;
        let mut roots = rows(startup, "fixed").filter(|r| r[0] == owner);
        let handler = roots.next()?[1][0].as_str()?;
        if roots.next().is_some() || owner.contains('[') {
            return None;
        }
        self.wrapped_owner(
            &owner,
            alias,
            maker,
            &BTreeMap::new(),
            Some(handler),
            imports,
        )?;
        self.caption_calls(start, body, end, maker, set, imports)?;
        self.wrapped_uses(path, LABEL, &HashSet::from([getter]), triggers, imports)?;
        Some((owner, (lo..=hi).map(|k| (k, LABEL)).collect()))
    }

    // A family with holes cannot infer the invalid handle from a default
    // integer value. Require one unconditional, full-width sentinel pass.
    fn caption_initialization(
        &self,
        path: &str,
        width: usize,
        handler: &str,
        imports: &Names,
    ) -> Option<()> {
        let writes = self.writes.get(&declaration(path))?;
        let &eq = writes
            .iter()
            .find(|&&i| self.at(i + 1) == "c_invalidDialogControlId")?;
        let f = self.containing(eq)?;
        let from = self.position(offset(&f[0])?)?;
        let cursor = self.at(eq.checked_sub(2)?);
        let start = (from..eq).rfind(|&i| self.at(i) == "for")?;
        let lhs = path.replace("[i0]", &format!("[{cursor}]"));
        let header = self.span_text(start, eq + 4)?;
        let full = |bound: String| {
            header
                == format!(
                "for({cursor}=0;{cursor}{bound};{cursor}+=1){{{lhs}=c_invalidDialogControlId;}}"
            )
        };
        let mut depth = 0usize;
        for token in self.terms.get(from..start)? {
            match token.text {
                "{" => depth += 1,
                "}" => depth = depth.checked_sub(1)?,
                // Earlier loops may initialize unrelated cells conditionally.
                // A nested return can still skip the entire sentinel pass.
                "if" if depth > 1 => {}
                "if" | "switch" | "return" | "while" | "do" => return None,
                _ => {}
            }
        }
        if depth != 1
            || !(full(format!("<{width}")) || full(format!("<={}", width - 1)))
            || !matches!(self.at(start.checked_sub(1)?), ";" | "}" | "{")
            || self.sentinel(eq, imports)? >= self.startup_event(handler, false, imports)?
        {
            return None;
        }
        Some(())
    }

    fn caption_calls(
        &self,
        start: usize,
        body: usize,
        end: usize,
        maker: usize,
        set: usize,
        imports: &Names,
    ) -> Option<()> {
        // Arguments run before their enclosing call. Until the first
        // constructor returns, the cursor may still point at the previous
        // iteration's label. Do not let a new iteration borrow that handle.
        let mut first_end = None;
        for (&pos, site) in self.calls.range(start..=self.terms[end + 1].start) {
            let name = site[3].as_str()?;
            if self.suspended.contains(name) || imports.contains(name) {
                return None;
            }
            let i = self.position(pos)?;
            let created = first_end.is_some_and(|end| pos >= end);
            if self.stock_action(name, imports) {
                match (name, offset(&site[4])?) {
                    ("IntLoopBegin", 2) if pos == start => {}
                    ("IntLoopStep" | "IntLoopDone", 0) if i < body => {}
                    ("IntLoopEnd", 0) if i == end + 1 => {}
                    ("IntLoopCurrentDeprecated", 0) => {}
                    ("DialogControlLastCreated", 0) if created && (pos < maker || pos > set) => {}
                    ("PlayerGroupAll", 0) if created => {}
                    ("libNtve_gf_SetDialogItemText", 3) if pos == set => {}
                    ("StringExternal" | "IntToText" | "StringToText", 1) | ("RandomInt", 2)
                        if pos > set => {}
                    (
                        "libNtve_gf_SetDialogItemImage"
                        | "libNtve_gf_SetDialogItemImage2"
                        | "libNtve_gf_SetDialogItemImageType",
                        3,
                    ) if created && pos < maker => {}
                    _ => return None,
                }
            } else if pos <= maker
                && matches!(self.at(i - 1), "{" | ";")
                && self.wrapped_factory(site, imports) == Some(false)
            {
                first_end.get_or_insert(offset(&site[1])?);
            } else {
                // A leaf computing grid coordinates cannot touch either
                // native cursor. Reject nested calls and imported helpers.
                let mut defs = self.functions.iter().filter(|r| r[2] == name);
                let f = defs.next()?;
                let from = offset(&f[0])?;
                if pos >= maker
                    || defs.next().is_some()
                    || self.at(self.position(from)?.checked_sub(1)?) != "int"
                    || self.calls.range(from..offset(&f[1])?).next().is_some()
                {
                    return None;
                }
            }
        }
        first_end.map(|_| ())
    }
}
