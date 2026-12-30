//! The editor's legacy integer-loop cursor is a bounded induction variable,
//! but only inside the canonical, balanced loop. Prove the loop as a whole
//! and keep source positions for both the window cursor and each child.
//! Reject aliases, escaping handles and any call that could change the cursor.
use super::{
    children::{Slots, BUTTON},
    declaration, offset, root, rows, Index, Names, Value, Window,
};
use std::collections::{BTreeMap, HashSet};

const IMAGE: &str = "c_triggerControlTypeImage";
const CURSOR: &str = "IntLoopCurrentDeprecated()";

pub(in super::super) struct Recipe {
    pub(in super::super) parent: String,
    pub(in super::super) slots: Slots,
    pub(in super::super) anchor: Option<(String, usize)>,
    pub(in super::super) handler: String,
    pub(in super::super) named: bool,
}

fn anchor_index(expr: &str) -> Option<(String, usize)> {
    let (path, index) = expr.strip_suffix(']')?.split_once('[')?;
    let delta = if index == CURSOR {
        0
    } else {
        index
            .strip_prefix("(IntLoopCurrentDeprecated()+")?
            .strip_suffix(')')?
            .parse()
            .ok()?
    };
    if path.is_empty()
        || path
            .split('.')
            .any(|s| s.is_empty() || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
    {
        return None;
    }
    Some((format!("{path}[i0]"), delta))
}

impl Index<'_> {
    pub(in super::super) fn initializes_before(
        &self,
        first: &str,
        later: &str,
        imports: &Names,
    ) -> bool {
        let Some(a) = self.startup_event(first, false, imports) else {
            return false;
        };
        let Some(b) = self.startup_event(later, false, imports) else {
            return false;
        };
        a < b
    }
    // A numeric selector may be nested inside tooltip text, but a general
    // helper can destroy a widget, start a wait or replace LastCreated.
    fn integer_selector(&self, name: &str) -> Option<()> {
        let mut defs = self.functions.iter().filter(|v| v[2] == name);
        let f = defs.next()?;
        let i = self.position(offset(&f[0])?)?;
        let end = offset(&f[1])?;
        let n = self.terms.partition_point(|v| v.start < end);
        if defs.next().is_some()
            || i == 0
            || self.at(i - 1) != "int"
            || self.span_text(i + 1, i + 3)? != "(int"
            || self.span_text(i + 4, i + 6)? != "){"
        {
            return None;
        }
        let arg = self.at(i + 3);
        let mut k = i + 6;
        while self.at(k) == "if" {
            if self.span_text(k, k + 5)? != format!("if(({arg}==")
                || self.at(k + 5).parse::<i32>().is_err()
                || self.span_text(k + 6, k + 10)? != ")){return"
                || self.at(k + 10).parse::<i32>().is_err()
                || self.span_text(k + 11, k + 13)? != ";}"
            {
                return None;
            }
            k += 13;
        }
        (self.at(k) == "return"
            && self.at(k + 1).parse::<i32>().is_ok()
            && self.span_text(k + 2, n)? == ";}")
            .then_some(())
    }

    pub(super) fn stock_action(&self, method: &str, imports: &Names) -> bool {
        !imports.contains(method) && !self.functions.iter().any(|f| f[2] == method)
    }

    // Every non-initialization use of this exact family must be a tracked
    // first argument. A later assignment of the enclosing record also escapes.
    pub(super) fn loop_consumers(
        &self,
        base: &str,
        assignments: &HashSet<usize>,
        literal: Option<&Slots>,
        kind: &str,
        triggers: &Value,
        imports: &Names,
    ) -> Option<()> {
        let (root, member) = base
            .split_once('.')
            .map_or((base, None), |(a, b)| (a, Some(b)));
        let mut declared = false;
        let mut seen = HashSet::new();
        let mut initial = 0;
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == root)
        {
            if i == 0 || self.at(i - 1) == "." {
                return None;
            }
            if self.at(i + 1) == ";"
                && !declared
                && (self.at(i - 1) == "]"
                    || member.is_some()
                        && self.terms[i - 1].kind == ums_galaxy::Kind::Name
                        && self.at(i - 1) != "return")
            {
                declared = true;
                continue;
            }
            let start = if let Some(field) = member {
                if self.at(i + 1) != "." {
                    return None;
                }
                if self.at(i + 2) != field {
                    continue;
                }
                i + 3
            } else {
                i + 1
            };
            if self.at(start) != "[" {
                return None;
            }
            let end = (start + 1..self.terms.len()).find(|&j| self.at(j) == "]")? + 1;
            if self.at(end) == "=" {
                if assignments.contains(&self.terms.get(end + 1)?.start) {
                    if !seen.insert(self.terms[end + 1].start)
                        || self.span_text(end + 1, end + 5)? != "DialogControlLastCreated();"
                    {
                        return None;
                    }
                } else if self.span_text(end + 1, end + 3)? == "c_invalidDialogControlId;"
                    && self.containing(i)?[2] == "InitGlobals"
                {
                    initial += 1;
                } else {
                    return None;
                }
                continue;
            }
            if let Some(slots) = literal {
                if end != start + 3
                    || !slots.contains_key(&self.at(start + 1).parse::<usize>().ok()?)
                {
                    return None;
                }
            }
            if kind == BUTTON
                && i >= 4
                && self.span_text(i - 4, i)? == "EventDialogControl()=="
                && self.at(end) == ")"
            {
                if !self.stock_action("EventDialogControl", imports)
                    || !self.stock_action("TriggerAddEventDialogControl", imports)
                    || (literal.is_none() && self.span_text(start, end)? != format!("[{CURSOR}]"))
                {
                    return None;
                }
                let event = self.calls.get(&self.terms[i - 4].start)?;
                if event[3] != "EventDialogControl" || event[4] != 0 {
                    return None;
                }
                self.stock_listener(
                    self.functions.get(offset(&event[2])?)?[2].as_str()?,
                    "c_triggerControlEventTypeClick",
                    triggers,
                )?;
                continue;
            }
            if self.at(end) != "," || self.at(i - 1) != "(" || i < 2 {
                return None;
            }
            let call = self.calls.get(&self.terms[i - 2].start)?;
            let method = call[3].as_str()?;
            if !self.stock_action(method, imports)
                || !matches!(
                    (method, call[4].as_u64()?),
                    (
                        "DialogControlSetVisible"
                            | "DialogControlSetEnabled"
                            | "libNtve_gf_SetDialogItemImage",
                        3
                    ) | ("DialogControlSetSize" | "DialogControlFadeTransparency", 4)
                )
            {
                return None;
            }
        }
        (declared && seen == *assignments && initial == 1).then_some(())
    }

    fn loop_owner(
        &self,
        owner: &str,
        opening: usize,
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
    ) -> Option<String> {
        let origin = owner.strip_prefix('#')?.parse::<usize>().ok()?;
        let line = self.terms[self.position(origin)?].line;
        let opening = self.terms[opening].start;
        if origin >= opening
            || self.calls.get(&origin)?[3] != "DialogCreate"
            || self.calls.get(&origin)?[2] != self.calls.get(&opening)?[2]
        {
            return None;
        }
        for (_, call) in self.calls.range(origin + 1..opening) {
            let name = call[3].as_str()?;
            if !self.stock_action(name, imports) || !super::publisher::decoration(name) {
                return None;
            }
        }
        let mut names = vec![];
        for (name, window) in fixed {
            for (slot, &ln) in &window.slots {
                if ln != line {
                    continue;
                }
                let expr = match slot.as_slice() {
                    [] if !name.contains('[') => name.clone(),
                    [i] if name.ends_with("[i0]") => name.replace("[i0]", &format!("[{i}]")),
                    _ => return None,
                };
                names.push(expr);
            }
        }
        if names.len() != 1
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
        names.pop()
    }

    // A legacy IntLoop cursor is bounded only for the canonical header,
    // a branch-free body, and a matched End in the startup callback.
    pub(super) fn integer_loop(
        &self,
        func: &Value,
        start: usize,
        getter: usize,
        width: usize,
        imports: &Names,
    ) -> Option<(usize, usize, usize, usize)> {
        let i = self.position(start)?;
        let lo = self.at(i + 2).parse::<usize>().ok()?;
        let hi = self.at(i + 4).parse::<usize>().ok()?;
        if lo > hi
            || hi >= width
            || self.span_text(i, i + 7)? != format!("IntLoopBegin({lo},{hi});")
        {
            return None;
        }
        let body = (i + 7..self.terms.len()).find(|&p| self.at(p) == "{")? + 1;
        if self.span_text(i + 7, body)? != "for(;!IntLoopDone();IntLoopStep()){" {
            return None;
        }
        self.init_prefix(func, start, self.terms[i + 7].start, imports)?;
        let end = (body..self.terms.len()).find(|&p| self.at(p) == "}")?;
        if self.span_text(end + 1, end + 5)? != "IntLoopEnd();"
            || self.terms[end].start <= getter
            || self.terms[body..end].iter().any(|t| {
                matches!(
                    t.text,
                    "{" | "if"
                        | "switch"
                        | "?"
                        | "for"
                        | "while"
                        | "break"
                        | "continue"
                        | "return"
                        | "do"
                        | "&&"
                        | "||"
                )
            })
        {
            return None;
        }
        Some((lo, hi, body, end))
    }

    pub(in super::super) fn loop_family(
        &self,
        path: &str,
        width: usize,
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
        triggers: &Value,
    ) -> Option<Recipe> {
        let base = path.strip_suffix("[i0]")?;
        if base.contains('[') || !(1..=256).contains(&width) || imports.contains(root(path)) {
            return None;
        }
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
        let sites = rows(w, "assignmentAxes")
            .filter(|r| r[0] == family)
            .collect::<Vec<_>>();
        let mut looped = sites.iter().filter(|r| r[1].is_null());
        let getter = offset(&looped.next()?[2])?;
        if looped.next().is_some() {
            return None;
        }
        let mut writers = rows(w, "widgetOwners").filter(|r| r[0] == family);
        let first = writers.next()?;
        if first[1] != "Control"
            || writers.any(|v| v != first)
            || rows(w, "widgetOwners").filter(|r| r[0] == family).count() != sites.len()
        {
            return None;
        }
        let owner = first[2].as_str()?;
        let named = !owner.starts_with('#');
        let (&start, site) = self
            .calls
            .range(..getter)
            .rev()
            .find(|(_, r)| r[3] == "IntLoopBegin")?;
        let func = self.functions.get(offset(&site[2])?)?;
        let (lo, hi, body, end) = self.integer_loop(func, start, getter, width, imports)?;
        let i = self.position(start)?;
        let parent = if named {
            if owner.contains('[') || imports.contains(root(owner)) {
                return None;
            }
            owner.to_owned()
        } else {
            self.loop_owner(owner, i, fixed, imports)?
        };
        let expected = if named { owner } else { "DialogLastCreated()" };
        let get = self.position(getter)?;
        let lhs = self.terms[..get].iter().rposition(|v| v.text == ";")? + 1;
        if self.span_text(lhs, get)? != format!("{base}[{CURSOR}]=") {
            return None;
        }
        let mut maker = None;
        let mut anchor = None;
        let mut dimensions = false;
        for (&pos, call) in self.calls.range(start..=self.terms[end + 1].start) {
            let name = call[3].as_str()?;
            if call[2] != site[2] || imports.contains(name) || self.suspended.contains(name) {
                return None;
            }
            if !self.stock_action(name, imports) {
                self.integer_selector(name)?;
                continue;
            }
            if matches!(
                name,
                "IntLoopBegin" | "IntLoopStep" | "IntLoopDone" | "IntLoopEnd"
            ) {
                if self.position(pos)? >= body && self.position(pos)? < end {
                    return None;
                }
                continue;
            }
            if !(super::publisher::decoration(name)
                || matches!(
                    name,
                    "IntLoopCurrentDeprecated"
                        | "DialogControlCreateInPanel"
                        | "libNtve_gf_SetDialogItemImage2"
                        | "libNtve_gf_SetDialogItemImageType"
                        | "libNtve_gf_SetDialogItemDesaturated"
                ))
            {
                return None;
            }
            let p = self.position(pos)?;
            if matches!(name, "DialogControlCreate" | "DialogControlCreateInPanel")
                || name.starts_with("libNtve_gf_CreateDialogItem")
            {
                if pos < getter {
                    maker = Some((p, *call));
                    anchor = None;
                    dimensions = false;
                }
            } else if pos < getter && name == "DialogControlSetSize" {
                dimensions = self.span_text(p + 2, p + 6)? == "DialogControlLastCreated(),";
            } else if pos < getter && name == "DialogControlSetPositionRelative" {
                if anchor.is_some() || call[4] != 7 {
                    return None;
                }
                let args = self
                    .terms
                    .partition_point(|v| v.start < offset(&call[1]).unwrap_or(0));
                if p >= args {
                    return None;
                }
                let s = self.span_text(p + 2, args - 1)?;
                let fields = s.split(',').collect::<Vec<_>>();
                let ["DialogControlLastCreated()", "PlayerGroupAll()", _, target, _, _, _] =
                    fields[..]
                else {
                    return None;
                };
                anchor = Some(anchor_index(target)?);
            }
        }
        let (p, maker) = maker?;
        let stop = (p + 2..get).find(|&j| self.at(j) == ",")?;
        if p < body
            || self.span_text(p + 2, stop)? != expected
            || !matches!(self.at(p - 1), "{" | ";")
        {
            return None;
        }
        let kind = match (maker[3].as_str()?, maker[4].as_u64()?) {
            ("libNtve_gf_CreateDialogItemImage", 12) => IMAGE,
            ("libNtve_gf_CreateDialogItemButton", 9) => BUTTON,
            ("DialogControlCreate", 2)
                if self.at(stop + 1) == IMAGE && dimensions && anchor.is_some() =>
            {
                IMAGE
            }
            _ => return None,
        };
        let mut slots: Slots = (lo..=hi).map(|k| (k, kind)).collect();
        let mut seen = HashSet::from([getter]);
        for r in sites.iter().filter(|r| !r[1].is_null()) {
            if named || anchor.is_some() {
                return None;
            }
            let [index] = r[1].as_array()?.as_slice() else {
                return None;
            };
            let index = index.as_str()?.parse::<usize>().ok()?;
            let at = offset(&r[2])?;
            self.literal_destination(at, &[index])?;
            let origin = owner.strip_prefix('#')?.parse().ok()?;
            if at >= start
                || index >= width
                || self.child_site(origin, at, imports)? != kind
                || slots.insert(index, kind).is_some()
                || !seen.insert(at)
            {
                return None;
            }
        }
        self.loop_consumers(base, &seen, None, kind, triggers, imports)?;
        Some(Recipe {
            parent,
            slots,
            anchor,
            handler: func[2].as_str()?.into(),
            named,
        })
    }
}
