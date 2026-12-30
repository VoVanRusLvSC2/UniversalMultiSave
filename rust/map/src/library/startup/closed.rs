//! A private worker proves where execution resumes. To certify the trigger
//! itself we also require a closed effect set, a live handle witness, and
//! independent transfer plans for every field the callback touches.
use super::{Library, Manifest, Source};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use ums_galaxy::{calls::Syntax, inventory::domains::Domains};

#[derive(Clone, Debug, Default)]
pub(crate) struct Proof {
    units: BTreeSet<String>,
    stamps: BTreeSet<(String, String, String)>,
}

pub(super) fn witness(handle: &str, owner: u32) -> String {
    include_str!("../../../../../src/ums_scenario/galaxy/LibraryWitness.galaxy")
        .replace("\r\n", "\n")
        .replace("@source", handle)
        .replace("@owner", &owner.to_string())
}

fn words<'a>(src: &Source<'a>, (start, end): (usize, usize)) -> Vec<&'a str> {
    let first = src.items.partition_point(|t| t.start < start);
    src.items[first..]
        .iter()
        .take_while(|t| t.end <= end)
        .map(|t| t.text)
        .collect()
}

/// A helper can record an activity timestamp before yielding. The age codec
/// must independently establish that all subsequent reads use the same epoch.
fn stamp(src: &Source<'_>, facts: &Library, name: &str) -> Option<(String, String, String)> {
    let mut defs = facts.procedures.iter().filter(|(n, _, _)| n == name);
    let (_, args, body) = defs.next()?;
    if defs.next().is_some() {
        return None;
    }
    let args = words(src, *args);
    let body = words(src, *body);
    let ["int", arg] = args.as_slice() else {
        return None;
    };
    let [field, "[", index, "]", "=", "TimerGetElapsed", "(", clock, ")", ";"] = body.as_slice()
    else {
        return None;
    };
    if arg != index
        || facts.local.contains("TimerGetElapsed")
        || !facts
            .globals
            .get(*field)
            .is_some_and(|(k, n)| k == "fixed" && *n == 1)
        || !facts
            .globals
            .get(*clock)
            .is_some_and(|(k, n)| k == "timer" && *n == 0)
    {
        return None;
    }
    Some((name.into(), format!("{field}[i0]"), clock.to_string()))
}

pub(super) fn analyze(
    src: &Source<'_>,
    facts: &Library,
    callback: &str,
    events: &[String],
) -> Option<Proof> {
    if events != ["TriggerAddEventUnitClick"] {
        return None;
    }
    let (_, _, raw) = facts.bodies.get(callback)?;
    let body = Syntax::parse(raw).ok()?;
    let mut proof = Proof::default();
    for t in &body.items {
        if matches!(t.text, "=" | "for" | "while" | "do" | "++" | "--") {
            return None;
        }
        if let Some((kind, rank)) = facts.globals.get(t.text) {
            if kind != "unit" || *rank != 1 {
                return None;
            }
            proof.units.insert(format!("{}[i0]", t.text));
        }
    }
    if body
        .items
        .windows(2)
        .any(|p| matches!(p[0].text, "+" | "-") && p[0].text == p[1].text)
    {
        return None;
    }
    let mut created = 0;
    let mut waits = 0;
    let mut released = 0;
    for call in body.calls("") {
        match call.name {
            "if" | "return" => continue,
            "TextTagCreate" => created += 1,
            "Wait" if created == 1 => waits += 1,
            "TextTagDestroy" if waits == 1 => released += 1,
            "EventUnit"
            | "EventPlayer"
            | "UnitGetPosition"
            | "UnitGetOwner"
            | "PlayerName"
            | "PlayerGroupSingle"
            | "PlayerGetColorIndex"
            | "libNtve_gf_ConvertPlayerColorToColor"
            | "TextTagSetTime"
            | "TextTagSetColor"
            | "TextTagLastCreated" => {}
            name if created == 0 && waits == 0 => {
                if !body.items[call.index + 1..call.after]
                    .iter()
                    .map(|t| t.text)
                    .eq(["(", "EventPlayer", "(", ")", ")"])
                {
                    return None;
                }
                if !proof.stamps.insert(stamp(src, facts, name)?) {
                    return None;
                }
                continue;
            }
            _ => return None,
        }
        if facts.local.contains(call.name) || !facts.natives.contains(call.name) {
            return None;
        }
    }
    ((created, waits, released) == (1, 1, 1)).then_some(proof)
}

fn age_record(values: &Value, path: &str, clock: &str) -> bool {
    let Some(rows) = values["steps"].as_array() else {
        return false;
    };
    let mut records = rows.iter().filter(|v| v[0] == path);
    let Some(row) = records.next() else {
        return false;
    };
    let phases = &row[2];
    records.next().is_none()
        && values["types"][path] == "fixed"
        && phases[0][0]
            .as_str()
            .is_some_and(|s| s.contains(&format!("UMSF50_SaveAge(k,{clock},{path})")))
        && phases[0][1]
            .as_str()
            .is_some_and(|s| s.contains(&format!("UMSF50_CheckAge(k,{clock})")))
        && phases[1][0]
            .as_str()
            .is_some_and(|s| s.contains(&format!("{path}=UMSF50_LoadAge(k,{clock})")))
}

/// Locate the actual generated definition, ignoring prototypes, comments and
/// string literals. All Recovery offsets are character positions, not bytes.
fn worker_body(script: &str, id: u32) -> Option<&str> {
    let name = format!("UMSW_Run{id}");
    let header = ["bool", &name, "(", ")", "{"];
    let mut matched = 0;
    let mut depth = 0usize;
    let mut begin = 0;
    let mut span = None;
    for token in ums_galaxy::tokens(script) {
        let token = token.ok()?;
        if depth == 0 {
            if token.text == header[matched] {
                matched += 1;
            } else {
                matched = usize::from(token.text == "bool");
            }
            if matched == header.len() {
                if span.is_some() {
                    return None;
                }
                matched = 0;
                depth = 1;
                begin = token.end;
            }
        } else if token.text == "{" {
            depth += 1;
        } else if token.text == "}" {
            depth -= 1;
            if depth == 0 {
                span = Some((begin, token.start));
            }
        }
    }
    let (a, b) = span?;
    let byte = script.char_indices().nth(a)?.0;
    let size = script[byte..].char_indices().nth(b - a)?.0;
    script.get(byte..byte + size)
}

impl Proof {
    fn emitted(&self, script: &str, handle: &str, id: u32) -> bool {
        if !script.contains(&witness(handle, id)) {
            return false;
        }
        let Some(body) = worker_body(script, id) else {
            return false;
        };
        let Ok(worker) = Syntax::parse(body) else {
            return false;
        };
        let mut pins = 0;
        let mut sleeps = 0;
        let mut finishes = 0;
        let mut helpers = BTreeSet::new();
        for c in worker.calls("") {
            match c.name {
                "UMSW_CaptionPin" => pins += 1,
                "UMSW_Sleep" if pins == sleeps + 1 => sleeps += 1,
                "UMSW_CaptionFinish" if sleeps == 2 => finishes += 1,
                "TextTagDestroy" | "TextTagLastCreated" => return false,
                name if self.stamps.iter().any(|(n, _, _)| n == name) => {
                    // A side effect must be gated off on the resume path.
                    if !helpers.insert(name)
                        || c.index < 7
                        || !worker.items[c.index - 7..c.index]
                            .iter()
                            .map(|t| t.text)
                            .eq(["if", "(", "uwPc", "==", "0", ")", "{"])
                    {
                        return false;
                    }
                }
                _ => {}
            }
        }
        (pins, sleeps, finishes) == (2, 2, 1) && helpers.len() == self.stamps.len()
    }
}

pub(crate) fn confirmed(
    runtime: &crate::gui::assembly::ResultSet,
    bindings: &Manifest,
    domains: &Domains,
    values: &Value,
) -> HashMap<String, (u32, String)> {
    let mut result = HashMap::new();
    for (name, id) in &runtime.owners {
        let Some((_, Some(proof))) = bindings.get(name) else {
            continue;
        };
        if proof.units.iter().all(|path| {
            domains
                .fields
                .iter()
                .filter(|f| f.kind == "unit" && f.path == *path && f.axes.len() == 1)
                .count()
                == 1
        }) && proof
            .stamps
            .iter()
            .all(|(_, path, clock)| age_record(values, path, clock))
            && runtime
                .frames
                .workers
                .iter()
                .any(|(owner, h, sites)| owner == id && *h == format!("uwMap[{id}]") && *sites == 1)
            && proof.emitted(&runtime.frames.script, name, *id)
        {
            result.insert(name.clone(), (*id, format!("UMSW_LibraryEntry{id}")));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use ums_galaxy::effects::Effects;
    use ums_recovery::{
        analysis::Analysis,
        query::{Cache, Policy, Session},
    };

    #[test]
    fn recovery_requires_an_isolated_effect_and_an_exact_clock_writer() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut vm = Session::new(api.bundle("worker").unwrap(), false);
        let ast = Analysis {
            frontend: &api,
            worker: &mut vm,
            cache: &cache,
            policy: Policy::Memory,
        };
        let code = r#"
trigger hook;
timer sessionClock;
fixed[16] last;
unit[16] tokens;
void Mark(int player) { last[player]=TimerGetElapsed(sessionClock); }
bool OnClick(bool testConds,bool runActions){
    if(testConds){if(UnitGetOwner(EventUnit())==0){return false;}}
    if(!runActions){return true;}
    Mark(EventPlayer());
    if(tokens[UnitGetOwner(EventUnit())]==EventUnit()){
        TextTagCreate(PlayerName(EventPlayer()),20,UnitGetPosition(EventUnit()),0.0,true,false,PlayerGroupSingle(EventPlayer()));
        TextTagSetColor(TextTagLastCreated(),c_textTagColorText,libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex(EventPlayer(),false)));
        TextTagSetTime(TextTagLastCreated(),c_textTagTimeDuration,1.0);
        Wait(1.0,c_timeGame);
        TextTagDestroy(TextTagLastCreated());
    }
    return true;
}
void Register(){hook=TriggerCreate("OnClick");TriggerAddEventUnitClick(hook,null,c_playerAny);}
"#;
        let inspect = |source: &str| {
            let facts = ast
                .in_project(|tree| {
                    tree.library_dispatch(
                        &Effects::catalog(),
                        source,
                        "void InitMap(){Register();}",
                        &std::collections::BTreeMap::from([(
                            "hook".to_owned(),
                            "OnClick".to_owned(),
                        )]),
                    )
                })
                .unwrap()
                .unwrap();
            analyze(
                &Source::new(source).unwrap(),
                &facts,
                "OnClick",
                &["TriggerAddEventUnitClick".into()],
            )
        };
        let proof = inspect(code).unwrap();
        assert!(proof.units.contains("tokens[i0]"));
        assert!(proof
            .stamps
            .contains(&("Mark".into(), "last[i0]".into(), "sessionClock".into())));
        for unsafe_source in [
            code.replace("last[player]=", "last[1]="),
            code.replace("Mark(EventPlayer());", "TriggerEnable(hook,false);"),
            code.replace("Mark(EventPlayer());", "last[0]=1.0;"),
            code.replace("Wait(1.0", "Wait(1.0,c_timeGame);Wait(1.0"),
        ] {
            assert!(inspect(&unsafe_source).is_none());
        }
    }

    #[test]
    fn require_real_clock_transfer_and_two_independent_caption_paths() {
        let mut values = json!({"types":{"age[i0]":"fixed"},"steps":[["age[i0]",[],[
            ["UMSF50_SaveAge(k,clock,age[i0])","UMSF50_CheckAge(k,clock)"],
            ["age[i0]=UMSF50_LoadAge(k,clock)",""]
        ]]]});
        assert!(age_record(&values, "age[i0]", "clock"));
        assert!(!age_record(&values, "age[i0]", "otherClock"));
        values["steps"][0][2][0][1] = json!("");
        assert!(!age_record(&values, "age[i0]", "clock"));
        let mut proof = Proof::default();
        proof
            .stamps
            .insert(("Update".into(), "age[i0]".into(), "clock".into()));
        let source = witness("handler", 3)
            + r#"
// ⚠ bool UMSW_Run3() {}
bool UMSW_Run3();
bool UMSW_Run3(){
    if(uwPc==1){ UMSW_CaptionPin(slot,id); UMSW_Sleep(slot,time); }
    if(uwPc==0){ Update(player); }
    if(uwPc==0){ UMSW_CaptionPin(slot,id); UMSW_Sleep(slot,time); }
    UMSW_CaptionFinish(slot,id);
}
"#;
        assert!(proof.emitted(&source, "handler", 3));
        assert!(!proof.emitted(&source.repeat(2), "handler", 3));
        assert!(!proof.emitted(&source, "other", 3));
        assert!(!proof.emitted(
            &source.replacen("UMSW_CaptionPin", "Other", 1),
            "handler",
            3
        ));
        assert!(!proof.emitted(&source.replace("uwPc==0", "uwPc==1"), "handler", 3));
    }
}
