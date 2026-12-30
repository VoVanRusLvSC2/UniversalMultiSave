//! A map helper can create a regular native control. Resolve the factory's
//! parameter roles and the actual dialog at each call before trusting the
//! LastCreated cursor. A panel argument used only in comparisons is a borrow.
use super::{children::Slots, declaration, offset, root, rows, Index, Names, Value, Window};
use std::collections::{BTreeMap, HashSet};

mod captions;
mod uses;

const LABEL: &str = "c_triggerControlTypeLabel";

const IMAGE: &str = "c_triggerControlTypeImage";
const SLIDER: &str = "c_triggerControlTypeSlider";
const CHECK: &str = "c_triggerControlTypeCheckBox";
const EDIT: &str = "c_triggerControlTypeEditBox";
const PANEL: &str = "c_triggerControlTypePanel";
const CURSOR: &str = "IntLoopCurrentDeprecated()";

impl Index<'_> {
    // Only the dialog and kind parameters reach DialogControlCreate.
    // Every subsequent effect targets the new control. A relative setter,
    // a second allocation or any use of the panel as a handle is an escape.
    fn wrapped_factory(&self, site: &Value, imports: &Names) -> Option<bool> {
        let method = site[3].as_str()?;
        let mut defs = self.functions.iter().filter(|f| f[2] == method);
        let f = defs.next()?;
        let start = offset(&f[0])?;
        let end = offset(&f[1])?;
        let at = self.position(start)?;
        if defs.next().is_some()
            || imports.contains(method)
            || at == 0
            || self.at(at - 1) != "void"
            || self.at(at + 1) != "("
            || start >= end
        {
            return None;
        }
        let mut params = vec![];
        let mut i = at + 2;
        loop {
            if !matches!(self.at(i), "int" | "fixed")
                || self.at(i + 1).starts_with("c_")
                || params.contains(&self.at(i + 1))
            {
                return None;
            }
            params.push(self.at(i + 1));
            if self.at(i + 2) == ")" {
                break;
            }
            if self.at(i + 2) != "," {
                return None;
            }
            i += 3;
        }
        let mut calls = self.calls.range(start..end);
        let (&first, ctor) = calls.next()?;
        if self.position(first)? != i + 4
            || self.at(i + 3) != "{"
            || ctor[3] != "DialogControlCreate"
            || ctor[4] != 2
            || !self.stock_action("DialogControlCreate", imports)
        {
            return None;
        }
        // Infer the two factory shapes from the constructor operands.
        // Parameter names, the number of geometry arguments and the helper
        // names are irrelevant to ownership.
        let body = i + 4;
        let panel = self.at(body + 4) == PANEL;
        let (dialog, kind) = if panel {
            (*params.first()?, PANEL)
        } else if params.len() >= 3 {
            (params[1], params[0])
        } else {
            return None;
        };
        let handles = if panel { 1 } else { 3 };
        if offset(&site[4])? != params.len()
            || (0..handles).any(|n| self.at(at + 2 + n * 3) != "int")
            || self.span_text(body, body + 7)? != format!("DialogControlCreate({dialog},{kind});")
        {
            return None;
        }
        let limit = self.terms.partition_point(|t| t.start < end);
        let mut depth = 0usize;
        let mut position = false;
        let mut size = false;
        for j in body + 7..limit {
            match self.at(j) {
                "{" => depth += 1,
                "}" if j + 1 == limit => {}
                "}" => depth = depth.checked_sub(1)?,
                "if" | "else" | "(" | ")" | "," | ";" | "&&" | ">" | "!=" | "-" => {}
                n if n.parse::<i32>().is_ok() || n == "false" => {}
                n if n.starts_with("c_anchor") && self.at(j + 1) != "(" && !imports.contains(n) => {
                }
                n if !panel && n == params[2] && matches!(self.at(j + 1), ">" | "!=") => {}
                n if params[handles..].contains(&n) && self.at(j + 1) != "(" => {}
                name if self.at(j + 1) == "(" && self.stock_action(name, imports) => {
                    let call = self.calls.get(&self.terms[j].start)?;
                    match (name, offset(&call[4])?) {
                        ("DialogControlLastCreated" | "PlayerGroupAll", 0) | ("FixedToInt", 1) => {}
                        ("DialogControlSetPosition", 5) | ("DialogControlSetSize", 4) => {
                            if !matches!(self.at(j - 1), ";" | "}" | "{")
                                || self.span_text(j + 2, j + 10)?
                                    != "DialogControlLastCreated(),PlayerGroupAll(),"
                            {
                                return None;
                            }
                            if depth == 0 {
                                position |= name == "DialogControlSetPosition";
                                size |= name == "DialogControlSetSize";
                            }
                        }
                        ("libNtve_gf_SetDialogItemImageType2", 3)
                            if self.span_text(j + 2, j + 12)?
                                == "DialogControlLastCreated(),false,PlayerGroupAll())" => {}
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        (position && size && depth == 0).then_some(panel)
    }

    // The projected scalar certificate comes from the same route that owns
    // the window. An array owner instead needs its exact retained cell.
    fn wrapped_owner(
        &self,
        parent: &str,
        alias: &str,
        maker: usize,
        fixed: &BTreeMap<String, Window>,
        named: Option<&str>,
        imports: &Names,
    ) -> Option<()> {
        if imports.contains(root(parent)) {
            return None;
        }
        let f = self.functions.get(offset(&self.calls.get(&maker)?[2])?)?;
        let handler = f[2].as_str()?;
        let start = self.position(offset(&f[0])?)?;
        let pos = self.position(maker)?;
        let mut origin = None;
        let creator = if let Some((base, axis)) = parent.split_once('[') {
            let slot = axis.strip_suffix(']')?.parse::<usize>().ok()?;
            let line = *fixed.get(&format!("{base}[i0]"))?.slots.get(&vec![slot])?;
            let mut candidates = self.calls.iter().filter(|(p, r)| {
                self.position(**p)
                    .is_some_and(|j| self.terms[j].line == line)
                    && (r[3] == "DialogCreate"
                        || r[3]
                            .as_str()
                            .is_some_and(|name| self.functions.iter().any(|def| def[2] == name)))
            });
            let (&p, call) = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            self.direct_factory(call[3].as_str()?, imports)?;
            origin = Some(p);
            self.functions.get(offset(&call[2])?)?[2].as_str()?
        } else {
            named?
        };
        if let Some(raw) = alias.strip_prefix('#') {
            let from = raw.parse::<usize>().ok()?;
            if origin != Some(from) || creator != handler || from >= maker {
                return None;
            }
            self.startup_event(handler, false, imports)?;
            for (_, call) in self.calls.range(from + 1..maker) {
                let name = call[3].as_str()?;
                if self.stock_action(name, imports) {
                    if !(super::publisher::decoration(name)
                        || name == "libNtve_gf_SetDialogItemImageType")
                    {
                        return None;
                    }
                } else {
                    self.wrapped_factory(call, imports)?;
                }
            }
        } else {
            if !self.initializes_before(creator, handler, imports) {
                return None;
            }
            // Bind an int local once in straight-line code. Reject even a
            // conditional replacement or arithmetic update before the call.
            let mut local = false;
            let mut bound = false;
            // Check the whole body. A write after the getter in a loop
            // would change the owner on the next iteration.
            let stop = offset(&f[1])?;
            for i in start + 1..self.terms.partition_point(|t| t.start < stop) {
                if self.at(i) != alias {
                    continue;
                }
                match (self.at(i - 1), self.at(i + 1)) {
                    ("int", ";") if !local => local = true,
                    (";", "=") if local && !bound => {
                        let stop = (i + 2..pos).find(|j| self.at(*j) == ";")?;
                        if self.span_text(i + 2, stop)? != parent
                            || (start + 9..i).any(|k| {
                                matches!(
                                    self.at(k),
                                    "{" | "}"
                                        | "if"
                                        | "for"
                                        | "while"
                                        | "switch"
                                        | "?"
                                        | "&&"
                                        | "||"
                                )
                            })
                        {
                            return None;
                        }
                        bound = true;
                    }
                    ("(" | ",", ",") if bound => {
                        let panel = self.at(i - 1) == "(";
                        let at = i.checked_sub(if panel { 2 } else { 4 })?;
                        let site = self.calls.get(&self.terms[at].start)?;
                        if self.wrapped_factory(site, imports)? != panel {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
            if !bound {
                return None;
            }
        }
        Some(())
    }

    fn bounded_publication(
        &self,
        f: &Value,
        maker: usize,
        getter: usize,
        index: &str,
        imports: &Names,
    ) -> Option<std::ops::RangeInclusive<usize>> {
        if let Ok(i) = index.parse::<usize>() {
            self.init_prefix(f, maker, getter, imports)?;
            return Some(i..=i);
        }
        let (&start, call) = self
            .calls
            .range(..maker)
            .rev()
            .find(|(_, c)| c[3] == "IntLoopBegin")?;
        let lo = self.position(start)?;
        let (a, b, body, end) = self.integer_loop(f, start, getter, 256, imports)?;
        if call[4] != 2 || self.terms[body].start > maker {
            return None;
        }
        for (_, site) in self.calls.range(start..=self.terms[end + 1].start) {
            let name = site[3].as_str()?;
            if self.stock_action(name, imports) {
                if !(matches!(
                    name,
                    "IntLoopBegin"
                        | "IntLoopStep"
                        | "IntLoopDone"
                        | "IntLoopEnd"
                        | "IntLoopCurrentDeprecated"
                        | "libNtve_gf_SetDialogItemChecked"
                ) || super::publisher::decoration(name))
                {
                    return None;
                }
                if matches!(
                    name,
                    "IntLoopBegin" | "IntLoopStep" | "IntLoopDone" | "IntLoopEnd"
                ) && offset(&site[0])? >= self.terms[body].start
                    && offset(&site[0])? < self.terms[end].start
                {
                    return None;
                }
            } else {
                self.wrapped_factory(site, imports)?;
            }
        }
        let delta = if index == CURSOR {
            0
        } else {
            let k = self.at(body + 7).parse::<usize>().ok()?;
            if self.span_text(body, self.position(maker)?)? != format!("{index}=({CURSOR}+{k});")
                || !(self.position(offset(&f[0])?)?..lo).any(|j| {
                    self.at(j) == "int" && self.at(j + 1) == index && self.at(j + 2) == ";"
                })
            {
                return None;
            }
            k
        };
        Some(a.checked_add(delta)?..=b.checked_add(delta)?)
    }
}

impl Index<'_> {
    // All publications for one declaration must agree. Intervening property
    // writes are safe only on the current control and only if journaled.
    fn published_kind(
        &self,
        maker: usize,
        getter: usize,
        alias: &str,
        imports: &Names,
    ) -> Option<&'static str> {
        let call = self.calls.get(&maker)?;
        let panel = self.wrapped_factory(call, imports)?;
        let at = self.position(maker)?;
        let owner = if alias.starts_with('#') {
            "DialogLastCreated()"
        } else {
            alias
        };
        let dialog = at + if panel { 2 } else { 4 };
        let stop = dialog + if alias.starts_with('#') { 3 } else { 1 };
        if maker >= getter
            || self.span_text(dialog, stop)? != owner
            || self.at(stop) != ","
            || !matches!(self.at(at - 1), "{" | ";" | "}")
        {
            return None;
        }
        let kind = if panel {
            PANEL
        } else if self.at(at + 3) == "," {
            match self.at(at + 2) {
                IMAGE => IMAGE,
                SLIDER => SLIDER,
                CHECK => CHECK,
                EDIT => EDIT,
                _ => return None,
            }
        } else {
            return None;
        };
        let mut range = 0;
        for (&p, site) in self.calls.range(maker + 1..getter) {
            let name = site[3].as_str()?;
            if !self.stock_action(name, imports) {
                return None;
            }
            match (name, offset(&site[4])?) {
                (
                    "IntLoopCurrentDeprecated"
                    | "DialogLastCreated"
                    | "DialogControlLastCreated"
                    | "PlayerGroupAll",
                    0,
                ) => continue,
                ("libNtve_gf_SetDialogItemImage" | "libNtve_gf_SetDialogItemImageType", 3)
                    if kind == IMAGE => {}
                ("libNtve_gf_SetDialogItemStyle", 3) if kind == EDIT => {}
                ("libNtve_gf_SetDialogItemMinimumValue", 3) if kind == SLIDER => range |= 1,
                ("libNtve_gf_SetDialogItemMaximumValue", 3) if kind == SLIDER => range |= 2,
                ("libNtve_gf_SetDialogItemCurrentValue", 3) if kind == SLIDER => range |= 4,
                _ => return None,
            }
            let j = self.position(p)?;
            if self.at(j - 1) != ";"
                || self.span_text(j + 2, j + 6)? != "DialogControlLastCreated(),"
            {
                return None;
            }
        }
        let pub_at = self.position(getter)?;
        let after = self
            .terms
            .partition_point(|t| t.start < offset(&call[1]).unwrap_or_default());
        if self.at(after) != ";"
            || after >= pub_at
            || self.terms[after + 1..pub_at]
                .iter()
                .filter(|v| v.text == "=")
                .count()
                != 1
        {
            return None;
        }
        (kind != SLIDER || range == 7).then_some(kind)
    }

    pub(in super::super) fn wrapped_controls(
        &self,
        (path, width): (&str, usize),
        parent: &str,
        fixed: &BTreeMap<String, Window>,
        named: Option<&str>,
        imports: &Names,
        triggers: &Value,
    ) -> Option<Slots> {
        let family = declaration(path);
        let w = self.widgets;
        if !(1..=256).contains(&width)
            || imports.contains(root(path))
            || ["invalidWrites", "destroyed"]
                .iter()
                .any(|key| rows(w, key).any(|s| s == &family))
            || ["widgetRetirements", "unprovenGetters"]
                .iter()
                .any(|key| rows(w, key).any(|s| s[0] == family))
        {
            return None;
        }
        let mut slots = Slots::new();
        let mut getters = HashSet::new();
        for row in rows(w, "helperControls").filter(|r| r[0] == family) {
            let alias = row[3].as_str()?;
            let maker = offset(&row[4])?;
            let getter = offset(&row[5])?;
            let call = self.calls.get(&maker)?;
            let got = self.calls.get(&getter)?;
            let f = self.functions.get(offset(&call[2])?)?;
            let handler = f[2].as_str()?;
            if call[3] != row[1]
                || got[2] != call[2]
                || got[3] != "DialogControlLastCreated"
                || got[4] != 0
                || handler != row[6]
                || !getters.insert(getter)
                || !self.stock_action("DialogControlLastCreated", imports)
                || rows(w, "registrations")
                    .filter(|r| r[0] == family && r[1] == "Control" && r[2] == row[5])
                    .count()
                    != 1
            {
                return None;
            }
            let kind = self.published_kind(maker, getter, alias, imports)?;
            let owner_slot = if kind == PANEL { 1 } else { 2 };
            if offset(&row[2])? != owner_slot || imports.contains(kind) {
                return None;
            }
            self.wrapped_owner(parent, alias, maker, fixed, named, imports)?;
            let get = self.position(getter)?;
            let lhs = self.terms[..get].iter().rposition(|v| v.text == ";")? + 1;
            let name = self.span_text(lhs, get.checked_sub(1)?)?;
            let index = if let Some(base) = path.strip_suffix("[i0]") {
                if kind == PANEL {
                    return None;
                }
                name.strip_prefix(base)?
                    .strip_prefix('[')?
                    .strip_suffix(']')?
            } else if name == path && width == 1 {
                "0"
            } else {
                return None;
            };
            for slot in self.bounded_publication(f, maker, getter, index, imports)? {
                if slot >= width || slots.insert(slot, kind).is_some() {
                    return None;
                }
            }
            self.cursor_tail(getter, kind, imports)?;
        }
        let &kind = slots.values().next()?;
        if slots.values().any(|&v| v != kind)
            || rows(w, "registrations").filter(|r| r[0] == family).count() != getters.len()
        {
            return None;
        }
        self.wrapped_uses(path, kind, &getters, triggers, imports)?;
        Some(slots)
    }
}
