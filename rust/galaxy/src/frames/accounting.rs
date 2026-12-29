//! Compare the original suspension inventory with the executable worker.
//! Quoted UI text and editor comments may contain Galaxy examples. They
//! must never manufacture continuation sites or a successful audit.
use super::{barriers::barrier, resume::MAX_WORKER_BYTES};
use crate::{calls::Syntax, effects::Effects, source::ScalarText, tokens};
use std::collections::HashMap;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub waits: usize,
    pub films: usize,
    pub barriers: usize,
}

pub fn inventory(engine: &Effects, source: &str, film: bool) -> Result<Inventory, String> {
    let mut result = Inventory::default();
    for (name, _) in engine.wait_calls(source)? {
        match name.as_str() {
            "Wait" => result.waits += 1,
            "WaitForCutsceneToEnd" | "UMS_FilmCampaign" if film => result.films += 1,
            key if barrier(key) => result.barriers += 1,
            _ => {}
        }
    }
    Ok(result)
}

pub(crate) fn listeners<'a>(
    syntax: &Syntax<'_>,
    source: &'a ScalarText<'_>,
) -> HashMap<&'a str, usize> {
    let mut listeners = HashMap::new();
    const EVENT: &str = "TriggerAddEventCutsceneBookmarkFired";
    for call in syntax.calls(EVENT) {
        if call.name == EVENT && call.spans.len() >= 2 {
            let (start, stop) = call.spans[0];
            *listeners.entry(source.slice(start, stop)).or_default() += 1;
        }
    }
    listeners
}

pub fn bookmarks(code: &str, handle: &str) -> Result<usize, String> {
    let syntax = Syntax::parse(code)?;
    Ok(listeners(&syntax, &ScalarText::new(code))
        .get(handle)
        .copied()
        .unwrap_or(0))
}

pub struct Worker<'a> {
    pub name: &'a str,
    pub owner: usize,
    pub sites: usize,
    pub actors: usize,
    pub converted: usize,
    pub inlined: bool,
}

#[derive(Debug)]
pub struct Audit {
    pub before_calls: Vec<String>,
    pub after_calls: Vec<String>,
}

pub fn audit(
    code: &str,
    worker: &str,
    input: Worker<'_>,
    expected: Inventory,
) -> Result<Audit, String> {
    let Worker {
        name,
        owner,
        sites,
        actors,
        converted,
        inlined,
    } = input;
    let Inventory {
        waits,
        films,
        barriers,
    } = expected;
    let parts = tokens(worker)
        .map(|t| t.map(|t| t.text).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let count = |pat: &[&str]| parts.windows(pat.len()).filter(|w| *w == pat).count();
    let joins = count(&["UMSW_Call", "(", "uwSlot", ","]);
    let audio = count(&["uwDelay", "=", "SoundLengthSync", "("]);
    let dialogue = count(&["UMSW_LineTime", "(", "uwSlot", ","]);
    // SoundWait is already a barrier. A play/wait pair also needs one
    // length-query step. Count both before publishing any success notes.
    if sites != waits + films + joins + barriers + audio + dialogue {
        return Err("unmatched waits".into());
    }
    if inlined && worker.len() > MAX_WORKER_BYTES {
        return Err(format!("worker exceeds {MAX_WORKER_BYTES} bytes"));
    }
    let mut before = Vec::new();
    if converted > 0 {
        before.push(format!("TimerCondition\t{converted}\t{name}"));
    }
    if actors > 0 {
        before.push(format!(
            "EstimatedActor\t{actors}\t{name} factory only, animation phase unavailable"
        ));
    }
    if audio > 0 {
        before.push(format!(
            "EstimatedAudio\t{audio}\t{name} (remaining time only)"
        ));
    }
    if count(&["if", "(", "!", "UMS_FilmEvent", "("]) > 0 {
        let n = bookmarks(code, name)?;
        if n == 0 {
            return Err("unbound bookmark guard".into());
        }
        before.push(format!("BookmarkGuard\t{n}\t{name}"));
    }
    if dialogue > 0 {
        before.push(format!(
            "TransmissionContinuation\t{dialogue}\t{name} (estimated remaining speech)"
        ));
    }
    for (pattern, kind, detail) in [
        (
            &["unit", "uwLastUnit47", ";"][..],
            "LastUnitContinuation",
            "Saved live unit register in straight-line wait runs",
        ),
        (
            &["bool", "uwSkip47Active", "=", "false", ";"],
            "SkipContinuation",
            "Restore active skip scope and audience. Prior skip votes unavailable.",
        ),
        (
            &["bool", "uwScreenResume", "=", "false", ";"],
            "ScreenContinuation50",
            "NativeLib slot rebound for delayed fade. Visual timing approximate.",
        ),
        (
            &["bool", "uwMarkerResume", "=", "false", ";"],
            "MarkerContinuation",
            "Resume with stored marker instead of the native last-created ID",
        ),
    ] {
        if count(pattern) > 0 {
            before.push(format!("{kind}\t{owner}\t{name}\t{detail}"));
        }
    }
    let mut after = Vec::new();
    for (n, kind, reason) in [
        (barriers, "LoadBarrier", " (requires restored resources)"),
        (joins, "ChildContinuation", " (requires one managed child)"),
        (films, "FilmContinuation", ""),
        (waits, "ResumableWait", ""),
    ] {
        if n > 0 {
            after.push(format!("{kind}\t{n}\t{name}{reason}"));
        }
    }
    Ok(Audit {
        before_calls: before,
        after_calls: after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn handler(sites: usize) -> Worker<'static> {
        Worker {
            name: "gt_A",
            owner: 1,
            actors: 0,
            converted: 0,
            inlined: false,
            sites,
        }
    }
    #[test]
    fn examples_in_messages_are_not_sites() {
        let body = r#"Print("UMSW_Call(uwSlot, uwDelay=SoundLengthSync( UMSW_LineTime(uwSlot,");
            // unit uwLastUnit47; if (!UMS_FilmEvent(
            /* bool uwMarkerResume=false; */"#;
        let result = audit("", body, handler(0), Inventory::default()).unwrap();
        assert!(result.before_calls.is_empty() && result.after_calls.is_empty());
        assert_eq!(
            audit("", body, handler(1), Inventory::default()).unwrap_err(),
            "unmatched waits"
        );
    }
    #[test]
    fn match_children_and_media_independently_of_spacing() {
        let body="UMSW_Call (uwSlot /*nested*/,2); uwDelay = SoundLengthSync (s); UMSW_LineTime ( uwSlot ,1);";
        let result = audit(
            "",
            body,
            handler(6),
            Inventory {
                waits: 1,
                films: 1,
                barriers: 1,
            },
        )
        .unwrap();
        assert_eq!(result.before_calls.len(), 2);
        assert_eq!(result.after_calls.len(), 4);
        assert!(result.after_calls[1].starts_with("ChildContinuation\t1\t"));
    }
    #[test]
    fn guards_require_a_matching_event_on_the_same_trigger() {
        let code = r#"// TriggerAddEventCutsceneBookmarkFired(gt_A,1,"enter");
            TriggerAddEventCutsceneBookmarkFired (gt_A /* owner */, f(1,2), "go");
            TriggerAddEventCutsceneBookmarkFired(gt_B,2,"done");"#;
        assert_eq!(bookmarks(code, "gt_A").unwrap(), 1);
        let body = "if (!UMS_FilmEvent(1,2,mark,3)) { return true; }";
        assert!(audit("", body, handler(0), Inventory::default()).is_err());
        let result = audit(code, body, handler(0), Inventory::default()).unwrap();
        assert_eq!(result.before_calls, ["BookmarkGuard\t1\tgt_A"]);
    }
}
