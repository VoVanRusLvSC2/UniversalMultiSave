//! Bounded record builders. Expand only the proof, never the map's loop.
//! The chronological journal needs concrete addresses in publication order,
//! while normal transfers keep one field and one key prefix per array.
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

fn factory<'a>(parent: &str, words: &[&'a str]) -> Option<Factory<'a>> {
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
        if *name != "DialogCreate" && kind(normal(name)).is_none() {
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
    if format!("{root}.{field}") != parent {
        return None;
    }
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
    fn array_uses(&self, base: &str, seg: std::ops::Range<usize>) -> Option<()> {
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
        let plan = factory(parent, body)?;
        let mut sites = self.references(parent)?.into_iter().filter(|&(_, end)| {
            self.words[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
        });
        let (lo, hi, name) = self.owner(sites.next()?.0)?;
        if sites.next().is_some()
            || graph.imports.contains(name)
            || !name.starts_with("UMSW_Run")
            || body
                .iter()
                .any(|t| graph.imports.contains(*t) || graph.imports.contains(normal(t)))
        {
            return None;
        }
        let seg = plan.matches(parent, &self.words[lo..hi], false)?;
        let seg = lo + seg.start..lo + seg.end;
        if !self.owned(parent, parent, seg.clone(), graph) {
            return None;
        }
        for field in plan.roster.fields.keys() {
            if let Some(base) = field.strip_suffix("[i0]") {
                self.array_uses(base, seg.clone())?;
            } else if !self.owned(field, parent, seg.clone(), graph) {
                return None;
            }
        }
        Some((name.into(), plan.roster))
    }
}

pub fn replay(parent: &str, body: &[&str], worker: &[&str]) -> Option<Roster> {
    let plan = factory(parent, body)?;
    plan.matches(parent, worker, true)?;
    Some(plan.roster)
}

impl Roster {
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
                let raw = path.ends_with("[i0]");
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
        if self.private.contains(parent)
            || self.reserved.contains(parent)
            || self.surfaces.contains(parent)
            || !rows
                .get(slot)?
                .starts_with(&format!("Partial\tDialog\t{parent}\t"))
            || !roster.checked(parent, rows)
        {
            return None;
        }
        let children = roster.names();
        let removed = crate::transfer::dialogs::retirement(
            vec![(parent.into(), children.clone())],
            &children.iter().cloned().collect(),
            &self.imports,
            &roster.keys(),
            false,
        );
        if !removed.owners.contains(parent) {
            return None;
        }
        out.code.extend(removed.code);
        out.notes.extend(removed.notes);
        self.surface(parent, out);
        self.private.insert(parent.into());
        for template in [galaxy!("ConditionalChild50"), galaxy!("ConditionalRaw57")] {
            if !out.code.iter().any(|s| s == template) {
                out.code.push(template.into());
            }
        }
        for guard in roster.guards(parent) {
            out.checks
                .push(format!("    if (!{guard}) {{ return false; }}"));
        }
        out.notes.push(format!(
            "RetainedWindow50\tDialog\t{parent}\t{worker}\t1\t{}",
            children.join(",")
        ));
        out.edits.push((
            slot,
            format!("Partial\tDialog\t{parent}\tRetained dialog. Indexed history pending."),
        ));
        Some(())
    }
}
