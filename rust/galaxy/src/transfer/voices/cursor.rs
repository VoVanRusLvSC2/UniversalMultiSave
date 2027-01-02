//! SoundLastPlayed is an observable register across waits and conditional
//! publications. Give the register its own checkpoint and replay identity.
//! Direct, adjacent producers continue to use the smaller version 57 proof.
use super::{once, Tree};
use crate::{
    frames::registrations::patch,
    packed::{delimiters, positions, tokens, Words},
    transfer::{pipeline::Field, Names},
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub const DECLARATION: &str = "sound UMSF73_Last();\n";
fn playback(name: &str) -> bool {
    matches!(
        name,
        "SoundPlay"
            | "SoundPlayForPlayer"
            | "SoundPlayAtPoint"
            | "SoundPlayAtPointForPlayer"
            | "SoundPlayOnUnit"
            | "SoundPlayOnUnitForPlayer"
    )
}

pub const CODE: &str = galaxy!("VoiceCursor73");
pub const BIND: &str = galaxy!("VoiceCursor73Restore");
pub const CAPTURE: &str = r#"UMSF57_SaveVoice("LastVoice73",UMSF73_Last());"#;
pub const CHECK: &str = r#"if (!UMSF50_SoundRecord("LastVoice73") || !UMSF57_VoiceRecord("LastVoice73")) { DataTableSetString(true,"UMS.Block","Invalid last sound"); return false; }"#;
pub const RESTORE: &str = "if (!UMSF73_RestoreCursor()) { return false; }";
pub const TAG: &str = "VoiceCursor73\tsound\t";

// Keep each occurrence tied to the exact subscript recognized by the
// handle tree. Replacing a getter by name alone could alter library code,
// an unrelated sound wait or even the engine-facing registry itself.
pub fn lower(
    fields: &[Field],
    absent: &Names,
    docs: &mut [&mut String],
) -> Result<BTreeSet<String>, String> {
    let candidates: Vec<_> = fields
        .iter()
        .filter(|f| {
            if f.kind != "sound" || absent.contains(&f.path) {
                return false;
            }
            match f.axes.as_slice() {
                [] => true,
                [(axis, n)] => axis == "i0" && n.parse::<u32>().is_ok_and(|v| v > 0),
                _ => false,
            }
        })
        .collect();
    let mut paths = BTreeSet::new();
    if candidates.is_empty() || !docs.iter().any(|s| s.contains("SoundLastPlayed")) {
        return Ok(paths);
    }
    let mut words = vec![];
    let mut locations = vec![];
    let mut edits = vec![vec![]; docs.len()];
    for (doc, src) in docs.iter().enumerate() {
        let bom = usize::from(src.starts_with('\u{feff}'));
        for t in crate::tokens(src.trim_start_matches('\u{feff}')) {
            let t = t.map_err(|e| e.to_string())?;
            if t.text.starts_with("UMSF73_") || t.text.starts_with("umsv73") {
                return Ok(paths);
            }
            locations.push((doc, t.start + bom, t.end + bom));
            words.push(t.text);
        }
    }
    // Scene-file playback cannot be attributed to an observed sound slot.
    if words
        .iter()
        .any(|&s| matches!(s, "SoundPlaySceneFile" | "SoundPlaySceneForPlayer"))
        || !words
            .windows(2)
            .any(|p| p[1] == "(" && playback(p[0].strip_prefix("UMSX_").unwrap_or(p[0])))
    {
        return Ok(paths);
    }
    let tree = Tree::new(&words, false)?;
    for f in candidates {
        if tree.field(&f.path, &[]).is_some() {
            continue;
        }
        let Some((writes, 1..)) = tree.voice_uses(&f.path, &[], "SoundLastPlayed") else {
            continue;
        };
        for (_, getter) in writes {
            let (doc, start, end) = locations[getter];
            edits[doc].push((start, end, "UMSF73_Last".to_string()));
        }
        paths.insert(f.path.clone());
    }
    for (code, changes) in docs.iter_mut().zip(edits) {
        if !changes.is_empty() {
            **code = patch(code, changes)?;
        }
    }
    Ok(paths)
}

pub(super) fn registrations(rows: &[String]) -> Result<BTreeMap<&str, usize>, String> {
    let mut routes = BTreeMap::new();
    for row in rows.iter().filter_map(|s| s.strip_prefix(TAG)) {
        let (path, n) = row.split_once('\t').ok_or("Malformed sound cursor")?;
        let n = n
            .parse::<usize>()
            .ok()
            .filter(|&v| v > 0)
            .ok_or("Invalid sound cursor count")?;
        if routes.insert(path, n).is_some() {
            return Err(format!("Repeated sound cursor {path}"));
        }
    }
    Ok(routes)
}

pub(super) fn verify(w: Words, routes: &BTreeMap<&str, usize>) -> Result<(), String> {
    let mut count = 0usize;
    for &n in routes.values() {
        count = count
            .checked_add(n)
            .filter(|&v| v <= w.len())
            .ok_or("Invalid sound cursor sites")?;
    }
    if count == 0 {
        if w.iter()
            .any(|s| s.starts_with("UMSF73_") || s.starts_with("umsv73"))
        {
            return Err("Missing last sound receipt".into());
        }
        return Ok(());
    }
    // Before embedding, all map calls must already use the observer. In
    // standalone archives the only raw plays belong to the shipped runtime.
    let raw = w
        .windows(2)
        .enumerate()
        .filter(|(_, p)| {
            (playback(p[0]) || matches!(p[0], "SoundPlaySceneFile" | "SoundPlaySceneForPlayer"))
                && p[1] == "("
        })
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    if !raw.is_empty() {
        let src = include_str!("../../../../../src/mod/tracked/Session.galaxy");
        let from = src
            .find("void UMSX_RecordSound(")
            .ok_or("Missing audio ledger")?;
        let to = src[from..]
            .find("text[16] uxCaption")
            .ok_or("Missing ledger boundary")?;
        let wrappers = once(w, &src[from..from + to])?;
        if raw.iter().any(|i| !wrappers.contains(i)) {
            return Err("Playback outside the sound ledger".into());
        }
    }
    let prototype = once(w, DECLARATION)?;
    if w[..prototype.start].contains(&"UMSF73_Last") {
        return Err("Late last sound declaration".into());
    }
    once(w, CODE)?;
    once(w, BIND)?;
    let ends = delimiters(w)?;
    for (phase, stmt) in [
        ("UMS_AutoCapture", CAPTURE),
        ("UMS_AutoCheckFields", CHECK),
        ("UMS_AutoApply", RESTORE),
    ] {
        let at = once(w, stmt)?;
        if !positions(w, &[phase, "("]).any(|i| {
            let b = ends[i + 1] + 1;
            w.get(b) == Some(&"{") && b < at.start && at.end <= ends[b]
        }) {
            return Err(format!("Misplaced last sound transfer in {phase}"));
        }
    }
    // Reserve all accesses to the synthetic register. Only the exact
    // helper definitions, phase calls and proved assignments may use it.
    for key in [
        "umsv73Engine",
        "umsv73Saved",
        "umsv73Bound",
        "UMSF73_Last",
        "UMSF73_RestoreCursor",
        "\"LastVoice73\"",
    ] {
        let mut expected = if key == "UMSF73_Last" { count } else { 0 };
        for src in [DECLARATION, CODE, BIND, CAPTURE, CHECK, RESTORE] {
            expected += tokens(src)?.iter().filter(|&&s| s == key).count();
        }
        if w.iter().filter(|&&s| s == key).count() != expected {
            return Err(format!("Unexpected sound cursor access {key}"));
        }
    }
    Ok(())
}

pub(super) fn stats(tree: &Tree<'_>, path: &str, skip: &[Range<usize>]) -> Option<(usize, usize)> {
    let (sites, reads) = tree.voice_uses(path, skip, "UMSF73_Last")?;
    Some((sites.len(), reads))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lower_field(src: &str, extra: &str) -> (bool, String) {
        let field = Field {
            kind: "sound".into(),
            path: "voices[i0]".into(),
            axes: vec![("i0".into(), "8".into())],
        };
        let mut code = src.to_owned();
        let mut include = extra.to_owned();
        let result = lower(&[field], &Names::new(), &mut [&mut code, &mut include]).unwrap();
        (result.contains("voices[i0]"), code)
    }
    const SCENE: &str = r#"sound[8] voices;
void start(int i) {
    if(enabled){SoundPlay(link,PlayerGroupAll(),100.0,0.0);}
    Wait(0.0,c_timeGame);
    voices[i]=SoundLastPlayed();
    SoundStop(voices[i],true);
    Print("SoundLastPlayed()");
}"#;
    #[test]
    fn only_patch_closed_assignments_across_waits_and_branches() {
        let (found, code) = lower_field(SCENE, "");
        assert!(found);
        assert_eq!(code, SCENE.replacen("SoundLastPlayed", "UMSF73_Last", 1));
        for other in [
            "void f(){escape(voices[1]);}",
            "void f(){if(voices[1]==null){return;}}",
            "sound[8] voices;",
            "void f(){voices[1]=other;}",
            "void f(){SoundPlaySceneFile(x);}",
        ] {
            assert!(!lower_field(SCENE, other).0, "{other}");
        }
        for altered in [
            SCENE.replace("voices[i]=", "voices[index()]="),
            SCENE.replace("SoundStop", "Unknown"),
            SCENE.replace("SoundPlay(", "Untracked("),
        ] {
            assert!(!lower_field(&altered, "").0);
        }
    }

    #[test]
    fn archive_requires_the_getter_in_each_phase_and_no_raw_play() {
        let source = format!(
            r#"{DECLARATION}{CODE}
            sound[8] voices;
            void bind(){{voices[1]=UMSF73_Last();}}
            {BIND}
            bool UMS_AutoCapture(){{{CAPTURE}}}
            bool UMS_AutoCheckFields(){{{CHECK}}}
            bool UMS_AutoApply(){{{RESTORE}}}"#
        );
        let routes = BTreeMap::from([("voices[i0]", 1)]);
        let valid = |s: &str| verify(&tokens(s).unwrap(), &routes).is_ok();
        assert!(valid(&source));
        assert!(valid(&format!("{source} void SoundPlayerMenu(){{}}")));
        assert!(!valid(&source.replace(DECLARATION, "")));
        for edit in [
            source.replace("voices[1]=UMSF73_Last", "voices[1]=SoundLastPlayed"),
            source.replace("UMS_AutoApply", "other"),
            source.replace("UMS_AutoCapture", "other"),
            source.replace("UMS_AutoCheckFields", "other"),
            source.replace("umsv73Bound=true", "umsv73Bound=false"),
            format!("{source} void f(){{umsv73Bound=false;}}"),
            format!("{source} void f(){{SoundPlay(link,players,1.0,0.0);}}"),
        ] {
            assert!(!valid(&edit));
        }
    }
}
