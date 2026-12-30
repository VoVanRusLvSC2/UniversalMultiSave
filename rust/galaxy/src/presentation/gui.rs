//! Source offsets shared by visual bindings and pause guards. A single parse
//! covers the map and its editor libraries. Keep ordinals local to each library
//! even when earlier handlers are ineligible or already instrumented.
use super::journal::snippet;
use crate::{
    calls::Syntax, effects::Range, frames::handlers::globals, source::ScalarText, Kind, Token,
};
use std::collections::HashMap;

#[derive(Debug)]
pub struct Entry {
    pub name: String,
    pub ordinal: usize,
    pub locals: Range,
    pub marker: usize,
    pub actions: Range,
    pub bookmarks: usize,
    pub pause: bool,
    pub visual: bool,
}
#[derive(Default)]
pub struct Scope {
    pub names: Vec<String>,
    pub entries: Vec<Entry>,
    ordinal: usize,
}

fn scope(name: &str) -> Option<&str> {
    if name.starts_with("gt_") {
        Some("")
    } else {
        name.strip_prefix("lib")?.split_once("_gt_").map(|p| p.0)
    }
}

/// Read the editor section marker only between tokens, never from a string
/// or in the body of a nested branch.
fn marker(source: &ScalarText<'_>, left: usize, right: usize, label: &str) -> Option<usize> {
    let gap = source.slice(left, right);
    let tail = gap.trim_end();
    let line = tail.rsplit('\n').next()?.trim_start();
    if line != label {
        return None;
    }
    Some(right - gap[tail.len() - label.len()..].chars().count())
}

fn section(
    syntax: &Syntax<'_>,
    source: &ScalarText<'_>,
    open: usize,
) -> Option<(usize, usize, usize)> {
    let ts = &syntax.items;
    let end = syntax.closes[open];
    let mut at = open + 1;
    let mut conditions = None;
    let guard = [
        "if",
        "(",
        "!",
        "runActions",
        ")",
        "{",
        "return",
        "true",
        ";",
        "}",
    ];
    while at < end {
        let prev = ts[at - 1].end;
        let token = &ts[at];
        if conditions.is_none() {
            conditions = marker(source, prev, token.start, "// Conditions");
        }
        if token.text == "if"
            && ts[at..end]
                .iter()
                .take(guard.len())
                .map(|t| t.text)
                .eq(guard)
        {
            if let Some(start) = marker(source, prev, token.start, "// Actions") {
                return Some((conditions.unwrap_or(start), start, at + guard.len()));
            }
        }
        at = syntax.closes[at].max(at) + 1;
    }
    None
}

fn calls_in<'a, 's>(ts: &'a [Token<'s>]) -> impl Iterator<Item = &'s str> + 'a {
    ts.windows(2)
        .filter(|w| w[0].kind == Kind::Name && w[1].text == "(")
        .map(|w| w[0].text)
}

pub fn inspect(code: &str) -> Result<HashMap<String, Scope>, String> {
    let syntax = Syntax::parse(code)?;
    let source = ScalarText::new(code);
    let ts = &syntax.items;
    let mut scopes = HashMap::<String, Scope>::new();
    for name in globals(&syntax) {
        if let Some(id) = scope(name) {
            scopes.entry(id.into()).or_default().names.push(name.into());
        }
    }
    let listeners = crate::frames::accounting::listeners(&syntax, &source);
    let mut i = 0;
    while i < ts.len() {
        if ts[i].text != "{" {
            i += 1;
            continue;
        }
        let open = i;
        let end = syntax.closes[i];
        i = end + 1;
        if open < 9
            || ts[open - 9].text != "bool"
            || !ts[open - 7..open].iter().map(|t| t.text).eq([
                "(",
                "bool",
                "testConds",
                ",",
                "bool",
                "runActions",
                ")",
            ])
        {
            continue;
        }
        let Some(name) = ts[open - 8].text.strip_suffix("_Func") else {
            continue;
        };
        let Some(group) = scope(name).and_then(|id| scopes.get_mut(id)) else {
            continue;
        };
        let ordinal = group.ordinal;
        group.ordinal += 1;
        let Some((locals_end, marker, after)) = section(&syntax, &source, open) else {
            continue;
        };
        let locals = &ts[open + 1..end];
        let count = locals.partition_point(|t| t.start < locals_end);
        // Initializers with effects cannot be copied to a new worker.
        let has_initializer = locals[..count]
            .windows(3)
            .any(|w| w[0].text == "=" && w[1].kind == Kind::Name && w[2].text == "(");
        let mut pause = true;
        let mut visual = !has_initializer;
        for call in calls_in(locals) {
            if call.starts_with("UMSW_Run") || call.ends_with("LoadUMS") {
                pause = false;
                visual = false;
            }
            if call.starts_with("UMS_On") || call == "UMSX_Held" {
                pause = false;
            }
        }
        // Preserve the editor's direct *Wait exclusion, including SoundWait
        // and custom helpers. The frame pass owns general suspension analysis.
        // Using it to skip an entire handler here would also drop safe in-place
        // caption bindings and hide unrelated timer starts after a trigger join.
        if calls_in(&ts[after..end]).any(|name| name.ends_with("Wait")) {
            visual = false;
        }
        group.entries.push(Entry {
            name: name.into(),
            ordinal,
            locals: (ts[open].end, locals_end),
            marker,
            actions: (ts[after - 1].end, ts[end].start),
            bookmarks: listeners.get(name).copied().unwrap_or(0),
            pause,
            visual,
        });
    }
    Ok(scopes)
}

pub fn guard() -> String {
    snippet("pause", &[])
}

pub fn replay(actors: Vec<String>, commands: Vec<(String, String)>) -> String {
    replay_variants(actors, commands).0
}

/// Phase 17 replays the constant journal before per-player bounds are
/// restored in phase 18. Phase 19 must not replay an older camera token
/// over those bounds. Keep the original stage until the all-file camera
/// observer has committed, including every lifted worker and include.
pub fn replay_variants(
    actors: Vec<String>,
    commands: Vec<(String, String)>,
) -> (String, Option<String>) {
    let mut actors = actors;
    actors.sort_unstable();
    let mut retire = String::new();
    for field in actors.iter().rev() {
        retire.push_str("    ");
        retire.push_str(&snippet("drop_actor", &[("field", field)]));
        retire.push('\n');
    }
    let mut writes = String::new();
    let mut stage = String::new();
    let mut masks = String::new();
    for (key, line) in commands {
        let args = [("key", key.as_str()), ("line", line.as_str())];
        writes.push_str(&snippet("write", &args));
        writes.push('\n');
        // Restore the mask after the engine updates fog and the minimap.
        let action = line.split_once('(').map(|v| v.0);
        if matches!(
            action,
            Some(
                "TerrainShowRegion"
                    | "PlayerSetBounds"
                    | "CameraSetBounds"
                    | "RegionPlayableMapSet"
                    | "libNtve_gf_ShowHideDoodadsInRegion"
            )
        ) {
            let entry = snippet("stage_write", &args) + "\n";
            if action != Some("CameraSetBounds") {
                masks.push_str(&entry);
            }
            stage.push_str(&entry);
        }
    }
    let repaint = snippet("repaint", &[("actors", &retire), ("writes", &writes)]);
    let finish = |mut code: String, entries: &str| {
        if !entries.is_empty() {
            code.push('\n');
            code.push_str(&snippet("stage", &[("writes", entries)]));
        }
        code
    };
    let observed = (masks.len() != stage.len()).then(|| finish(repaint.clone(), &masks));
    (finish(repaint, &stage), observed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_editor_action_section_can_receive_a_fence() {
        let code = r#"// 🦀
trigger gt_A;
trigger lib98_gt_B;
bool gt_A_Func(bool testConds, bool runActions) {
    string s="Wait() // Actions UMSW_Run()";
    // Conditions
    if(testConds) {
        // Actions
        if (!runActions) {return true;}
    }
    // Actions
    if (!runActions) {return true;}
    Go();
}
bool lib98_gt_B_Func(bool testConds,bool runActions){
    int i=Next();
    // Actions
    if(!runActions){return true;}
    if(UMSX_Held()){return true;}
}
void Init() {
    trigger gt_local;
    TriggerAddEventCutsceneBookmarkFired(gt_A, 2, "go");
}"#;
        let scopes = inspect(code).unwrap();
        let a = &scopes[""].entries[0];
        let source = ScalarText::new(code);
        assert!(a.pause && a.visual);
        assert_eq!(a.bookmarks, 1);
        assert_eq!(scopes[""].names, ["gt_A"]);
        assert_eq!(source.slice(a.actions.0, a.actions.1).trim(), "Go();");
        assert!(!source.slice(a.locals.0, a.locals.1).contains("testConds"));
        let b = &scopes["98"].entries[0];
        assert!(!b.pause && !b.visual);
        assert_eq!(b.ordinal, 0);
    }
    #[test]
    fn wait_calls_and_in_place_trigger_observers_have_different_eligibility() {
        for (call, eligible) in [
            ("SoundWait(s,0.0,0)", false),
            ("MyWait()", false),
            ("Wait(5.0,c_timeGame)", false),
            (
                "TriggerWaitForTrigger(t,true); TimerStart(t,1.0,false,c_timeGame)",
                true,
            ),
            ("TriggerExecute(t,true,true)", true),
            ("TransmissionSendForPlayerSelect(caption)", true),
        ] {
            let code = format!("trigger gt_A;\nbool gt_A_Func(bool testConds,bool runActions){{\n// Actions\n if(!runActions){{return true;}} {call}; }}");
            let scopes = inspect(&code).unwrap();
            let entry = &scopes[""].entries[0];
            assert!(entry.pause);
            assert_eq!(entry.visual, eligible, "{call}");
        }
    }

    #[test]
    fn replay_does_not_expand_dollar_sequences_inside_user_values() {
        let replay = replay(
            vec!["gv_A".into(), "gv_B".into()],
            vec![("abc".into(), "ActorSend(gv_A, \"$actors\");".into())],
        );
        assert!(replay.contains("\"$actors\""));
        assert!(replay.find("gv_B").unwrap() < replay.find("gv_A").unwrap());
        assert!(!replay.contains("UMSR_Stage"));
    }
}
