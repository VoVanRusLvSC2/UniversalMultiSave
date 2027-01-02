//! A single window and button can be published by two separate active-seat
//! loops. Neither loop is a literal assignment. Rebuild the exact two edges
//! from the original calls, then close every read and write of the group.
use super::{offset, rows, Index, Names, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(in super::super) struct Group {
    pub(in super::super) window: String,
    pub(in super::super) button: String,
    pub(in super::super) slots: BTreeMap<String, BTreeMap<usize, &'static str>>,
}

const CHECK: &str = "c_triggerControlTypeCheckBox";
const IMAGE: &str = "c_triggerControlTypeImage";
const EDIT: &str = "c_triggerControlTypeEditBox";
const BUTTON: &str = "c_triggerControlTypeButton";

impl Index<'_> {
    pub(super) fn eat(&self, mut i: usize, pattern: &str) -> Option<usize> {
        for word in ums_galaxy::tokens(pattern) {
            if self.at(i) != word.ok()?.text {
                return None;
            }
            i += 1;
        }
        Some(i)
    }
    pub(super) fn statement_end(&self, i: usize, name: &str, n: u64) -> Option<usize> {
        let c = self.calls.get(&self.terms.get(i)?.start)?;
        if c[3] != name || c[4] != n {
            return None;
        }
        let end = offset(&c[1])?;
        let j = self.terms.partition_point(|t| t.start < end);
        (j > i && self.at(j) == ";" && self.terms[j - 1].end == end).then_some(j + 1)
    }
    pub(super) fn active_loop(&self, i: usize) -> Option<(&str, &str, usize)> {
        let group = self.at(i);
        let k = self.eat(i, &format!("{group}=PlayerGroupActive();"))?;
        let var = self.at(k);
        if group == var
            || [i, k]
                .iter()
                .any(|&p| self.terms[p].kind != ums_galaxy::Kind::Name)
        {
            return None;
        }
        let advance = format!("{var}=PlayerGroupNextPlayer({group},{var});");
        let at = self.eat(
            k,
            &format!("{var}=-1;while(true){{{advance}if({var}<0){{break;}}"),
        )?;
        Some((group, var, at))
    }

    fn active_publication(&self, i: usize, getter: &str) -> Option<(String, usize, usize)> {
        let (group, var, at) = self.active_loop(i)?;
        let name = self.at(at);
        if [group, var].contains(&name) {
            return None;
        }
        let stop = self.eat(at, &format!("{name}[{var}]={getter}();}}"))?;
        let pos = self.terms[at + 5].start;
        if self.calls.get(&pos)?[3] != getter || self.calls.get(&pos)?[4] != 0 {
            return None;
        }
        Some((name.into(), at, stop))
    }

    // Recovery can classify event exclusions, native getters, active loops
    // and their field uses as escapes. Accept only the actual use sites below.
    fn active_uses(
        &self,
        base: &str,
        kind: &str,
        writes: &BTreeSet<usize>,
        slots: Option<&BTreeMap<usize, &'static str>>,
        imports: &Names,
        triggers: &Value,
    ) -> Option<()> {
        let dialog = kind == "Dialog";
        let scalar = kind == EDIT;
        let family = if scalar {
            base.to_owned()
        } else {
            format!("{base}[]")
        };
        let sentinel = if dialog {
            "c_invalidDialogId"
        } else {
            "c_invalidDialogControlId"
        };
        if imports.contains(base)
            || rows(self.widgets, "destroyed").any(|r| r == &family)
            || rows(self.widgets, "widgetRetirements").any(|r| r[0] == family)
        {
            return None;
        }
        let mut declared = false;
        let mut initialized = false;
        let mut listeners = BTreeSet::new();
        let mut edges = BTreeSet::new();
        for (i, _) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == base)
        {
            if i < 2 || self.at(i - 1) == "." {
                return None;
            }
            if self.at(i + 1) == ";" && self.containing(i).is_none() {
                if declared
                    || !(scalar && self.at(i - 1) == "int" || !scalar && self.at(i - 1) == "]")
                {
                    return None;
                }
                declared = true;
                continue;
            }
            if writes.contains(&i) {
                let getter = i + if scalar { 2 } else { 5 };
                if !edges.insert(self.terms[getter].start) {
                    return None;
                }
                continue;
            }
            let end = if scalar {
                i + 1
            } else {
                if self.at(i + 1) != "[" {
                    return None;
                }
                let close = (i + 2..self.terms.len()).find(|&j| self.at(j) == "]")?;
                if self.terms[i + 2..close]
                    .iter()
                    .any(|t| matches!(t.text, "[" | ";" | "="))
                {
                    return None;
                }
                close + 1
            };
            if self.at(end) == "=" {
                if initialized
                    || self.containing(i)?[2] != "InitGlobals"
                    || self.at(end + 1) != sentinel
                    || self.at(end + 2) != ";"
                {
                    return None;
                }
                initialized = true;
                continue;
            }
            if let Some(cells) = slots.filter(|_| !scalar) {
                if end != i + 4 || cells.get(&self.at(i + 2).parse::<usize>().ok()?) != Some(&kind)
                {
                    return None;
                }
            }
            if matches!(kind, BUTTON | CHECK)
                && i >= 4
                && self.eat(i - 4, "EventDialogControl()") == Some(i - 1)
                && matches!(self.at(i - 1), "==" | "!=")
                && self.at(end) == ")"
            {
                if kind == BUTTON && self.eat(i + 1, "[EventPlayer()]") != Some(end) {
                    return None;
                }
                let cb = self.containing(i)?[2].as_str()?;
                let event = if kind == BUTTON || self.at(i - 1) == "!=" {
                    "c_triggerControlEventTypeClick"
                } else {
                    "c_triggerControlEventTypeChecked"
                };
                listeners.insert((cb, event));
                continue;
            }
            if self.at(i - 1) != "(" || self.at(end) != "," {
                return None;
            }
            let method = self.at(i - 2);
            let count = match (kind, method) {
                ("Dialog", "DialogSetVisible")
                | (IMAGE | CHECK, "DialogControlSetEnabled")
                | (EDIT, "DialogControlSetVisible") => 3,
                (CHECK, "libNtve_gf_DialogItemIsChecked")
                | (EDIT, "libNtve_gf_DialogItemEditValue") => 2,
                _ => return None,
            };
            if imports.contains(method)
                || self.functions.iter().any(|f| f[2] == method)
                || self.calls.get(&self.terms[i - 2].start)?[4] != count
            {
                return None;
            }
        }
        if !initialized || !declared || edges.len() != writes.len() {
            return None;
        }
        if slots.is_some() {
            let mut sites = rows(self.widgets, "assignmentAxes")
                .filter(|r| r[0] == family)
                .map(|r| offset(&r[2]))
                .collect::<Option<Vec<_>>>()?;
            sites.sort_unstable();
            if sites.into_iter().ne(edges) {
                return None;
            }
        }
        for (callback, event) in listeners {
            self.stock_listener(callback, event, triggers)?;
        }
        Some(())
    }
    pub(in super::super) fn active_groups(&self, imports: &Names, triggers: &Value) -> Vec<Group> {
        if [
            "EventDialogControl",
            "EventPlayer",
            "TriggerAddEventDialogControl",
            "TriggerCreate",
        ]
        .iter()
        .any(|n| imports.contains(*n) || self.functions.iter().any(|f| f[2] == *n))
        {
            return vec![];
        }
        self.calls
            .iter()
            .filter(|(_, c)| c[3] == "DialogCreate")
            .filter_map(|(&pos, c)| self.active_group(pos, c, imports, triggers))
            .collect()
    }
    fn active_group(
        &self,
        pos: usize,
        c: &Value,
        imports: &Names,
        triggers: &Value,
    ) -> Option<Group> {
        let f = self.functions.get(offset(&c[2])?)?;
        let start = self.position(pos)?;
        let k = self.statement_end(start, "DialogCreate", 6)?;
        let i=self.eat(k,"DialogSetFullscreen(DialogLastCreated(),true);DialogSetImageVisible(DialogLastCreated(),false);")?;
        let (window, w, j) = self.active_publication(i, "DialogLastCreated")?;
        let k = self.statement_end(j, "libNtve_gf_CreateDialogItemButton", 9)?;
        self.eat(j, "libNtve_gf_CreateDialogItemButton(DialogLastCreated(),")?;
        let (button, b, from) = self.active_publication(k, "DialogControlLastCreated")?;
        self.init_prefix(f, pos, self.terms[i].start, imports)?;
        let handler = f[2].as_str()?;
        self.startup_event(handler, false, imports)?;
        let mut broadcasts = rows(self.widgets, "broadcasts").filter(|r| r["name"] == button);
        let item = broadcasts.next()?;
        if broadcasts.next().is_some()
            || item["chain"][0] != handler
            || item["kind"] != BUTTON
            || offset(&item["start"])? != self.terms[b + 5].start
            || offset(&item["capture"])? != self.terms[k - 1].end
        {
            return None;
        }
        self.active_uses(
            &window,
            "Dialog",
            &BTreeSet::from([w]),
            None,
            imports,
            triggers,
        )?;
        self.active_uses(
            &button,
            BUTTON,
            &BTreeSet::from([b]),
            None,
            imports,
            triggers,
        )?;
        trace!("active startup pair {window} / {button}");
        let (&stop, next) = self
            .calls
            .range(pos + 1..)
            .find(|(_, c)| c[3] == "DialogCreate")?;
        if next[2] != c[2] || stop <= self.terms[from - 1].end {
            return None;
        }
        for (&call_pos, site) in self.calls.range(pos..stop) {
            let name = site[3].as_str()?;
            if (name == "Wait"
                && self
                    .position(call_pos)
                    .is_none_or(|i| i == 0 || !matches!(self.at(i - 1), ";" | "}")))
                || imports.contains(name)
                || self.functions.iter().any(|f| f[2] == name)
                || !matches!(
                    name,
                    "DialogCreate"
                        | "DialogSetFullscreen"
                        | "DialogSetImageVisible"
                        | "DialogLastCreated"
                        | "DialogControlLastCreated"
                        | "PlayerGroupActive"
                        | "PlayerGroupNextPlayer"
                        | "PlayerGroupAll"
                        | "PlayerGroupSingle"
                        | "StringExternal"
                        | "StringToText"
                        | "Color"
                        | "ColorWithAlpha"
                        | "libNtve_gf_CreateDialogItemButton"
                        | "libNtve_gf_CreateDialogItemLabel"
                        | "libNtve_gf_CreateDialogItemImage"
                        | "libNtve_gf_CreateDialogItemCheckBox"
                        | "DialogControlCreate"
                        | "DialogControlSetPosition"
                        | "DialogControlSetSize"
                        | "DialogControlSetVisible"
                        | "DialogControlSetEnabled"
                        | "Wait"
                )
            {
                return None;
            }
        }
        let end = self.position(stop)?;
        if self.at(end - 1) != ";" {
            return None;
        }
        let slots = self.active_children(from, end, imports, triggers)?;
        Some(Group {
            window,
            button,
            slots,
        })
    }
}

impl Index<'_> {
    // Only decorative stock images may intervene after suspension. No child
    // relies on LastCreated surviving Wait: runtime checks rejoin each actual
    // native parent to the pre-wait group before capture and before restore.
    fn decorations(&self, i: usize) -> Option<usize> {
        let (_, var, mut j) = self.active_loop(i)?;
        while self.at(j) == "if" {
            // Both literal forms are emitted by the editor. Do not admit
            // a dynamic predicate, even if both image branches look alike.
            j = match self.at(j + 2) {
                literal @ ("true" | "false") => self.eat(j, &format!("if({literal}){{"))?,
                "(" => {
                    let left = self.at(j + 3);
                    let right = self.at(j + 5);
                    if !matches!(left, "true" | "false") || !matches!(right, "true" | "false") {
                        return None;
                    }
                    self.eat(j, &format!("if(({left}=={right})){{"))?
                }
                _ => return None,
            };
            for branch in 0..2 {
                if branch == 1 {
                    j = self.eat(j, "else{")?;
                }
                self.eat(j, "libNtve_gf_CreateDialogItemImage(DialogLastCreated(),")?;
                j = self.statement_end(j, "libNtve_gf_CreateDialogItemImage", 12)?;
                j=self.eat(j,&format!("DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupSingle({var}),true);}}"))?;
            }
        }
        self.eat(j, "}")
    }
    fn active_children(
        &self,
        mut i: usize,
        end: usize,
        imports: &Names,
        triggers: &Value,
    ) -> Option<BTreeMap<String, BTreeMap<usize, &'static str>>> {
        let mut by_field = BTreeMap::<String, BTreeMap<usize, &'static str>>::new();
        let mut writes = BTreeMap::<String, BTreeSet<usize>>::new();
        let mut waited = false;
        while i < end {
            let maker = self.at(i);
            let (kind, n) = match maker {
                "libNtve_gf_CreateDialogItemImage" => (IMAGE, 12),
                "libNtve_gf_CreateDialogItemCheckBox" => (CHECK, 8),
                "DialogControlCreate" => {
                    self.eat(
                        i,
                        "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);",
                    )?;
                    (EDIT, 2)
                }
                "libNtve_gf_CreateDialogItemLabel" => {
                    self.eat(i, "libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),")?;
                    i = self.statement_end(i, maker, 10)?;
                    continue;
                }
                "Wait" if !waited && writes.is_empty() => {
                    if self
                        .at(i + 2)
                        .parse::<f64>()
                        .ok()
                        .is_none_or(|v| !v.is_finite() || v <= 0.0)
                        || self.eat(i + 3, ",c_timeGame);").is_none()
                    {
                        return None;
                    }
                    waited = true;
                    i = self.statement_end(i, maker, 2)?;
                    if self.at(i + 2) == "PlayerGroupActive" {
                        i = self.decorations(i)?;
                    }
                    continue;
                }
                "DialogControlSetEnabled"
                | "DialogControlSetVisible"
                | "DialogControlSetSize"
                | "DialogControlSetPosition"
                    if !writes.is_empty() =>
                {
                    let arity = match maker {
                        "DialogControlSetPosition" => 5,
                        "DialogControlSetSize" => 4,
                        _ => 3,
                    };
                    if self.at(i + 2) != "DialogControlLastCreated"
                        && !writes.contains_key(self.at(i + 2))
                    {
                        return None;
                    }
                    i = self.statement_end(i, maker, arity)?;
                    continue;
                }
                _ => {
                    trace!(
                        "unresolved group statement {maker} at {}",
                        self.terms[i].line
                    );
                    return None;
                }
            };
            self.eat(i, &format!("{maker}(DialogLastCreated(),"))?;
            i = self.statement_end(i, maker, n)?;
            if let Some(next) = self.eat(
                i,
                "DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),false);",
            ) {
                i = next
            }
            let base = self.at(i);
            let (cell, eq) = if kind == EDIT {
                (0, i + 1)
            } else {
                let cell = self.at(i + 2).parse::<usize>().ok()?;
                (cell, self.eat(i, &format!("{base}[{cell}]"))?)
            };
            let after = self.eat(eq, "=DialogControlLastCreated();")?;
            if by_field
                .entry(base.into())
                .or_default()
                .insert(cell, kind)
                .is_some()
            {
                return None;
            }
            writes.entry(base.into()).or_default().insert(i);
            i = after;
        }
        if i != end || by_field.is_empty() {
            return None;
        }
        let mut slots = BTreeMap::new();
        for (base, cells) in by_field {
            let kind = *cells.values().next()?;
            if cells.values().any(|k| *k != kind) {
                return None;
            }
            self.active_uses(&base, kind, &writes[&base], Some(&cells), imports, triggers)?;
            let path = if kind == EDIT {
                base
            } else {
                format!("{base}[i0]")
            };
            slots.insert(path, cells);
        }
        Some(slots)
    }
}
