//! Bounded record builders. Expand only the proof, never the map's loop.
//! The chronological journal needs concrete addresses in publication order,
//! while normal transfers keep one field and one key prefix per array.
mod grid;
mod literal;
#[cfg(test)]
mod tests;
use super::{Graph, Index};
use crate::{
    keys::binding_key,
    observers::TARGETS,
    transfer::{Names, Routes},
};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, PartialEq)]
pub struct Roster {
    pub cells: Vec<(String, String, String)>,
    pub fields: BTreeMap<String, usize>,
}

pub fn address(name: &str) -> (String, String) {
    if let Some((base, n)) = name.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
        if let Some((root, i)) = base.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
            let field = format!("{root}[i0][i1]");
            let key = format!("{}_{i}_{n}", binding_key(&field, "Control"));
            return (field, key);
        }
        let field = format!("{base}[i0]");
        let key = format!("{}_{n}", binding_key(&field, "Control"));
        (field, key)
    } else {
        (name.into(), binding_key(name, "Control"))
    }
}

fn normal(w: &str) -> &str {
    let n = w.strip_prefix("UMSX_").unwrap_or(w);
    if n == "Fade" || n == "DialogControlFadeTransparency" {
        "DialogControlFadeTransparency"
    } else if TARGETS.contains(&n) {
        n
    } else {
        w
    }
}

fn kind(name: &str) -> Option<&'static str> {
    match name.strip_prefix("libNtve_gf_CreateDialogItem")? {
        "Button" => Some("c_triggerControlTypeButton"),
        "Label" => Some("c_triggerControlTypeLabel"),
        "Image" => Some("c_triggerControlTypeImage"),
        _ => None,
    }
}

fn scalar(n: &str) -> Option<usize> {
    let x = n.parse::<usize>().ok()?;
    (x.to_string() == n).then_some(x)
}

fn cell(lhs: &[&str], var: &str, i: usize) -> Option<String> {
    let end = lhs.iter().position(|&w| w == "[").unwrap_or(lhs.len());
    if !matches!(&lhs[..end], [_, ".", _]) {
        return None;
    }
    let base = lhs[..end].concat();
    let n = match &lhs[end..] {
        [] => return Some(base),
        ["[", v, "]"] if *v == var => i,
        ["[", n, "]"] => scalar(n)?,
        ["[", "(", v, "-", n, ")", "]"] if *v == var => i.checked_sub(scalar(n)?)?,
        _ => return None,
    };
    (n < 64).then(|| format!("{base}[{n}]"))
}

// Only deterministic stock constructors and their own property writes can be
// replayed. A call hidden inside an argument must also be side-effect free.
fn segment(
    mut words: &[&str],
    parent: &str,
    var: &str,
    i: usize,
    local: &str,
    out: &mut Roster,
) -> Option<()> {
    let mut pending = None;
    while !words.is_empty() {
        let end = words.iter().position(|&w| w == ";")?;
        let stmt = &words[..end];
        words = &words[end + 1..];
        if let Some(target) = stmt.strip_suffix(&["=", "DialogControlLastCreated", "(", ")"]) {
            let name = cell(target, var, i)?;
            let (field, key) = address(&name);
            let count = out.fields.entry(field).or_default();
            if let Some((_, n)) = name.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
                if scalar(n)? != *count {
                    return None;
                }
            } else if *count != 0 {
                return None;
            }
            *count += 1;
            out.cells.push((name, pending.take()?, key));
            continue;
        }
        if pending.is_some() {
            return None;
        }
        if let [v, "+", "=", n] = stmt {
            if *v != local || var.is_empty() || scalar(n).is_none() {
                return None;
            }
            continue;
        }
        let [name, "(", args @ .., ")"] = stmt else {
            return None;
        };
        let first = args.iter().position(|&w| w == ",")?;
        if let Some(k) = kind(name) {
            if args[..first] != ["DialogLastCreated", "(", ")"] {
                return None;
            }
            pending = Some(k.to_owned());
        } else if matches!(
            *name,
            "DialogSetImage" | "DialogSetImageVisible" | "DialogSetVisible"
        ) {
            if args[..first] != ["DialogLastCreated", "(", ")"] {
                return None;
            }
        } else if matches!(
            *name,
            "DialogControlFadeTransparency"
                | "libNtve_gf_SetDialogItemColor"
                | "libNtve_gf_SetDialogItemText"
                | "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImage2"
                | "libNtve_gf_SetDialogItemImageType"
        ) {
            if out.cells.is_empty()
                || (args[..first] != ["DialogControlLastCreated", "(", ")"]
                    && !out
                        .cells
                        .iter()
                        .any(|(path, ..)| *path == args[..first].concat()))
            {
                return None;
            }
        } else {
            return None;
        }
        for &token in &args[first..] {
            if token != local
                && token != var
                && !token.starts_with("c_")
                && !token.starts_with('"')
                && !token.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && !matches!(
                    token,
                    "(" | ")"
                        | ","
                        | "-"
                        | "true"
                        | "false"
                        | "PlayerGroupAll"
                        | "StringToText"
                        | "StringExternal"
                        | "Color"
                        | "ColorWithAlpha"
                )
            {
                return None;
            }
        }
    }
    (pending.is_none() && !out.cells.iter().any(|(id, ..)| id == parent)).then_some(())
}

struct Factory<'a> {
    prefix: Vec<&'a str>,
    body: Vec<&'a str>,
    tail: Vec<&'a str>,
    local: &'a str,
    value: &'a str,
    var: &'a str,
    bound: &'a str,
    top: &'a str,
    roster: Roster,
}

pub(crate) fn unguard<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    // Remove only the compiler's checked constructor wrappers.
    let mut w = Vec::new();
    let mut at = 0;
    while at < words.len() {
        if words[at] != "if" {
            w.push(normal(words[at]));
            at += 1;
            continue;
        }
        let ["if", "(", name, "(", ..] = &words[at..] else {
            return None;
        };
        if !matches!(normal(name), "DialogCreate" | "DialogControlCreate")
            && kind(normal(name)).is_none()
        {
            return None;
        }
        let pos = at + words[at..].iter().position(|&s| s == "<=")?;
        let ["<=", "0", ")", "{", "DataTableSetString", "(", "true", ",", "\"UMS.VerifyError\"", ",", msg, ")", ";", "return", ";", "}", ..] =
            &words[pos..]
        else {
            return None;
        };
        if !msg.starts_with("\"Widget constructor failed ") {
            return None;
        }
        w.extend(words[at + 2..pos].iter().map(|s| normal(s)));
        w.push(";");
        at = pos + 16;
    }
    Some(w)
}

// A replayable record builder must publish the new window immediately.
// Both dense and sparse loops use the same test for constant geometry.
fn dialog_start<'s, 'a>(
    parent: &str,
    setup: &'s [&'a str],
) -> Option<(&'a str, &'a str, &'s [&'a str])> {
    let stop = setup.iter().position(|&s| s == ";")?;
    if !matches!(&setup[..stop],["DialogCreate","(",width,",",height,",",anchor,",",x,",",y,",","true"|"false",")"]
        if [width,height,x,y].iter().all(|n|scalar(n).is_some()) && anchor.starts_with("c_anchor"))
    {
        return None;
    }
    let [root, ".", field, "=", "DialogLastCreated", "(", ")", ";", other @ ..] =
        &setup[stop + 1..]
    else {
        return None;
    };
    (format!("{root}.{field}") == parent).then_some((root, field, other))
}

fn factory<'a>(parent: &str, words: &[&'a str]) -> Option<Factory<'a>> {
    let w = unguard(words)?;
    let start = w.iter().position(|&s| s == "DialogCreate")?;
    let [decl @ .., local, "=", value, ";"] = &w[..start] else {
        return None;
    };
    scalar(value)?;
    let mut locals = HashSet::new();
    let mut constants = BTreeMap::new();
    let mut head = decl;
    while !head.is_empty() {
        match head {
            ["int", v, ";", rest @ ..] if locals.insert(*v) => head = rest,
            ["const", "int", v, "=", n, ";", rest @ ..] if constants.insert(*v, *n).is_none() => {
                head = rest
            }
            _ => return None,
        }
    }
    let idx = w.iter().position(|&s| s == "for")?;
    let ["for", "(", ";", var, "<=", bound, ";", inc, "+", "=", "1", ")", "{", ..] = &w[idx..]
    else {
        return None;
    };
    if var != inc || var == local || !locals.contains(var) || !locals.contains(local) {
        return None;
    }
    let top = *constants.get(bound)?;
    let hi = scalar(top)?;
    let prefix = w.get(start..idx)?;
    let [setup @ .., v, "=", low, ";"] = prefix else {
        return None;
    };
    let lo = scalar(low)?;
    if v != var || hi >= 64 || lo > hi {
        return None;
    }
    let (_, _, other) = dialog_start(parent, setup)?;
    let end = w.iter().position(|&s| s == "}")?;
    let body = w.get(idx + 13..end)?;
    let tail = &w[end + 1..];
    let mut roster = Roster {
        cells: vec![],
        fields: BTreeMap::new(),
    };
    segment(other, parent, "", 0, local, &mut roster)?;
    for i in lo..=hi {
        segment(body, parent, var, i, local, &mut roster)?;
    }
    segment(tail, parent, "", 0, local, &mut roster)?;
    if !roster.fields.keys().any(|p| p.ends_with("[i0]")) || roster.cells.len() > 64 {
        return None;
    }
    Some(Factory {
        prefix: prefix.into(),
        body: body.into(),
        tail: tail.into(),
        local,
        value,
        var,
        bound,
        top,
        roster,
    })
}

// Compare the frame and factory for all iterations, including increments,
// last-created receivers and post-loop setters. Resume arms must skip the
// complete region; accepting a suspension in the loop could duplicate clicks.
impl Factory<'_> {
    fn matches(
        &self,
        parent: &str,
        worker: &[&str],
        published: bool,
    ) -> Option<std::ops::Range<usize>> {
        let w = worker.iter().map(|t| normal(t)).collect::<Vec<_>>();
        let count = |xs: &[&str]| w.windows(xs.len()).filter(|v| *v == xs).count();
        if count(&["const", "int", self.bound, "=", self.top, ";"]) != 1
            || count(&["int", self.local, ";"]) != 1
            || count(&["int", self.var, ";"]) != 1
            || count(&[
                "else", "{", "uwPc", "=", "0", ";", self.local, "=", self.value, ";", "}", "if",
                "(", "uwPc", "==", "0", ")", "{",
            ]) != 1
            || count(&[self.local, "="]) != 1
        {
            return None;
        }
        let start = w.iter().position(|&s| s == "DialogCreate")?;
        let pre = &w[..start];
        let open = pre.iter().rposition(|&s| s == "{")?;
        if !pre[..open].ends_with(&["if", "(", "uwPc", "==", "0", ")"])
            || !(pre[open + 1..].is_empty()
                || matches!(
                    &pre[open + 1..],
                    ["TriggerEnable", "(", _, ",", "true", ")", ";"]
                ))
        {
            return None;
        }
        let mut pattern = self.prefix.clone();
        let k = format!("\"{}\"", binding_key(parent, "Dialog"));
        if published {
            let at = pattern.iter().position(|&s| s == "DialogLastCreated")?;
            let [root, field] = parent.split('.').collect::<Vec<_>>().try_into().ok()?;
            pattern.splice(
                at..at + 3,
                [
                    "UMSF50_Publish",
                    "(",
                    &k,
                    ",",
                    root,
                    ".",
                    field,
                    ",",
                    "DialogLastCreated",
                    "(",
                    ")",
                    ")",
                ],
            );
        }
        pattern.extend([
            "}", "if", "(", "uwPc", "==", "0", "||", "false", ")", "{", "for", "(", ";", "false",
            "||", "(", "uwPc", "==", "0", "&&", "(", self.var, "<=", self.bound, ")", ")", ";",
            self.var, "+", "=", "1", ")", "{", "if", "(", "uwPc", "==", "0", ")", "{",
        ]);
        pattern.extend(&self.body);
        pattern.extend(["}", "}", "}", "if", "(", "uwPc", "==", "0", ")", "{"]);
        pattern.extend(&self.tail);
        pattern.push("}");
        let end = start + pattern.len();
        if w.get(start..end)? != pattern
            || w[end..]
                .iter()
                .any(|s| matches!(*s, "DialogLastCreated" | "DialogControlLastCreated"))
        {
            return None;
        }
        Some(start..end)
    }
}

impl Index<'_> {
    fn array_uses(
        &self,
        base: &str,
        seg: std::ops::Range<usize>,
        cells: Option<&Roster>,
    ) -> Option<()> {
        let w = &self.words;
        let mut clears = 0;
        for (i, end) in self.references(base)? {
            if seg.contains(&i) {
                continue;
            }
            if w[end] != "[" {
                return None;
            }
            let j = self.tree.closes[end] + 1;
            let rhs = &w[j..];
            if w[end + 1..j - 1]
                .iter()
                .any(|s| matches!(*s, "=" | "," | "[" | "]" | ";"))
            {
                return None;
            }
            if rhs.starts_with(&["=", "c_invalidDialogControlId", ";"])
                && self.owner(i)?.2 == "InitGlobals"
            {
                clears += 1;
            } else if let Some(roster) = cells {
                // Every consumer outside a literal factory must read an
                // actual published cell. A gap must stay unobservable.
                if roster.has_list() && j == end + 3 && i >= 2 {
                    if scalar(w[end + 1]).is_some() {
                        if !roster.cells.iter().any(|c| c.0 == w[i..j].concat()) {
                            return None;
                        }
                        if w[i - 1] == "("
                            && rhs.starts_with(&["==", "EventDialogControl", "(", ")", ")"])
                            || w[i - 1] == "("
                                && w[j] == ","
                                && matches!(
                                    normal(w[i - 2]),
                                    "DialogControlFadeTransparency"
                                        | "libNtve_gf_SetDialogItemColor"
                                )
                        {
                            continue;
                        }
                    } else if self.bounded_effect(i, base, roster).is_some() {
                        continue;
                    }
                }
                if i < 2
                    || j != end + 3
                    || w[i - 1] != "("
                    || w[j] != ","
                    || normal(w[i - 2]) != "libNtve_gf_SetDialogItemText"
                    || !roster
                        .cells
                        .iter()
                        .any(|(name, _, _)| *name == w[i..j].concat())
                {
                    return None;
                }
            } else if !(self.event_read(i)
                || rhs.starts_with(&["==", "EventDialogControl", "(", ")"])
                || (w[i - 1] == "("
                    && normal(w[i - 2]) == "DialogControlFadeTransparency"
                    && w[j] == ","))
            {
                return None;
            }
        }
        (clears == 1).then_some(())
    }

    pub fn indexed(&self, parent: &str, body: &[&str], graph: &Graph) -> Option<(String, Roster)> {
        if self
            .words
            .iter()
            .any(|s| matches!(*s, "DialogDestroyAll" | "UMSX_DialogDestroyAll"))
        {
            return None;
        }
        let mut sites = self.references(parent)?.into_iter().filter(|&(_, end)| {
            self.words[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
        });
        let (lo, hi, name) = self.owner(sites.next()?.0)?;
        if sites.next().is_some()
            || graph.imports.contains(name)
            || body
                .iter()
                .any(|t| graph.imports.contains(*t) || graph.imports.contains(normal(t)))
        {
            return None;
        }
        let literal = !body.contains(&"for");
        if !literal && !name.starts_with("UMSW_Run") {
            let (part, roster) = grid::matched(parent, body, &self.words[lo..hi], false)?;
            let seg = lo + part.start..lo + part.end;
            if !self.owned(parent, parent, seg.clone(), graph) || !self.closed_cursor(seg.end, hi) {
                return None;
            }
            for field in roster.fields.keys() {
                self.grid_uses(field, seg.clone())?;
            }
            return Some((name.into(), roster));
        }
        let (seg, roster) = if literal {
            literal::matched(parent, body, &self.words[lo..hi], false, |field, ty| {
                graph
                    .direct_lists
                    .get(field)
                    .filter(|p| p.kind == ty)
                    .cloned()
            })?
        } else {
            if !name.starts_with("UMSW_Run") {
                return None;
            }
            let plan = factory(parent, body)?;
            (
                plan.matches(parent, &self.words[lo..hi], false)?,
                plan.roster,
            )
        };
        let seg = lo + seg.start..lo + seg.end;
        if roster.has_list()
            && (!name.starts_with("UMSW_Run")
                || [
                    "DialogControlAddItem",
                    "UMSX_AddItem",
                    "StringExternal",
                    "PlayerGroupAll",
                    "DialogControlSelectItem",
                    "EventDialogControl",
                    "DialogControlSetVisible",
                    "DialogControlFadeTransparency",
                    "libNtve_gf_SetDialogItemColor",
                ]
                .iter()
                .any(|n| graph.imports.contains(*n) || self.functions.iter().any(|f| f.2 == *n)))
        {
            return None;
        }
        if !self.owned(parent, parent, seg.clone(), graph) {
            return None;
        }
        for field in roster.fields.keys() {
            if let Some(base) = field.strip_suffix("[i0]") {
                self.array_uses(base, seg.clone(), literal.then_some(&roster))?;
            } else if !self.owned(field, parent, seg.clone(), graph) {
                return None;
            }
        }
        Some((name.into(), roster))
    }
}

pub fn replay(parent: &str, body: &[&str], worker: &[&str], rows: &[String]) -> Option<Roster> {
    if !body.contains(&"for") {
        return literal::matched(parent, body, worker, true, |field, ty| {
            super::lists::StaticList::from_rows(rows, field, ty)
        })
        .map(|(_, cells)| cells);
    }
    if let Some((_, roster)) = grid::matched(parent, body, worker, true) {
        return Some(roster);
    }
    let plan = factory(parent, body)?;
    plan.matches(parent, worker, true)?;
    Some(plan.roster)
}

impl Roster {
    // The highest literal index gives a lower bound. The declaration may
    // reserve more slots. Guard each trailing hole exactly like a gap
    // between two writers, without generating a constructor for it.
    pub fn literal_extent(&mut self, field: &str, extent: usize) -> Option<()> {
        let current = self.fields.get_mut(field)?;
        if !field.ends_with("[i0]") || extent < *current || extent > 64 {
            return None;
        }
        *current = extent;
        Some(())
    }

    fn has_list(&self) -> bool {
        self.cells.last().is_some_and(|c| {
            matches!(
                c.1.as_str(),
                "c_triggerControlTypePulldown" | "c_triggerControlTypeListBox"
            )
        })
    }

    pub fn shape(&self, field: &str) -> Option<(usize, usize)> {
        let base = field.strip_suffix("[i0][i1]")?;
        let mut width = 0;
        let mut height = 0;
        for (name, _, _) in &self.cells {
            if address(name).0 != field {
                continue;
            }
            let (i, j) = name
                .strip_prefix(base)?
                .strip_prefix('[')?
                .strip_suffix(']')?
                .split_once("][")?;
            height = height.max(scalar(i)?.checked_add(1)?);
            width = width.max(scalar(j)?.checked_add(1)?);
        }
        (width > 0 && height.checked_mul(width)? == *self.fields.get(field)?)
            .then_some((height, width))
    }

    pub fn names(&self) -> Vec<String> {
        self.cells.iter().map(|c| c.0.clone()).collect()
    }
    pub fn keys(&self) -> Routes {
        self.cells
            .iter()
            .map(|(n, _, k)| (n.clone(), k.clone()))
            .collect()
    }

    pub fn checked(&self, parent: &str, rows: &[String]) -> bool {
        let mut found = Names::new();
        for row in rows {
            let parts = row.split('\t').collect::<Vec<_>>();
            if let ["BuilderControl49", "Control", path, p, kind, codec, _] = parts.as_slice() {
                if *p != parent {
                    continue;
                }
                let raw = path.ends_with("[i0]") || self.shape(path).is_some();
                if *codec != if raw { "Raw48" } else { "Child" }
                    || !found.insert(path.to_string())
                    || !rows
                        .iter()
                        .any(|r| r.starts_with(&format!("Supported\tControl\t{path}\t")))
                {
                    return false;
                }
                for (id, actual, _) in &self.cells {
                    if address(id).0 != *path {
                        continue;
                    }
                    if *kind != actual
                        && (!raw
                            || path.ends_with("[i1]")
                            || *kind != format!("UMSF48_Cell{}(i0)", binding_key(path, "Control")))
                    {
                        return false;
                    }
                }
            }
        }
        found.len() == self.fields.len() && self.fields.keys().all(|k| found.contains(k))
    }

    // The projected control verifier has its own per-index type map. Require
    // both analyses to agree before accepting a packed history, including
    // different widget kinds published through a single array.
    pub fn slots_match(&self, rows: &[String]) -> bool {
        for (path, size) in &self.fields {
            if !path.ends_with("[i0]") {
                continue;
            }
            let key = binding_key(path, "Control");
            let selector = format!("\t{path}\t");
            let projected = format!("\tUMSF48_Cell{key}(i0)\tRaw48\t");
            if !rows.iter().any(|r| {
                r.starts_with("BuilderControl49\t")
                    && r.contains(&selector)
                    && r.contains(&projected)
            }) {
                continue;
            }
            let prefix = format!("SlotEffects50\tControl\t{path}\t");
            let mut types = vec![None; *size];
            for record in rows.iter().filter_map(|s| s.strip_prefix(&prefix)) {
                let parts = record.split('\t').collect::<Vec<_>>();
                let [a, b, kind, _, _, _] = parts.as_slice() else {
                    return false;
                };
                let (Some(lo), Some(hi)) = (scalar(a), scalar(b)) else {
                    return false;
                };
                if lo > hi
                    || hi >= *size
                    || types[lo..=hi]
                        .iter_mut()
                        .any(|slot| slot.replace(*kind).is_some())
                {
                    return false;
                }
            }
            if self
                .cells
                .iter()
                .filter(|(id, ..)| address(id).0 == *path)
                .map(|(_, ty, _)| Some(ty.as_str()))
                .ne(types)
            {
                return false;
            }
        }
        true
    }

    pub fn guards(&self, parent: &str) -> Vec<String> {
        let key = binding_key(parent, "Dialog");
        self.cells
            .iter()
            .map(|(id, kind, ck)| {
                if id.contains('[') {
                    format!(r#"UMSF57_ConditionalRaw("{key}","{ck}",{kind})"#)
                } else {
                    format!(r#"UMSF50_ConditionalChild("{key}","{ck}")"#)
                }
            })
            .collect()
    }

    pub fn unused_guards(&self) -> Vec<String> {
        let mut guards = vec![];
        for (field, n) in &self.fields {
            if let Some((height, width)) = self.shape(field) {
                let prefix = binding_key(field, "Control");
                for i in 0..height {
                    for j in 0..width {
                        let key = format!("{prefix}_{i}_{j}");
                        if !self.cells.iter().any(|(_, _, k)| k == &key) {
                            guards.push(format!(r#"UMSF57_UnusedRaw("{key}")"#));
                        }
                    }
                }
            }
            if let Some(base) = field.strip_suffix("[i0]") {
                for i in 0..*n {
                    let name = format!("{base}[{i}]");
                    if !self.cells.iter().any(|(cell, _, _)| *cell == name) {
                        let key = address(&name).1;
                        guards.push(format!(r#"UMSF57_UnusedRaw("{key}")"#));
                    }
                }
            }
        }
        guards
    }
}

impl Graph {
    pub fn attach_indexed(
        &mut self,
        parent: &str,
        worker: &str,
        roster: &Roster,
        rows: &[String],
        out: &mut super::super::Output,
    ) -> Option<()> {
        let slot = *self.pending.get(parent)?;
        if !rows
            .get(slot)?
            .starts_with(&format!("Partial\tDialog\t{parent}\t"))
            || !roster.checked(parent, rows)
            // The per-index type map for loop builders is linked later and
            // verified in the packed program. Sparse literal families cannot
            // use that dense type map to claim an unwritten slot.
            || (!roster.unused_guards().is_empty() && !roster.slots_match(rows))
        {
            return None;
        }
        self.attach_worker(
            parent,
            worker,
            roster.names(),
            &roster.keys(),
            roster.guards(parent),
            out,
        )?;
        for guard in roster.unused_guards() {
            out.checks
                .push(format!("    if (!{guard}) {{ return false; }}"));
        }
        Some(())
    }
}
