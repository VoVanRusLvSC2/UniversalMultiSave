//! Follow the exact storage address inside each generated phase. A property
//! write counts only after the factory assigned and checked that very child.
use super::super::{CHECK, RESET, SAVE};
use super::{key, Inventory};
use std::collections::{HashMap, HashSet};
const RESTORE: &str = "UMS_AutoRestore";

pub(in crate::transfer::registry::packed) fn local(word: &str) -> &str {
    if let Some(name) = word.strip_prefix("umsLocal_") {
        let short = name.trim_end_matches('_');
        if short == "k"
            || short
                .strip_prefix('i')
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            return short;
        }
    }
    word
}

pub(super) fn address(base: &str, path: &str, all: bool) -> String {
    let mut result = base.to_owned();
    for axis in path
        .split('[')
        .skip(1)
        .filter_map(|s| s.split_once(']').map(|p| p.0))
    {
        let valid = if all {
            !axis.is_empty() && axis.chars().all(|c| c == '_' || c.is_alphanumeric())
        } else {
            axis.strip_prefix('i')
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        };
        if valid {
            result.push_str(&format!("+\"_\"+IntToString({axis})"))
        }
    }
    result
}

struct Script<'a> {
    words: &'a [&'a str],
    ends: &'a [usize],
}
impl Script<'_> {
    fn join(&self, start: usize, end: usize) -> Result<String, String> {
        let slice = self
            .words
            .get(start..end)
            .ok_or("Truncated owner operation")?;
        Ok(slice.iter().map(|t| local(t)).collect())
    }

    fn call_end(&self, i: usize) -> Result<usize, String> {
        if self.words.get(i + 1) != Some(&"(") {
            return Err("Expected owner operation".into());
        }
        Ok(self.ends[i + 1])
    }

    fn check_key(&self, i: usize, child: &str, phase: &str) -> Result<usize, String> {
        let fail = || format!("Wrong control key for {child} in {phase}");
        let end = i
            + self.words[i..]
                .iter()
                .position(|t| *t == ";")
                .ok_or_else(fail)?
            + 1;
        if i < 2 || self.join(i - 2, end)? != format!("k={};", address(self.words[i], child, false))
        {
            return Err(fail());
        }
        Ok(end)
    }

    fn destination(&self, call: usize, child: &str) -> Result<(), String> {
        let start = self.words[..call]
            .iter()
            .rposition(|t| matches!(*t, ";" | "{" | "}"))
            .map_or(0, |i| i + 1);
        if self.join(start, call)? != format!("{child}=") {
            return Err(format!("Wrong native control destination for {child}"));
        }
        let gate = self.call_end(call)? + 1;
        if !self.words[gate..].starts_with(&[";", "if", "("]) {
            return Err(format!("Missing native property gate for {child}"));
        }
        let brace = self.ends[gate + 2] + 1;
        if self.words.get(brace) != Some(&"{")
            || self.join(gate + 3, brace - 1)? != format!("{child}>0")
        {
            return Err(format!("Wrong native property gate for {child}"));
        }
        if self.join(brace + 1, self.ends[brace])? != format!("UMSX_Control(k,{child},false);") {
            return Err(format!("Wrong native property target for {child}"));
        }
        Ok(())
    }

    fn window(
        &self,
        phase: &str,
        at: usize,
        current: Option<usize>,
        pending: &mut HashSet<String>,
        inventory: &Inventory,
    ) -> Result<(), String> {
        let restoring = phase == RESTORE;
        let error = if restoring {
            "Wrong window readback handle"
        } else {
            "Wrong graph factory"
        };
        let end = self.call_end(at)?;
        let parent = self.join(at + 4, end)?;
        let index = current.ok_or(error)?;
        if self.words[index] != key(&parent, "Dialog") || !pending.remove(&parent) {
            return Err(error.into());
        }
        let start = self.check_key(index, &parent, phase)?;
        if restoring {
            if let Some(mask) = inventory.persistent.get(&parent) {
                let check = if let Some(anchor) = inventory.relative.get(&parent) {
                    let address = key(anchor, "Dialog");
                    if anchor.contains('[') {
                        let name = crate::transfer::window_slots::page_name(&parent);
                        format!("{name}(k,{parent},2)")
                    } else if parent.contains('[') {
                        format!("UMSF67_AnchoredCell(k,{parent},{address},{anchor},2,{mask})")
                    } else {
                        format!("UMSF50_Relative(k,{parent},{address},{anchor},2)")
                    }
                } else {
                    format!("UMSF49_FixedCell(k,{parent},{mask},false)")
                };
                let guard = format!("if(!UMSF49_VerifyWindow(k,{parent})||!{check}){{return;}}");
                if !self.words[start..].starts_with(&super::lex(&guard)?) {
                    return Err(format!("Changed persistent readback guard for {parent}"));
                }
            } else if self.join(start, end + 6)?
                != format!("if(!UMSF49_VerifyWindow(k,{parent})){{return;}}")
            {
                return Err("Window mismatch must interrupt restore".into());
            }
        } else {
            if inventory.pages.contains(&parent) {
                if self.join(start, end + 2)? != format!("{parent}=UMSF106_Replace(k,{parent});") {
                    return Err(format!("Wrong page replacement {parent}"));
                }
                return Ok(());
            }
            let expected=format!("if({parent}<=0&&UMS_LoadBool(k+\"Live\")){{{parent}=UMSF49_ResolveWindow(k,{parent});}}");
            if self.join(start, end + 3)? != expected {
                return Err(format!(
                    "Wrong graph allocation guard or destination for {parent}"
                ));
            }
        }
        Ok(())
    }
}

impl Inventory {
    // In a menu the history pass creates the window and publishes the
    // winning child together. Prove both assignments in that pass before
    // accepting it as the producer for a raw, independently styled child.
    fn layered_children<'a>(
        &'a self,
        words: &[&str],
        ends: &[usize],
    ) -> Result<Vec<&'a String>, String> {
        let mut children = Vec::new();
        if self.split.is_empty() {
            return Ok(children);
        }
        let mut starts = crate::packed::positions(
            words,
            &["bool", "UMSF95_Layers", "(", "int", "phase", ")", "{"],
        );
        let Some(first) = starts.next() else {
            return Ok(children);
        };
        if starts.next().is_some() {
            return Err("Duplicate layer publisher".into());
        }
        let body = &words[first + 7..ends[first + 6]];
        let has = |w: &[&str], s: &str| -> Result<bool, String> {
            Ok(crate::packed::positions(w, &super::lex(s)?).take(2).count() == 1)
        };
        for (child, parent) in &self.split {
            let owner = key(parent, "Dialog");
            let publish = format!("if (phase==3) {{ {parent}=UMSF95_Current({owner}); }}");
            if !has(body, &publish)? {
                continue;
            }
            let prefix = format!("if (phase==3) {{ {child}=UMSF121_Value(");
            let lhs = super::lex(&prefix)?;
            let mut sites = crate::packed::positions(body, &lhs);
            let i = sites.next().ok_or("Missing layered child assignment")? + lhs.len();
            let group = body.get(i).ok_or("Missing menu group")?;
            let tag = body.get(i + 2).ok_or("Missing menu tag")?;
            if sites.next().is_some() || !has(words,&format!("if(key=={owner}){{return {group};}}"))?
                || !has(body,&format!("{prefix}{group},{tag},n);}} else if(!UMSF121_Ref({group},{tag},{child},phase,n)){{return false;}}"))? {
                return Err(format!("Invalid layered transfer for {child}"));
            }
            children.push(child);
        }
        Ok(children)
    }

    fn suffix(&self, child: &str, parent: &str, saving: bool) -> String {
        if saving {
            if let Some((root, expr)) = self.edges.get(child) {
                return format!(",true,{}", address(&key(root, "Dialog"), expr, true));
            }
            // The conditional owner is a whole ordered roster. Its preflight
            // refers to the same parent cell, including the loop index.
            if self.choices.get(child).map(String::as_str) == Some(parent) {
                return format!(",true,{}", address(&key(parent, "Dialog"), parent, true));
            }
            if self.split.get(child).map(String::as_str) == Some(parent) {
                return format!(",true,{}", key(parent, "Dialog"));
            }
        }
        format!(",{saving},\"\"")
    }

    pub(super) fn phases(
        &self,
        words: &[&str],
        ends: &[usize],
        repairs: &HashSet<usize>,
    ) -> Result<(), String> {
        let script = Script { words, ends };
        let mut readback = self.eager.clone();
        readback.extend(self.roots.keys().cloned());
        readback.extend(self.persistent.keys().cloned());
        let mut pending: HashSet<_> = self.roots.keys().cloned().collect();
        let mut created = HashSet::new();
        let mut phases = HashSet::new();
        for (i, pair) in words.windows(2).enumerate() {
            let phase = pair[0];
            if pair[1] != "(" || !matches!(phase, CHECK | SAVE | RESET | RESTORE) {
                continue;
            }
            let start = ends[i + 1] + 1;
            if words.get(start) != Some(&"{") {
                continue;
            }
            if !phases.insert(phase) {
                return Err(format!("Duplicate owner phase {phase}"));
            }
            let saving = phase != RESET;
            let mut seen = HashSet::new();
            let mut ops: HashMap<&str, Vec<&str>> = HashMap::new();
            let mut current = None;
            for j in start + 1..ends[start] {
                if phase != RESTORE && repairs.contains(&j) {
                    continue;
                }
                let token = words[j];
                update_key(words, j, &mut current);
                if current == Some(j) && phase != RESTORE {
                    if let Some((child, _)) = self.claims.get(token) {
                        script.check_key(j, child, phase)?;
                    }
                }
                if phase == RESTORE {
                    if token == "UMSF49_VerifyWindow" {
                        script.window(phase, j, current, &mut readback, self)?;
                    }
                    continue;
                }
                if phase == RESET {
                    if token == "UMSF95_Layers"
                        && words[..j].ends_with(&["if", "(", "!"])
                        && words[j + 1..]
                            .starts_with(&["(", "3", ")", ")", "{", "return", ";", "}"])
                    {
                        for child in self.layered_children(words, ends)? {
                            if !created.insert(child) {
                                return Err("Repeated layered child publication".into());
                            }
                        }
                    }
                    if matches!(token, "UMSF49_ResolveWindow" | "UMSF106_Replace") {
                        script.window(phase, j, current, &mut pending, self)?;
                    }
                    if let Some(children) = self.factories.get(token) {
                        if !words[j + 1..].starts_with(&["(", ")", ";"]) {
                            return Err("Invalid split window builder call".into());
                        }
                        for child in children {
                            if !created.insert(child) {
                                return Err("Repeated split window builder".into());
                            }
                        }
                    }
                }
                let id = current.map(|p| words[p]).unwrap_or("");
                match token {
                    "UMSF48_LiveOwner" => {
                        let (child, parent) = self
                            .claims
                            .get(id)
                            .ok_or_else(|| format!("Unreported live UI check in {phase}"))?;
                        if script.join(j + 2, script.call_end(j)?)?
                            != format!("k,{child},{parent},{saving}")
                        {
                            return Err(format!("Wrong live UI check for {child} in {phase}"));
                        }
                        if !seen.insert(id) {
                            return Err(format!(
                                "Missing or duplicate live UI check for {child} in {phase}"
                            ));
                        }
                    }
                    "UMSF48_CheckRaw" | "UMSF48_SaveRaw" | "UMSF48_PrepareRaw" => {
                        let (child, parent, native) = self
                            .raw
                            .get(id)
                            .ok_or_else(|| format!("Unreported native control in {phase}"))?;
                        let suffix = if token == "UMSF48_CheckRaw" {
                            self.suffix(child, parent, saving)
                        } else {
                            String::new()
                        };
                        if !seen.contains(id)
                            || script.join(j + 2, script.call_end(j)?)?
                                != format!("k,{child},{parent},{native}{suffix}")
                        {
                            return Err(format!(
                                "Wrong native control check for {child} in {phase}"
                            ));
                        }
                        if token == "UMSF48_PrepareRaw" {
                            if self
                                .edges
                                .get(child)
                                .is_some_and(|(root, _)| pending.contains(root))
                            {
                                return Err(format!("Missing or late graph parent for {child}"));
                            }
                            if self.split.contains_key(child) && !created.contains(child) {
                                return Err(format!(
                                    "Missing or late split window builder for {child}"
                                ));
                            }
                            script.destination(j, child)?;
                        }
                        ops.entry(id).or_default().push(token);
                    }
                    _ => {}
                }
            }
            let required: &[&str] = match phase {
                CHECK => &["UMSF48_CheckRaw"],
                SAVE => &["UMSF48_SaveRaw"],
                RESET => &["UMSF48_CheckRaw", "UMSF48_PrepareRaw"],
                _ => continue,
            };
            for (id, (child, _)) in &self.claims {
                if self.raw.contains_key(id)
                    && ops.get(id.as_str()).map(Vec::as_slice) != Some(required)
                {
                    return Err(format!(
                        "Missing or reordered native control operations for {child} in {phase}"
                    ));
                }
                if !seen.contains(id.as_str()) {
                    return Err(format!(
                        "Missing or duplicate live UI check for {child} in {phase}"
                    ));
                }
            }
        }
        if !readback.is_empty() {
            return Err("Missing window readback".into());
        }
        if !pending.is_empty() {
            return Err("Missing window graph factory".into());
        }
        if self.split.len() != created.len() {
            return Err("Repeated split window builder".into());
        }
        if self.count != 0
            && [CHECK, SAVE, RESET]
                .iter()
                .any(|name| !phases.contains(name))
        {
            return Err("Missing live owner phase".into());
        }
        Ok(())
    }
}

// The most recent assignment owns the next call. A computed key, even
// between an otherwise correct assignment and a call, revokes the proof.
pub(super) fn update_key(words: &[&str], i: usize, slot: &mut Option<usize>) {
    // The Galaxy lexer exposes compound assignments as separate tokens.
    // Key concatenation inside a function argument must keep its address.
    let direct = i > 0
        && local(words[i - 1]) == "k"
        && matches!(words[i], "=" | "+=" | "-=")
        && words.get(i + 1) != Some(&"=");
    let compound = i >= 2
        && local(words[i - 2]) == "k"
        && matches!(words[i - 1], "+" | "-")
        && words[i] == "=";
    if direct || compound {
        *slot = None;
    }
    if i >= 2 && local(words[i - 2]) == "k" && words[i - 1] == "=" && words[i].starts_with("\"A") {
        *slot = Some(i);
    }
}

pub fn verify_cursor(
    words: &[&str],
    rows: &[String],
    guarded: &crate::transfer::Routes,
) -> Result<(), String> {
    use super::super::PREP;
    use super::{endpoints, lex};
    let mut built = HashSet::new();
    let mut decorations = HashSet::new();
    let mut startup = HashSet::new();
    let mut records = HashMap::new();
    let failure = "Incomplete dialog cursor ownership";
    for row in rows {
        if !row.starts_with("CursorOwner49\t")
            && !row.starts_with("BuilderControl49\t")
            && !row.starts_with("Decoration49\t")
            && !row.starts_with("CursorStartup49\t")
        {
            continue;
        }
        let parts: Vec<_> = row.split('\t').collect();
        match parts.as_slice() {
            ["BuilderControl49", _, child, _, _, "Raw48", ..] => {
                built.insert(*child);
            }
            ["Decoration49", _, child, ..] => {
                decorations.insert(*child);
            }
            ["CursorStartup49", _, child, ..] => {
                startup.insert(*child);
            }
            ["CursorOwner49", "Control", child, parent] => {
                if records.insert(*child, *parent).is_some() {
                    return Err(failure.into());
                }
            }
            ["CursorOwner49", ..] => return Err(failure.into()),
            _ => {}
        }
    }
    built.extend(decorations.intersection(&startup).copied());
    let expected: HashMap<_, _> = guarded
        .iter()
        .filter(|(child, _)| built.contains(child.as_str()))
        .map(|(child, parent)| (child.as_str(), parent.as_str()))
        .collect();
    if expected != records {
        return Err(failure.into());
    }
    if records.is_empty() {
        return Ok(());
    }
    let helper = "UMSF49_CursorOwner";
    let template = lex(galaxy!("CursorOwner49"))?;
    if words.iter().filter(|w| **w == helper).count() != 1 + 3 * records.len()
        || words
            .windows(template.len())
            .filter(|w| *w == template.as_slice())
            .count()
            != 1
    {
        return Err("Changed cursor evidence transfer".into());
    }
    let bindings: HashMap<_, _> = records.keys().map(|c| (key(c, "Control"), *c)).collect();
    let ends = endpoints(words)?;
    let script = Script { words, ends: &ends };
    let mut seen = HashSet::new();
    for (start, pair) in words.windows(2).enumerate() {
        let name = pair[0];
        let phase = match name {
            SAVE => 0,
            CHECK => 1,
            PREP => 2,
            _ => continue,
        };
        if pair[1] != "(" {
            continue;
        }
        let brace = ends[start + 1] + 1;
        if words.get(brace) != Some(&"{") {
            continue;
        }
        let mut current = None;
        for i in brace + 1..ends[brace] {
            update_key(words, i, &mut current);
            if words[i] != helper {
                continue;
            }
            let index = current.ok_or("Missing cursor address")?;
            let child = bindings.get(words[index]).ok_or("Missing cursor address")?;
            let parent = records[child];
            script.check_key(index, child, name)?;
            let args = if phase == 1 {
                "0,0".into()
            } else {
                format!("{child},{parent}")
            };
            let stop = if phase == 0 {
                "return;"
            } else {
                "returnfalse;"
            };
            let check = format!(
                "if(!{helper}(k,{},{args},{phase})){{{stop}}}",
                key(parent, "Dialog")
            );
            let end = script.call_end(i)? + if phase == 0 { 6 } else { 7 };
            if script.join(i.saturating_sub(3), end)? != check || !seen.insert((*child, phase)) {
                return Err(format!("Wrong cursor witness {child} in {name}"));
            }
        }
    }
    if seen.len() != 3 * records.len() {
        return Err("Missing cursor transfer phase".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn list_parent_key_keeps_the_axis_only_for_the_recorded_preflight() {
        let mut inventory = super::Inventory::default();
        inventory
            .choices
            .insert("list[i0]".into(), "menu[i0]".into());
        let base = super::key("menu[i0]", "Dialog");
        let suffix = inventory.suffix("list[i0]", "menu[i0]", true);
        assert_eq!(suffix, format!(r#",true,{base}+"_"+IntToString(i0)"#));
        assert_eq!(
            inventory.suffix("list[i0]", "other[i0]", true),
            ",true,\"\""
        );
        assert_eq!(
            inventory.suffix("list[i0]", "menu[i0]", false),
            ",false,\"\""
        );
    }

    use super::*;
    #[test]
    fn invalidate_address_on_all_key_writes() {
        for expression in [
            r#"k="foreign";"#,
            "k=lookup();",
            r#"umsLocal_k_+="suffix";"#,
            "k += other;",
        ] {
            let words = crate::tokens(expression)
                .map(|t| t.unwrap().text)
                .collect::<Vec<_>>();
            let mut slot = Some(22);
            for i in 0..words.len() {
                update_key(&words, i, &mut slot);
            }
            assert_eq!(slot, None, "{expression}");
        }
        let words = ["k", "+", "other"];
        let mut slot = Some(22);
        for i in 0..words.len() {
            update_key(&words, i, &mut slot);
        }
        assert_eq!(slot, Some(22));
    }

    #[test]
    fn normalize_generated_locals_only() {
        assert_eq!(local("umsLocal_i0__"), "i0");
        assert_eq!(local("umsLocal_k_"), "k");
        assert_eq!(local("umsLocal_index"), "umsLocal_index");
        assert_eq!(local("\"umsLocal_i0__\""), "\"umsLocal_i0__\"");
    }
    #[test]
    fn preserve_expression_axis_order_and_constants() {
        assert_eq!(
            address("k", "gv_pages[i1].tab[2][i0]", true),
            r#"k+"_"+IntToString(i1)+"_"+IntToString(2)+"_"+IntToString(i0)"#
        );
        assert_eq!(
            address("k", "gv_pages[i1].tab[2][i0]", false),
            r#"k+"_"+IntToString(i1)+"_"+IntToString(i0)"#
        );
    }
}
