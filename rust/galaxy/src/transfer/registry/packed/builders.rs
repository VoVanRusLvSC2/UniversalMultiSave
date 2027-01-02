//! Validate all claims about field-backed dialogs against the same
//! function index. Proofs from a different window must not be reusable.
use super::{
    calls::{endpoints, lex},
    journals::{self, builder},
    private::{dependency, retirement},
    workers::{count, rows_of, Bodies},
    CHECK, PREP, RESET, SAVE,
};
use crate::{
    keys::binding_key,
    presentation::{rewrite, Pass},
    transfer::{builder_surfaces::published_members, pair_history::valid_axis, Routes},
};
use std::collections::{HashMap, HashSet};
type Check<T> = Result<T, String>;
const RESTORE: &str = "UMS_AutoRestore";
type Family<'a> = [&'a str; 5];
type Surface<'a> = [&'a str; 3];

struct Script<'a> {
    words: &'a [&'a str],
    rows: &'a [String],
    packed: bool,
    index: Bodies<'a>,
}
impl<'a> Script<'a> {
    fn new(words: &'a [&'a str], rows: &'a [String], packed: bool) -> Check<Self> {
        Ok(Self {
            words,
            rows,
            packed,
            index: Bodies::new(words, &endpoints(words)?),
        })
    }
    fn require(&self, phase: &str, code: &str, field: &str) -> Check<()> {
        if count(self.index.get(phase)?, code)? != 1 {
            return Err(format!(
                "Missing or repeated UI transfer for {field} in {phase}"
            ));
        }
        Ok(())
    }
    fn typed_claims(&self, prefix: &str) -> Check<HashSet<&'a str>> {
        let mut fields = HashSet::new();
        for row in self.rows {
            if let Some((path, desc)) = row
                .strip_prefix("Supported\tDialog\t")
                .and_then(|r| r.split_once('\t'))
            {
                if desc.starts_with(prefix) && !fields.insert(path) {
                    return Err(format!("Duplicate dialog claim {path}"));
                }
            }
        }
        Ok(fields)
    }

    fn inputs(&self) -> Check<()> {
        let mut seen = HashSet::new();
        for [kind, parent, helper, values] in rows_of(self.rows, "WindowInputs50")? {
            if kind != "Dialog" || !seen.insert(parent) || !valid_axis(helper) {
                return Err(format!("Invalid dialog input inventory {parent}"));
            }
            let key = binding_key(parent, kind);
            let mut prefix = String::new();
            let mut names = HashSet::new();
            for entry in values.split(',') {
                let (name, value) = entry.split_once('=').ok_or("Malformed dialog parameter")?;
                if !valid_axis(name) || !names.insert(name) || value.is_empty() {
                    return Err(format!("Invalid dialog parameter {parent}"));
                }
                prefix += &format!("int {name}={value};");
            }
            prefix += "if(DialogCreate(";
            if !builder(&self.index, self.words, &key, false)?.starts_with(&lex(&prefix)?) {
                return Err(format!("Changed dialog parameters {parent}"));
            }
        }
        Ok(())
    }

    fn isolated(&self, surfaces: &[Surface], occupied: &mut HashSet<&'a str>) -> Check<()> {
        for entry in rows_of(self.rows, "IsolatedBuilder50")? {
            let [kind, path, key] = entry;
            let pending =
                format!("Partial\tDialog\t{path}\tAST isolated UI lifetime, live properties only");
            if kind != "Dialog"
                || !occupied.insert(path)
                || !surfaces.contains(&entry)
                || self.rows.iter().filter(|r| **r == pending).count() != 1
            {
                return Err(format!("Invalid isolated builder {path}"));
            }
            let body = builder(&self.index, self.words, key, false)?;
            let assignment = format!("{path}=DialogLastCreated();");
            let needle = lex(&assignment)?;
            if body
                .windows(needle.len())
                .enumerate()
                .filter(|(i, w)| {
                    *w == needle && (*i == 0 || matches!(body[i - 1], ";" | "{" | "}"))
                })
                .count()
                != 1
            {
                return Err(format!("Missing isolated publication {path}"));
            }
        }
        Ok(())
    }

    fn scroll(&self, conditional: &[Family]) -> Check<()> {
        let mut frames = HashMap::new();
        for [child, parent, action, _, _] in rows_of(self.rows, "ScrollFrame50")? {
            if frames.insert(child, (parent, action)).is_some() {
                return Err(format!("Duplicate scrolling frame {child}"));
            }
        }
        let mut expected = conditional
            .iter()
            .filter(|r| frames.contains_key(r[4]))
            .map(|r| (r[1], r[4], r[3]))
            .collect::<HashSet<_>>();
        for [parent, child, root, worker, action] in rows_of(self.rows, "ScrollWindow50")? {
            let proof = format!(
                "Supported\ttrigger\t{worker}\tSingle startup binding {action}, no subscriptions."
            );
            if !expected.remove(&(parent, child, root))
                || frames.get(child) != Some(&(parent, action))
                || self.rows.iter().filter(|r| r.starts_with(&proof)).count() != 1
            {
                return Err(format!("Invalid scroll window ownership {parent}"));
            }
            if !self.packed {
                continue;
            }
            let mut starts = self
                .words
                .windows(6)
                .filter(|w| w[..2] == ["uwMap", "["] && w[3..] == ["]", "=", root]);
            let Some(found) = starts.next() else {
                return Err(format!("Missing scrolling startup worker {root}"));
            };
            let owner = found[2];
            if starts.next().is_some() || owner.parse::<usize>().is_err() {
                return Err(format!("Ambiguous scrolling startup worker {root}"));
            }
            let body = self.index.get(&format!("UMSW_Run{owner}"))?;
            let call = format!("UMSW_Call(uwSlot,{worker},true,true)");
            if count(body, &call)? != 1
                || count(self.words, &call)? != 1
                || count(
                    self.words,
                    &format!("int {child}=c_invalidDialogControlId;"),
                )? != 1
            {
                return Err(format!(
                    "Missing scrolling dispatch or initial sentinel {parent}"
                ));
            }
        }
        if !expected.is_empty() {
            return Err("Missing scroll window evidence".into());
        }
        Ok(())
    }

    fn family(&self, record: &Family, tag: &str) -> Check<()> {
        let [kind, parent, callback, trigger, roster] = *record;
        let key = binding_key(parent, kind);
        let children = roster.split(',').collect::<Vec<_>>();
        if self
            .rows
            .iter()
            .any(|r| r.starts_with(&format!("StockForm49\tDialog\t{parent}\t")))
        {
            let form = crate::transfer::builder_surfaces::records::forms::Form::from_rows(
                parent, self.rows,
            )
            .ok_or_else(|| format!("Incomplete form membership {parent}"))?;
            let published = self
                .rows
                .iter()
                .any(|r| r.starts_with(&format!("FamilyHistory50\tDialog\t{parent}\t")));
            if tag != "RetainedWindow50"
                || kind != "Dialog"
                || trigger != "1"
                || !callback.starts_with("UMSW_Run")
                || form.names().join(",") != roster
                || !form.matches(
                    parent,
                    builder(&self.index, self.words, &key, false)?,
                    self.index.get(callback)?,
                    published,
                )
            {
                return Err(format!("Changed stock form worker {parent}"));
            }
            dependency(self.words, "form family guard", galaxy!("ConditionalRaw57"))?;
            retirement(self.words, self.rows, parent, form.names(), &Routes::new())?;
            for guard in form.guards(parent) {
                self.require(CHECK, &format!("if(!{guard}){{return false;}}"), parent)?;
            }
            return self.family_calls(parent, &key, &children);
        }
        if roster.contains('[') {
            if tag != "RetainedWindow50"
                || kind != "Dialog"
                || trigger != "1"
                || callback.is_empty()
            {
                return Err(format!("Invalid indexed window {parent}"));
            }
            let recipe = builder(&self.index, self.words, &key, false)?;
            let mut cells = crate::transfer::builder_surfaces::records::indexed::replay(
                parent,
                recipe,
                self.index.get(callback)?,
                self.rows,
            )
            .filter(|r| r.names().join(",") == roster && r.checked(parent, self.rows))
            .ok_or_else(|| format!("Indexed constructor mismatch {parent}"))?;
            if !recipe.contains(&"for") {
                let save = self.index.get(SAVE)?;
                for field in cells
                    .fields
                    .keys()
                    .filter(|k| k.ends_with("[i0]"))
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let key = format!("\"{}\"", binding_key(&field, "Control"));
                    let mut bounds=save.windows(14).filter_map(|s|match s {
                        ["i0","=","0",";","while","(","i0","<",size,")","{","k","=",quoted]
                            if *quoted==key => size.parse::<usize>().ok(),
                        _=>None,
                    });
                    if bounds
                        .next()
                        .and_then(|size| cells.literal_extent(&field, size))
                        .is_none()
                        || bounds.next().is_some()
                    {
                        return Err(format!("Invalid or repeated literal extent {field}"));
                    }
                }
            }
            if !cells.slots_match(self.rows) {
                return Err(format!("Indexed slot type mismatch {parent}"));
            }
            if recipe.contains(&"for")
                && !callback.starts_with("UMSW_Run")
                && !cells.fields.keys().any(|path| cells.shape(path).is_some())
            {
                return Err(format!("Missing indexed loop worker {parent}"));
            }
            dependency(
                self.words,
                "indexed family guard",
                galaxy!("ConditionalRaw57"),
            )?;
            retirement(self.words, self.rows, parent, cells.names(), &cells.keys())?;
            for guard in cells
                .guards(parent)
                .into_iter()
                .chain(cells.unused_guards())
            {
                self.require(CHECK, &format!("if(!{guard}){{return false;}}"), parent)?;
            }
            for (field, size) in &cells.fields {
                if let Some((height, width)) = cells.shape(field) {
                    let ck = binding_key(field, "Control");
                    let head = format!(
                        r#"i0=0;while(i0<{height}){{i1=0;while(i1<{width}){{k="{ck}"+"_"+IntToString(i0)+"_"+IntToString(i1);"#
                    );
                    self.require(SAVE, &head, field)?;
                }
                if field.ends_with("[i0]") {
                    let ck = binding_key(field, "Control");
                    let head = format!(r#"i0=0;while(i0<{size}){{k="{ck}"+"_"+IntToString(i0);"#);
                    self.require(SAVE, &head, field)?;
                }
            }
            return self.family_calls(parent, &key, &children);
        }
        let rows = rows_of::<6>(self.rows, "BuilderControl49")?;
        let mut raw = HashMap::new();
        for r in rows
            .iter()
            .filter(|r| r[0] == "Control" && r[2] == parent && r[4] == "Raw48")
        {
            if tag != "RetainedWindow50"
                || !parent.contains('.')
                || !self
                    .rows
                    .contains(&format!("ProjectedChild48\tControl\t{}\t{parent}", r[1]))
                || !crate::transfer::art_order::HISTORY_KINDS.contains(&r[3])
                || raw.insert(r[1], r[3]).is_some()
            {
                return Err(format!("Invalid projected family member {}", r[1]));
            }
        }
        if !raw.is_empty() {
            dependency(
                self.words,
                "projected family guard",
                galaxy!("ConditionalRaw57"),
            )?;
        }
        let mut bindings = rows
            .into_iter()
            .filter(|r| r[0] == "Control" && r[2] == parent && matches!(r[4], "Child" | "Raw48"))
            .map(|r| r[1])
            .collect::<Vec<_>>();
        let recurring = tag != "ConditionalWindow50";
        let startup=format!("Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit.");
        if recurring && (trigger.parse::<usize>().unwrap_or_default() == 0 || callback.is_empty()) {
            return Err(format!("Invalid retained dialog reference {parent}"));
        }
        if tag == "PresenceWindow50" && self.packed {
            let n = self
                .words
                .windows(3)
                .filter(|w| {
                    matches!(w[1], "==" | "!=")
                        && ((w[0] == "c_invalidDialogId" && w[2] == parent)
                            || (w[2] == "c_invalidDialogId" && w[0] == parent))
                })
                .count();
            if n == 0 || trigger != n.to_string() {
                return Err(format!("Missing or changed dialog presence tests {parent}"));
            }
        }
        let mut ordered = children.clone();
        ordered.sort_unstable();
        bindings.sort_unstable();
        if kind != "Dialog"
            || ordered != bindings
            || ordered.windows(2).any(|p| p[0] == p[1])
            || (!recurring && !self.rows.iter().any(|r| r.starts_with(&startup)))
        {
            return Err(format!("Invalid conditional ownership {parent}"));
        }
        let body = builder(&self.index, self.words, &key, false)?;
        if !published_members(body).is_some_and(|paths| paths == children) {
            return Err(format!("Changed conditional child order {parent}"));
        }
        retirement(
            self.words,
            self.rows,
            parent,
            children.iter().map(|&s| s.to_owned()).collect(),
            &Routes::new(),
        )?;
        for &child in &children {
            let proof = format!("Supported\tControl\t{child}\t");
            let pending=recurring && self.rows.contains(&format!("RefreshMeter50\tControl\t{child}\t{parent}"))
                && self.rows.contains(&format!("Partial\tControl\t{child}\tMeter properties checked. Generation history pending."));
            if !pending && !self.rows.iter().any(|r| r.starts_with(&proof)) {
                return Err(format!("Missing conditional child proof {child}"));
            }
            let ck = binding_key(child, "Control");
            let guard = if let Some(kind) = raw.get(child) {
                format!(r#"UMSF57_ConditionalRaw("{key}","{ck}",{kind})"#)
            } else {
                format!(r#"UMSF50_ConditionalChild("{key}","{ck}")"#)
            };
            self.require(CHECK, &format!("if(!{guard}){{return false;}}"), child)?;
        }
        self.family_calls(parent, &key, &children)
    }
    fn family_calls(&self, parent: &str, key: &str, children: &[&str]) -> Check<()> {
        self.require(RESET,&format!(r#"else if(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{key}();}}"#),parent)?;
        for (phase, mode) in [(SAVE, "true"), (RESTORE, "false")] {
            let code = children
                .iter()
                .map(|child| {
                    format!("if(!UMSF50_ConditionalPair(k,{parent},{child},{mode})){{return;}}")
                })
                .collect::<String>();
            self.require(phase, &code, parent)?;
        }
        Ok(())
    }

    fn writers(&self, child: &str, writers: &str) -> Check<()> {
        let path = lex(child)?;
        let mut calls = HashSet::new();
        for (i, &word) in self.words.iter().enumerate() {
            if !(word.ends_with("Item") || word.ends_with("Items") || word.ends_with("ItemCount")) {
                continue;
            }
            if self.words.get(i + 1) == Some(&"(")
                && self.words[i + 2..].starts_with(&path)
                && self.words.get(i + 2 + path.len()) == Some(&",")
            {
                calls.insert(word);
            }
        }
        let mutations = [
            "DialogControlAddItem",
            "DialogControlRemoveItem",
            "DialogControlRemoveAllItems",
        ];
        for action in mutations {
            if calls.contains(action) {
                return Err(format!("Unobserved list writer {action}"));
            }
        }
        for writer in writers.split(',') {
            let found = if mutations.contains(&writer) {
                let short = writer.trim_start_matches("DialogControl");
                [short, writer]
                    .iter()
                    .any(|op| calls.contains(format!("UMSX_{op}").as_str()))
            } else {
                calls.contains(writer)
            };
            if !found {
                return Err(format!("Missing list writer {writer}"));
            }
        }
        Ok(())
    }

    fn lists(&self, occupied: &mut HashSet<&'a str>) -> Check<()> {
        let lists = rows_of::<6>(self.rows, "JournalList50")?;
        let mut claims = HashSet::new();
        for row in self.rows {
            if let Some(value) = row.strip_prefix("Supported\t") {
                let mut fields = value.splitn(3, '\t');
                if let (Some(kind), Some(path), Some(desc)) =
                    (fields.next(), fields.next(), fields.next())
                {
                    if (desc.starts_with("Journal window.") || desc.starts_with("Journal list."))
                        && !claims.insert((kind, path))
                    {
                        return Err(format!("Duplicate journal list claim {path}"));
                    }
                }
            }
        }
        let transfers = self
            .words
            .iter()
            .filter(|&&w| w == "UMSF50_JournalList")
            .count();
        if transfers != 3 * lists.len() + usize::from(!lists.is_empty())
            || claims.len() != 2 * lists.len()
        {
            return Err("Invalid journal list claims or transfers".into());
        }
        if lists.is_empty() {
            return Ok(());
        }
        for (name, src) in [
            ("JournalList50", galaxy!("JournalList50")),
            ("RegisteredList50", galaxy!("RegisteredList50")),
            ("GraphControl49", galaxy!("GraphControl49")),
            ("StockPosition", galaxy!("StockPosition")),
        ] {
            dependency(self.words, name, src)?;
        }
        for [parent, child, helper, callback, kind, writers] in lists {
            let owner = binding_key(parent, "Dialog");
            let key = binding_key(child, "Control");
            let inputs = format!("WindowInputs50\tDialog\t{parent}\t{helper}\t");
            let startup = format!("Single startup binding {callback}, TriggerAddEventMapInit.");
            if !claims.remove(&("Dialog", parent))
                || !claims.remove(&("Control", child))
                || !occupied.insert(parent)
                || !matches!(
                    kind,
                    "c_triggerControlTypeListBox" | "c_triggerControlTypePulldown"
                )
                || !self
                    .rows
                    .contains(&format!("BuilderSurface50\tDialog\t{parent}\t{owner}"))
                || !["LiveOwnerCheck", "ChildPresence48"].iter().any(|tag| {
                    self.rows
                        .contains(&format!("{tag}\tControl\t{child}\t{parent}"))
                })
                || !self.rows.iter().any(|r| r.starts_with(&inputs))
                || !self
                    .rows
                    .iter()
                    .any(|r| r.starts_with("Supported\ttrigger\t") && r.contains(&startup))
            {
                return Err(format!("Unproven journal list family {child}"));
            }
            for (step, phase) in [SAVE, CHECK, PREP].into_iter().enumerate() {
                let ret = if step == 0 {
                    "return;"
                } else {
                    "return false;"
                };
                self.require(phase,&format!(r#"if(!UMSF50_JournalList("{owner}","{key}",{parent},{child},{kind},{step})){{{ret}}}"#),child)?;
            }
            self.require(RESET, &format!("UMSX_Retire{owner}();"), parent)?;
            let cleanup = self.index.get(&format!("UMSX_Retire{owner}"))?;
            if count(
                cleanup,
                &format!("UMSL47_ForgetControl({child});{child}=c_invalidDialogControlId;"),
            )? != 1
                || count(
                    cleanup,
                    &format!("UMSX_DialogDestroy({parent});{parent}=c_invalidDialogId;"),
                )? != 1
            {
                return Err(format!("Missing list retirement {parent}"));
            }
            let body = builder(&self.index, self.words, &owner, false)?;
            let prefix = if self.packed { "UMSX_" } else { "" };
            if count(
                body,
                &format!("{prefix}DialogControlCreate({parent},{kind})"),
            )? != 1
                || count(body, &format!("{child}=DialogControlLastCreated();"))? != 1
            {
                return Err(format!("Wrong builder list {child}"));
            }
            if self.packed {
                self.writers(child, writers)?;
            }
        }
        Ok(())
    }

    fn surface(&self, [kind, path, key]: Surface, occupied: &HashSet<&str>) -> Check<()> {
        if kind != "Dialog"
            || binding_key(path, kind) != key
            || (!occupied.contains(path)
                && !self
                    .rows
                    .iter()
                    .any(|r| r.starts_with(&format!("OrderedStream123\tDialog\t{path}\t")))
                && !self.rows.contains(&format!(
                    "Partial\tDialog\t{path}\tUI-only builder and live controls"
                )))
        {
            return Err(format!("Invalid UI builder surface {path}"));
        }
        self.require(
            SAVE,
            &format!(r#"k="{key}";UMS_SaveBool(k+"Live",{path}>0);"#),
            path,
        )?;
        self.require(
            CHECK,
            &format!(r#"if(!UMSF50_BuilderSurface("{key}",0,true)){{return false;}}"#),
            path,
        )?;
        self.require(
            RESET,
            &format!(r#"k="{key}";if(UMS_LoadBool(k+"Live")&&{path}<=0){{UMSX_UI{key}();}}"#),
            path,
        )?;
        self.require(
            RESTORE,
            &format!(r#"k="{key}";if(!UMSF50_BuilderSurface(k,{path},false)){{return;}}"#),
            path,
        )
    }

    fn templates(&self) -> Check<()> {
        for src in [galaxy!("WindowGraph49"), galaxy!("BuilderSurface50")] {
            let destroy = src.replace("DialogDestroy(id)", "UMSX_DialogDestroy(id)");
            let indexed = rewrite(src, Pass::Table)?;
            let mut seen = HashSet::new();
            let mut n = 0;
            for code in [src, &destroy, &indexed] {
                if seen.insert(lex(code)?) {
                    n += count(self.words, code)?;
                }
            }
            if n != 1 {
                return Err("Changed builder validation".into());
            }
        }
        Ok(())
    }

    fn stages(&self, occupied: &mut HashSet<&'a str>) -> Check<()> {
        use crate::transfer::builder_surfaces::records::{
            stages::{factories, runtime, Stage},
            Index,
        };
        let mut claims = self.typed_claims("Staged startup window.")?;
        let rows = rows_of::<9>(self.rows, "StagedWindow53")?;
        if self
            .words
            .iter()
            .filter(|&&w| w == "UMSF53_StagedWindow")
            .count()
            != 3 * rows.len() + usize::from(!rows.is_empty())
            || claims.len() != rows.len()
        {
            return Err("Missing staged window validator or claims".into());
        }
        // Table indexing can rewrite the error key when packing. Accept one
        // complete canonical body, never a mixture of the two variants.
        if !rows.is_empty() {
            dependency(self.words, "staged window", &runtime())?;
        }
        let source = (self.packed && !rows.is_empty()).then(|| self.words.join(" "));
        let linked = source.as_deref().map(Index::parse).transpose()?;
        for [kind, parent, first, late, owner, steps, chain, worker, signature] in rows {
            if kind != "Dialog"
                || !claims.remove(parent)
                || !occupied.insert(parent)
                || first == late
            {
                return Err(format!("Invalid staged window inventory {parent}"));
            }
            let key = binding_key(parent, kind);
            let last = binding_key(late, "Control");
            let body = builder(&self.index, self.words, &key, false)?;
            let suffix = &self.index.get(&format!("UMSX_Child{last}"))?[1..];
            let stage = Stage {
                first: first.into(),
                late: late.into(),
                owner: owner.parse().map_err(|_| "Invalid staged owner")?,
                steps: steps.parse().map_err(|_| "Invalid staged wait count")?,
                chain: chain.into(),
                worker: worker.into(),
                signature: signature.into(),
            };
            if stage.owner == 0
                || stage.steps == 0
                || published_members(body).as_deref() != Some(&[first.into()])
                || published_members(suffix).as_deref() != Some(&[late.into()])
                || factories(body, suffix) != signature
                || !self.rows.contains(&stage.note(parent))
            {
                return Err(format!("Changed staged constructors {parent}"));
            }
            if let Some(script) = &linked {
                if script
                    .staged(parent, body, suffix, None, self.rows)
                    .is_none_or(|found| found.note(parent) != stage.note(parent))
                {
                    return Err(format!("Changed staged worker or startup chain {parent}"));
                }
            }
            retirement(
                self.words,
                self.rows,
                parent,
                vec![first.into(), late.into()],
                &Routes::new(),
            )?;
            self.require(SAVE,&format!(r#"k="{key}";UMS_SaveBool(k+"Live",{parent}>0);{}if({parent}<=0){{UMS_SaveInt(k+"Life",1);}}else{{UMS_SaveInt(k+"Life",2);}}"#,stage.call(parent,0)),parent)?;
            self.require(CHECK, &stage.call(parent, 1), parent)?;
            self.require(RESET,&format!(r#"k="{key}";if(UMS_LoadBool(k+"Live")&&{parent}<=0){{UMSX_UI{key}();}}else if(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{key}();}}"#),parent)?;
            self.require(
                RESTORE,
                &format!(
                    r#"k="{key}";if(!UMSF50_BuilderSurface(k,{parent},false)){{return;}}{}"#,
                    stage.call(parent, 2)
                ),
                parent,
            )?;
            for child in [first, late] {
                let ck = binding_key(child, "Control");
                self.require(SAVE,&format!(r#"if({child}>0){{UMS_SaveInt(k+"Child",2);}}else{{UMS_SaveInt(k+"Child",1);}}"#),child)?;
                self.require(RESET,&format!(r#"k="{ck}";if(UMS_LoadInt(k+"Child")==2){{if({child}<=0&&{parent}>0){{UMSX_Child{ck}();}}"#),child)?;
                self.require(RESET,&format!(r#"UMS_RegisterControl(k,0);UMSL47_ForgetControl({child});DialogControlDestroy({child});{child}=c_invalidDialogControlId;"#),child)?;
                self.require(PREP,&format!(r#"k="{ck}";if(!UMSF48_CheckChildBinding(k,{child},{parent})){{return false;}}UMSX_CheckStock47(k,{child});if(!UMSF49_Built(k,{child},{parent},c_triggerControlTypeImage,false,false)){{return false;}}"#),child)?;
            }
        }
        Ok(())
    }

    fn parked(&self, occupied: &mut HashSet<&'a str>) -> Check<()> {
        let mut claims = self.typed_claims("Parked startup window.")?;
        let records = rows_of::<7>(self.rows, "ParkedWindow50")?;
        if self
            .words
            .iter()
            .filter(|&&w| w == "UMSF50_ParkedLife")
            .count()
            != records.len() + usize::from(!records.is_empty())
            || (!records.is_empty() && count(self.words, galaxy!("ParkedLife50"))? != 1)
        {
            return Err("Damaged parked window validator".into());
        }
        for [kind, parent, trigger, callback, owner, step, ctor] in records {
            let key = binding_key(parent, kind);
            let startup=format!("Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit.");
            if kind != "Dialog"
                || !claims.remove(parent)
                || !occupied.insert(parent)
                || !valid_axis(parent)
                || owner.parse::<usize>().is_err()
                || step.parse::<usize>().is_err()
                || !ctor.starts_with("DialogCreate(")
                || self.rows.iter().filter(|r| r.starts_with(&startup)).count() != 1
            {
                return Err(format!("Invalid parked window inventory {parent}"));
            }
            retirement(self.words, self.rows, parent, vec![], &Routes::new())?;
            let recipe = format!(
                r#"if({ctor}<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {key} DialogCreate");return;}}{parent}=DialogLastCreated();"#
            );
            if builder(&self.index, self.words, &key, false)? != lex(&recipe)? {
                return Err(format!("Invalid parked window constructor {parent}"));
            }
            self.require(SAVE,&format!(r#"k="{key}";UMS_SaveBool(k+"Live",{parent}>0);if({parent}<=0){{UMS_SaveInt(k+"Life",1);}}else{{UMS_SaveInt(k+"Life",2);}}"#),parent)?;
            self.require(
                CHECK,
                &format!(r#"if(!UMSF50_ParkedLife("{key}")){{return false;}}"#),
                parent,
            )?;
            self.require(RESET,&format!(r#"k="{key}";if(UMS_LoadBool(k+"Live")&&{parent}<=0){{UMSX_UI{key}();}}else if(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{key}();}}"#),parent)?;
            self.require(RESTORE,&format!(r#"k="{key}";if(!UMSF50_BuilderSurface(k,{parent},false)){{return;}}if(!UMS_LoadBool(k+"Live")&&{parent}!=c_invalidDialogId){{DataTableSetString(true,"UMS.VerifyError","Future parked window "+k);return;}}"#),parent)?;
            if self.packed
                && super::parked::proof(self.words, &self.index, trigger, step, parent, ctor)?
                    .as_deref()
                    != Some(owner)
            {
                return Err(format!("Changed parked worker {parent}"));
            }
        }
        if !claims.is_empty() {
            return Err("Missing parked window".into());
        }
        Ok(())
    }

    fn verify(&self) -> Check<()> {
        self.inputs()?;
        let surfaces = rows_of::<3>(self.rows, "BuilderSurface50")?;
        let names = surfaces.iter().map(|r| r[1]).collect::<HashSet<_>>();
        let mut occupied = HashSet::new();
        let mut startup = self.typed_claims("Conditional startup dialog.")?;
        let proven = self.typed_claims("Retained family history.")?;
        let mut pending = proven.clone();
        for row in self.rows {
            if let Some((parent, desc)) = row
                .strip_prefix("Partial\tDialog\t")
                .and_then(|r| r.split_once('\t'))
            {
                if desc.starts_with("Retained dialog.") && !pending.insert(parent) {
                    return Err("Conflicting history verdicts".into());
                }
            }
        }
        let histories = rows_of::<4>(self.rows, "FamilyHistory50")?;
        if histories.len() != proven.len()
            || histories.iter().map(|r| r[1]).collect::<HashSet<_>>() != proven
        {
            return Err("Missing or unexpected history proof".into());
        }
        let sequences = rows_of::<5>(self.rows, "PairHistory50")?;
        let pairs = self.rows.iter().any(|r| r.starts_with("ImagePair\t"));
        let mut expected = HashSet::new();
        for r in &sequences {
            if !expected.insert(("Dialog", r[0])) || !expected.insert(("Control", r[1])) {
                return Err("Duplicate pair history".into());
            }
        }
        for row in self.rows {
            if let Some(v) = row.strip_prefix("Supported\t") {
                let mut fields = v.splitn(3, '\t');
                if let (Some(kind), Some(path), Some(desc)) =
                    (fields.next(), fields.next(), fields.next())
                {
                    if desc.starts_with("Paired image history.") && !expected.remove(&(kind, path))
                    {
                        return Err("Unexpected pair history claim".into());
                    }
                }
            }
        }
        if !expected.is_empty() || (!sequences.is_empty() && !pairs) {
            return Err("Incomplete pair history coverage".into());
        }
        if histories.is_empty() && sequences.is_empty() && self.words.contains(&"UMSF50_Publish") {
            return Err("Unreported family history".into());
        }
        let conditional = rows_of::<5>(self.rows, "ConditionalWindow50")?;
        let retained = rows_of::<5>(self.rows, "RetainedWindow50")?;
        let presence = rows_of::<5>(self.rows, "PresenceWindow50")?;
        if (!conditional.is_empty() || !retained.is_empty() || !presence.is_empty())
            && count(self.words, galaxy!("ConditionalChild50"))? != 1
        {
            return Err("Damaged conditional family validator".into());
        }
        for (tag, records) in [
            ("ConditionalWindow50", &conditional),
            ("RetainedWindow50", &retained),
            ("PresenceWindow50", &presence),
        ] {
            for record in records {
                let claims = if tag == "ConditionalWindow50" {
                    &mut startup
                } else {
                    &mut pending
                };
                if !claims.remove(record[1]) || !occupied.insert(record[1]) {
                    return Err(format!("Invalid {tag} inventory"));
                }
                self.family(record, tag)?;
            }
        }
        if !startup.is_empty() || !pending.is_empty() {
            return Err("Incomplete conditional dialog inventory".into());
        }
        self.scroll(&conditional)?;
        self.parked(&mut occupied)?;
        self.stages(&mut occupied)?;
        self.isolated(&surfaces, &mut occupied)?;
        self.lists(&mut occupied)?;
        if !occupied.is_subset(&names) {
            return Err("Missing builder surfaces".into());
        }
        if surfaces.is_empty() && !pairs {
            if self.words.contains(&"UMSF50_BuilderSurface") {
                return Err("Unreported UI builder surface".into());
            }
            return Ok(());
        }
        self.templates()?;
        if self
            .words
            .iter()
            .filter(|&&w| w == "UMSF50_BuilderSurface")
            .count()
            != 2 * surfaces.len() + 1 + usize::from(pairs)
        {
            return Err("Incomplete UI builder surface inventory".into());
        }
        let mut keys = HashSet::new();
        for entry in surfaces {
            if !keys.insert(entry[2]) {
                return Err(format!("Duplicate UI builder key {}", entry[2]));
            }
            self.surface(entry, &occupied)?;
        }
        if pairs || !histories.is_empty() {
            journals::verify_index(self.words, self.rows, self.packed, &self.index)?;
        }
        Ok(())
    }
}

pub fn inputs(words: &[&str], rows: &[String]) -> Check<()> {
    Script::new(words, rows, false)?.inputs()
}
pub fn scroll(words: &[&str], rows: &[String], packed: bool) -> Check<()> {
    Script::new(words, rows, packed)?.scroll(&rows_of(rows, "ConditionalWindow50")?)
}
/// Share the trigger for final validation between the compiler and the
/// independent archive audit. A map can own a journal without a staged image.
pub fn verify_linked(words: &[&str], rows: &[String]) -> Check<()> {
    super::private::verify(words, rows)?;
    if rows.iter().any(|row| {
        matches!(
            row.split('\t').next(),
            Some(
                "ImagePair"
                    | "StagedWindow53"
                    | "ConditionalWindow50"
                    | "RetainedWindow50"
                    | "PresenceWindow50"
                    | "FamilyHistory50"
                    | "RepeatedFactory61"
                    | "PairHistory50"
            )
        )
    }) || words.iter().any(|w| {
        matches!(
            *w,
            "UMSF53_StagedWindow"
                | "UMSF57_ConditionalRaw"
                | "UMSF50_Publish"
                | "UMSF50_ConditionalChild"
        )
    }) {
        verify(words, rows, true)?;
    }
    Ok(())
}

pub fn verify(words: &[&str], rows: &[String], packed: bool) -> Check<()> {
    Script::new(words, rows, packed)?.verify()
}

#[test]
fn relative_windows_require_a_private_owner_and_a_report() {
    for helper in ["UMSF71_Link", "UMSF71_Detach"] {
        assert!(verify_linked(&[helper], &[]).is_err());
    }
    assert!(verify_linked(&[], &["RelativeRoot71\tDialog\troot\tpanel".into()]).is_err());
}

#[test]
fn retained_only_maps_cannot_skip_archive_validation() {
    verify_linked(&[], &[]).unwrap();
    for row in [
        "RetainedWindow50\tDialog\ts.win\tBuild\t1\ts.btn",
        "FamilyHistory50\tDialog\ts.win\ts.btn\tmissing",
        "ConditionalWindow50\tDialog\ts.win\tStart\tstartup\ts.btn",
    ] {
        assert!(verify_linked(&[], &[row.into()]).is_err(), "{row}");
    }
    let body = galaxy!("ConditionalRaw57");
    let changed = body.replace("kind+2", "kind+1");
    assert_ne!(body, changed);
    assert!(dependency(&lex(&changed).unwrap(), "projected family guard", body).is_err());
}

#[test]
fn staged_validator_requires_one_intact_raw_or_linked_body() {
    let source = crate::transfer::builder_surfaces::records::stages::runtime();
    let linked = rewrite(&source, Pass::Table).unwrap();
    let verify = |code: &str| dependency(&lex(code).unwrap(), "staged window", &source);
    assert_ne!(lex(&source).unwrap(), lex(&linked).unwrap());
    verify(&source).unwrap();
    verify(&linked).unwrap();
    assert!(verify(&format!("{source}\n{linked}")).is_err());
    assert!(verify(&linked.replace("late!=first", "late==first")).is_err());
}
