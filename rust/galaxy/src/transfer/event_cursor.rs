//! A click ID passed to a waiting trigger is an event value. Registering it
//! as an owned control would snapshot whichever widget now occupies the ID.
//! Require a unique producer and a read immediately following its wait.
use super::{cursor_copies::inside, Output, Phase, Plan, Row};
use crate::{
    calls::Syntax,
    packed::{delimiters, positions, tokens, Words},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const TAG: &str = "EventCursor72\tControl\t";
const DETAIL: &str = "Click value read after a matching event wait.";
const SAVE: &str = galaxy!("EventCursor72Save");
const CHECK: &str = galaxy!("EventCursor72Check");
const APPLY: &str = galaxy!("EventCursor72Apply");

#[derive(Debug, PartialEq, Eq)]
pub struct Event {
    trigger: String,
    callback: String,
    temp: String,
}

fn unique(w: Words, pat: Words) -> Option<usize> {
    let mut hits = positions(w, pat);
    let at = hits.next()?;
    hits.next().is_none().then_some(at)
}
fn name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && s.chars().all(crate::word)
}
fn owner<'a>(w: Words<'a>, ends: &[usize], index: usize) -> Option<(&'a str, Range<usize>)> {
    (1..index).rev().find_map(|i| {
        if w[i] != "{" || w[i - 1] != ")" || ends[i] <= index {
            return None;
        }
        // The archive index only maps opening delimiters to closing ones.
        let open = (2..i).rev().find(|&j| w[j] == "(" && ends[j] == i - 1)?;
        (open >= 2 && w[open - 2] == "bool" && name(w[open - 1]))
            .then(|| (w[open - 1], i + 1..ends[i]))
    })
}

// Every reference must be accounted for. The callback has no suspension
// between its runActions guard and the event read, or after the publication.
fn inspect(
    w: Words,
    ends: &[usize],
    field: &str,
    skip: &[Range<usize>],
    lowered: bool,
) -> Option<(Event, usize, usize)> {
    let refs: Vec<_> = positions(w, &[field])
        .filter(|i| !skip.iter().any(|r| r.contains(i)))
        .collect();
    if refs.len() != 4 {
        return None;
    }
    let declaration = unique(w, &["int", field, ";"])? + 1;
    let init = unique(w, &[field, "=", "c_invalidDialogControlId", ";"])?;
    let write = unique(w, &[field, "=", "EventDialogControl", "(", ")", ";"])?;
    let read = *refs
        .iter()
        .find(|&&i| ![declaration, init, write].contains(&i))?;
    let (callback, body) = owner(w, ends, write)?;
    let (reader, handler) = owner(w, ends, read)?;
    if reader == callback || read < 3 || w[read - 1] != "=" || w.get(read + 1) != Some(&";") {
        return None;
    }
    let temp = w[read - 2];
    let b = &w[handler.clone()];
    if !name(temp)
        || unique(b, &["int", temp, ";"]).is_none()
        || !b[read + 2 - handler.start..]
            .windows(2)
            .any(|p| p == [temp, "=="])
    {
        return None;
    }
    // The local is only a comparison operand. A suspended worker may spill
    // it to its private integer slot, but no other alias or property read
    // is allowed. Check this again on the archive after worker lowering.
    for j in positions(b, &[temp]) {
        let prev = &b[..j];
        let tail = &b[j + 1..];
        if (prev.ends_with(&["int"]) && tail.starts_with(&[";"]))
            || (handler.start + j == read - 2)
            || (prev.ends_with(&["("]) && tail.starts_with(&["=="]))
        {
            continue;
        }
        let spill = |s: &str| {
            s.strip_prefix("uwDataint")
                .is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
        };
        if lowered
            && ((matches!(prev, [..,slot,"[","uwSlot","]","="] if spill(slot))
                && tail.starts_with(&[";"]))
                || matches!(tail, ["=",slot,"[","uwSlot","]",";",..] if spill(slot)))
        {
            continue;
        }
        return None;
    }
    let actions = &w[body.start..write];
    let held = tokens("if(UMSX_Held()){return true;}").ok()?;
    let actions = actions.strip_suffix(held.as_slice()).unwrap_or(actions);
    let guard = tokens("if(!runActions){return true;}").ok()?;
    let conditions = actions.strip_suffix(guard.as_slice())?;
    if !conditions.is_empty()
        && (!conditions.starts_with(&["if", "(", "testConds", ")", "{"])
            || ends[body.start + 4] + 1 != body.start + conditions.len()
            || conditions
                .windows(2)
                .any(|p| p[0] == "return" && p[1] != "false"))
    {
        return None;
    }
    if !matches!(actions.last(), Some(&"}"))
        || actions
            .windows(2)
            .any(|p| p[1] == "(" && name(p[0]) && !matches!(p[0], "if" | "UMSX_Held"))
    {
        return None;
    }
    match w.get(write + 6..body.end)? {
        ["return", "true", ";"] => (),
        [player, "=", "EventPlayer", "(", ")", ";", "return", "true", ";"] if name(player) => (),
        _ => return None,
    }
    let quoted = format!("\"{callback}\"");
    let site = unique(w, &["=", "TriggerCreate", "(", &quoted, ")", ";"])?;
    let trigger = *w.get(site.checked_sub(1)?)?;
    if !name(trigger)
        || unique(w, &["trigger", trigger, ";"]).is_none()
        || unique(w, &[trigger, "="]).is_none()
    {
        return None;
    }
    let register = *w.get(site + 6)?;
    if !matches!(
        register,
        "TriggerAddEventDialogControl" | "UMSX_TriggerAddEventDialogControl"
    ) || w.get(site + 7..site + 17)?
        != [
            "(",
            trigger,
            ",",
            "c_playerAny",
            ",",
            "c_invalidDialogControlId",
            ",",
            "c_triggerControlEventTypeClick",
            ")",
            ";",
        ]
    {
        return None;
    }
    let wait = ["TriggerWaitForTrigger", "(", trigger, ",", "true", ")", ";"];
    let at = if !lowered {
        let start = read.checked_sub(9)?;
        if w.get(start..start + 7)? != wait
            || !matches!(w.get(start.checked_sub(1)?)?, &"{" | &";" | &"}")
        {
            return None;
        }
        start
    } else {
        // Both normal and resumed execution must wait on the same trigger.
        // A stale generation returns before it can consume the new event.
        let tail = tokens("if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }").ok()?;
        let guard = tokens("} if (uwPc==0) {").ok()?;
        let normal = read.checked_sub(2 + guard.len() + tail.len() + wait.len())?;
        let after = normal + wait.len();
        if normal < handler.start
            || w[normal..after] != wait
            || w[after..after + tail.len()] != tail
            || w[after + tail.len()..read - 2] != guard
        {
            return None;
        }
        let resume = unique(&w[handler.start..normal], &wait)? + handler.start;
        let reset = tokens("uwPc=0; } else if (uwPc==0) {").ok()?;
        let i = resume + wait.len();
        if w.get(i..i + tail.len())? != tail
            || w.get(i + tail.len()..i + tail.len() + reset.len())? != reset
        {
            return None;
        }
        normal
    };
    Some((
        Event {
            trigger: trigger.into(),
            callback: callback.into(),
            temp: temp.into(),
        },
        write + 2,
        at,
    ))
}

pub fn collect<'a>(
    paths: impl Iterator<Item = &'a str>,
    source: &str,
    tree: &Value,
    includes: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, Event>, String> {
    let mut candidates: BTreeSet<_> = paths.filter(|s| name(s)).collect();
    let mut result = BTreeMap::new();
    if candidates.is_empty() || tree["errors"].as_array().is_none_or(|e| !e.is_empty()) {
        return Ok(result);
    }
    for src in includes {
        for token in tokens(src.trim_start_matches('\u{feff}'))? {
            candidates.remove(token);
        }
    }
    let syntax = Syntax::parse(source)?;
    let w: Vec<_> = syntax.items.iter().map(|t| t.text).collect();
    let calls = tree["calls"].as_array().ok_or("Missing event call tree")?;
    for field in candidates {
        let Some((proof, write, wait)) = inspect(&w, &syntax.closes, field, &[], false) else {
            continue;
        };
        let owns = |i: usize, function: &str| {
            calls.iter().any(|c| {
                c[0].as_u64() == Some(syntax.items[i].start as u64)
                    && c[3] == w[i]
                    && c[2]
                        .as_u64()
                        .is_some_and(|id| tree["functions"][id as usize][2] == function)
            })
        };
        let Some((reader, _)) = owner(&w, &syntax.closes, wait) else {
            continue;
        };
        if owns(write, &proof.callback) && owns(wait, reader) {
            result.insert(field.to_owned(), proof);
        }
    }
    Ok(result)
}
impl Event {
    fn note(&self, path: &str) -> String {
        format!(
            "{TAG}{path}\t{}\t{}\t{}",
            self.trigger, self.callback, self.temp
        )
    }
    pub fn step(&self, row: &Row) -> Result<Output, String> {
        if row.kind != "Control" || row.path != row.field || !row.axes.is_empty() {
            return Err("Expected scalar click value".into());
        }
        let mut out = Output::default();
        match row.phase {
            Phase::Save => {
                out.code = SAVE.replace("@field", &row.field);
                out.checks = row.begin();
                out.checks.extend(row.finish(CHECK)?);
                out.report.push(self.note(&row.path));
                out.report.push(format!("Supported\tControl\t{}\t{DETAIL} Stored as a checked integer, without widget ownership.",row.path));
            }
            Phase::Prepare => out.code = APPLY.replace("@field", &row.field),
            Phase::Refresh | Phase::Restore => (),
        }
        Ok(out)
    }
}

pub(super) fn verify<'a>(
    w: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let proofs: Vec<_> = rows.iter().filter(|r| r.starts_with(TAG)).collect();
    let n = proofs.len();
    for suffix in ["\"UMS.Event72\"", "\"UMS.EventText72\""] {
        if positions(w, &["k", "+", suffix]).count() != 4 * n {
            return Err("Unreported click storage or missing payload".into());
        }
    }
    if rows
        .iter()
        .filter(|r| r.starts_with("Supported\tControl\t") && r.contains(DETAIL))
        .count()
        != n
    {
        return Err("Inconsistent click value inventory".into());
    }
    if n == 0 {
        return Ok(());
    }
    let ends = delimiters(w)?;
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut fields = BTreeSet::new();
    for proof in proofs {
        let field = proof[TAG.len()..].split('\t').next().unwrap_or_default();
        if !name(field)
            || !fields.insert(field)
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tControl\t{field}\t{DETAIL}")))
        {
            return Err("Invalid click value proof".into());
        }
        let mut skip = vec![];
        for (phase, function, code) in [
            (Phase::Save, "UMS_AutoSave", SAVE),
            (Phase::Prepare, "UMS_AutoPrepareFields", APPLY),
            (Phase::Save, "UMS_AutoCheckFields", CHECK),
        ] {
            let row = plan.row(field, "Control", vec![], phase)?;
            let mut lines = row.begin();
            lines.extend(row.finish(&code.replace("@field", field))?);
            skip.push(inside(w, &ends, function, &lines.join("\n"))?);
        }
        let Some((actual, _, _)) = inspect(w, &ends, field, &skip, true) else {
            return Err(format!(
                "Missing click producer or guarded wait for {field}"
            ));
        };
        if actual.note(field) != *proof {
            return Err(format!("Changed event identity for {field}"));
        }
    }
    for source in includes {
        if tokens(source.trim_start_matches('\u{feff}'))?
            .iter()
            .any(|s| fields.contains(s))
        {
            return Err("Click value accessed by include".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PACKED: &str = r#"
int message;
trigger gate;
void InitGlobals(){message=c_invalidDialogControlId;}
bool Producer(bool testConds,bool runActions){
    if(!runActions){return true;}
    if(UMSX_Held()){return true;}
    message=EventDialogControl();
    return true;
}
void Init(){
    gate=TriggerCreate("Producer");
    UMSX_TriggerAddEventDialogControl(gate,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
bool Worker(){
    int choice;
    if(uwPc==2){
        TriggerWaitForTrigger(gate,true);
        if(!UMSW_EndBlock(uwSlot,uwGeneration)){return true;}
        uwPc=0;
    } else if(uwPc==0){
        uwDataint8[uwSlot]=choice;
        TriggerWaitForTrigger(gate,true);
        if(!UMSW_EndBlock(uwSlot,uwGeneration)){return true;}
    }
    if(uwPc==0){choice=message;}
    if(uwPc==0 && (choice==button)){return true;}
    return false;
}
"#;

    #[test]
    fn both_worker_paths_must_receive_the_same_click() {
        let parse = |s: &str| {
            let words = tokens(s).unwrap();
            let ends = delimiters(&words).unwrap();
            inspect(&words, &ends, "message", &[], true).is_some()
        };
        assert!(parse(PACKED));
        for altered in [
            PACKED.replacen("WaitForTrigger(gate", "WaitForTrigger(other", 1),
            PACKED.replace("if(uwPc==0){choice", "if(uwPc==1){choice"),
            PACKED.replace("uwSlot,uwGeneration", "uwSlot,uwEpoch"),
            PACKED.replace("choice==button", "choice==button || Unsafe(choice)"),
            PACKED.replace("EventDialogControl();", "EventDialogControl(); Wait(1,0);"),
        ] {
            assert!(!parse(&altered), "{altered}")
        }
    }
}
