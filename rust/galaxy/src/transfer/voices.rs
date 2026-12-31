//! Prove that a sound field only observes a particular live playback.
//! Identity tests, opaque calls, indirect publications and crossing a wait
//! invalidate the proof. Re-run it against the delivered code and includes.
use super::{pipeline::Field, Names, Phase, Plan};
use crate::packed::{delimiters, positions, tokens, Words};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub const TAG: &str = "OwnedSound57\tsound\t";
pub const CODE: &str = galaxy!("OwnedSound57");
pub const CHECK: &str = r#"if (!UMSF57_VoiceRecord(k)) { DataTableSetString(true,"UMS.Block","Invalid voice record "+k); return false; }"#;
pub fn readback(field: &str) -> String {
    format!(
        r#"if (!UMSF57_VoiceRestored(k,{field})) {{ DataTableSetString(true,"UMS.VerifyError","Sound binding mismatch "+k); return false; }}"#
    )
}

struct Tree<'a> {
    w: Words<'a>,
    pairs: Vec<usize>,
    packed: bool,
}

impl<'a> Tree<'a> {
    fn new(w: Words<'a>, packed: bool) -> Result<Self, String> {
        let mut pairs = delimiters(w)?;
        for i in 0..pairs.len() {
            let end = pairs[i];
            if end > i {
                pairs[end] = i;
            }
        }
        Ok(Self { w, pairs, packed })
    }

    fn observed(&self, name: &'a str) -> Option<&'a str> {
        name.strip_prefix("UMSX_")
            .or_else(|| (!self.packed).then_some(name))
    }

    // Only the arguments of the immediately preceding, unconditional play
    // are eligible. The link must be a literal and the call a whole statement.
    fn producer(&self, at: usize) -> Option<&'a str> {
        let w = self.w;
        let mut at = at;
        // A pause of a different observed handle does not change the last
        // played register. No nested map call may run in its arguments.
        if at >= 3 && w[at - 2..at] == [")", ";"] {
            let open = self.pairs[at - 2];
            if open >= 2
                && self.observed(w[open - 1]) == Some("SoundPause")
                && matches!(w[open - 2], "{" | ";" | "}")
            {
                let [target, "[", subscript @ .., "]", ",", "true" | "false"] =
                    &w[open + 1..at - 2]
                else {
                    return None;
                };
                if !ident(target) || !index(subscript) {
                    return None;
                }
                at = open - 1;
            }
        }
        let close = at.checked_sub(2)?;
        if w[close..at] != [")", ";"] {
            return None;
        }
        let open = self.pairs[close];
        let name = open.checked_sub(1)?;
        if name == 0 || !matches!(w[name - 1], ";" | "{" | "}") {
            return None;
        }
        let expected = match self.observed(w[name])? {
            "SoundPlay" => 4,
            "SoundPlayForPlayer" => 5,
            _ => return None,
        };
        let mut start = open + 1;
        let mut count = 1;
        while start < close {
            if w[start] == "," {
                count += 1;
            }
            start = self.pairs[start].max(start) + 1;
        }
        if count != expected || w.get(open + 1..open + 3) != Some(&["SoundLink", "("]) {
            return None;
        }
        let end = self.pairs[open + 2];
        let [link, ",", asset @ ..] = &w[open + 3..end] else {
            return None;
        };
        if !link.starts_with('"')
            || link.len() < 3
            || w.get(end + 1) != Some(&",")
            || !matches!(asset, ["-", "1"] | ["-1"] | [_])
        {
            return None;
        }
        if asset.len() == 1 && asset[0] != "-1" && asset[0].parse::<u32>().is_err() {
            return None;
        }
        Some(link)
    }

    fn field(&self, path: &str, skip: &[Range<usize>]) -> Option<(usize, usize)> {
        let w = self.w;
        let path = tokens(path).ok()?;
        let root = *path.first()?;
        let mut declared = false;
        let mut writes = 0;
        let mut reads = 0;
        for (i, &word) in w.iter().enumerate() {
            if word != root || skip.iter().any(|r| r.contains(&i)) {
                continue;
            }
            if i == 0 || w[i - 1] == "." {
                return None;
            }
            // Declarations occur once. A local shadow, address escape or a
            // write to the containing record would otherwise hide an alias.
            if w.get(i + 1) == Some(&";") && !declared {
                let mut before = i.checked_sub(1)?;
                while w[before] == "]" {
                    before = self.pairs[before].checked_sub(1)?;
                }
                let record = path.contains(&".");
                if (!record && w[before] != "sound")
                    || (record && !ident(w[before]))
                    || (before > 0 && !matches!(w[before - 1], ";" | "}"))
                {
                    return None;
                }
                declared = true;
                continue;
            }
            let mut j = i + 1;
            let mut k = 1;
            let mut sibling = false;
            while k < path.len() {
                match path[k] {
                    "." if w.get(j) == Some(&".") => {
                        if *w.get(j + 1)? != *path.get(k + 1)? {
                            sibling = true;
                            break;
                        }
                        k += 2;
                        j += 2;
                    }
                    "[" if w.get(j) == Some(&"[") => {
                        let end = self.pairs[j];
                        if !index(&w[j + 1..end]) {
                            return None;
                        }
                        k += 3;
                        j = end + 1;
                    }
                    _ => return None,
                }
            }
            if sibling {
                continue;
            }
            if w.get(j..j + 5) == Some(&["=", "SoundLastPlayed", "(", ")", ";"]) {
                self.producer(i)?;
                writes += 1;
            } else if i >= 2
                && w[i - 1] == "("
                && w.get(j) == Some(&",")
                && matches!(
                    self.observed(w[i - 2])?,
                    "SoundStop" | "SoundSetVolume" | "SoundPause"
                )
                && w.get(self.pairs[i - 1] + 1) == Some(&";")
            {
                reads += 1;
            } else {
                return None;
            }
        }
        (declared && writes > 0 && reads > 0).then_some((writes, reads))
    }
}
fn ident(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.chars().all(crate::word)
}
fn index(w: Words) -> bool {
    match w {
        [s] => ident(s) || s.parse::<usize>().is_ok(),
        ["UnitGetOwner", "(", unit, ")"] => ident(unit),
        // GUI loops and event accessors read an index without changing the
        // last sound. Their lowered forms can also be worker temporaries.
        ["EventPlayer"
        | "IntLoopCurrent"
        | "IntLoopCurrentDeprecated"
        | "PlayerGroupLoopCurrent"
        | "PlayerGroupLoopCurrentDeprecated", "(", ")"]
        | ["UnitGetOwner", "(", "EventUnit" | "EventUnitTargetUnit", "(", ")", ")"] => true,
        _ => false,
    }
}

fn proof(path: &str, width: &str, (writes, reads): (usize, usize)) -> String {
    format!("{TAG}{path}\t{width}\t{writes}\t{reads}")
}

pub fn collect<'a>(
    fields: &[Field],
    absent: &Names,
    sources: impl Iterator<Item = &'a str>,
) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let mut candidates = fields
        .iter()
        .filter(|f| f.kind == "sound" && !absent.contains(&f.path))
        .peekable();
    if candidates.peek().is_none() {
        return result;
    }
    let sources = sources.collect::<Vec<_>>().join("\n");
    let Ok(words) = tokens(&sources) else {
        return result;
    };
    let Ok(tree) = Tree::new(&words, false) else {
        return result;
    };
    for f in candidates {
        let size = match f.axes.as_slice() {
            [] => "-",
            [(index, n)] if index == "i0" && n.parse::<u32>().is_ok_and(|v| v > 0) => n,
            _ => continue,
        };
        if let Some(stats) = tree.field(&f.path, &[]) {
            result.insert(f.path.clone(), proof(&f.path, size, stats));
        }
    }
    result
}

fn once(words: Words, fragment: &str) -> Result<Range<usize>, String> {
    let needle = tokens(fragment)?;
    let mut found = positions(words, &needle);
    let at = found
        .next()
        .filter(|_| found.next().is_none())
        .ok_or_else(|| {
            format!(
                "Missing or duplicate sound transfer: {}",
                fragment.chars().take(90).collect::<String>()
            )
        })?;
    Ok(at..at + needle.len())
}

pub fn verify<'a>(
    words: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let proofs = rows
        .iter()
        .filter_map(|s| s.strip_prefix(TAG))
        .collect::<Vec<_>>();
    if proofs.is_empty() && !words.contains(&"UMSF57_SaveVoice") {
        return Ok(());
    }
    if proofs.is_empty()
        || words
            .windows(2)
            .filter(|p| *p == ["UMSF57_SaveVoice", "("])
            .count()
            != proofs.len() + 1
    {
        return Err("Missing or orphaned sound ownership checks".into());
    }
    once(words, CODE)?;
    once(words, galaxy!("SoundReplay50"))?;
    once(words, galaxy!("SoundRecord50"))?;
    let mut all = words.to_vec();
    for file in includes {
        all.extend(tokens(file.trim_start_matches('\u{feff}'))?);
    }
    let tree = Tree::new(&all, true)?;
    let mut seen = BTreeSet::new();
    for s in proofs {
        let cols = s.split('\t').collect::<Vec<_>>();
        let &[path, width, _, _] = cols.as_slice() else {
            return Err("Invalid sound ownership row".into());
        };
        let axes = if width == "-" {
            vec![]
        } else if width.parse::<u32>().is_ok_and(|v| v > 0) {
            vec![("i0".into(), width.into())]
        } else {
            return Err("Invalid sound ownership extent".into());
        };
        if !seen.insert(path)
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tsound\t{path}\t")))
        {
            return Err(format!("Conflicting sound ownership {path}"));
        }
        let plan = Plan {
            expanded: true,
            owned_sounds: Names::from([path.into()]),
            ..Default::default()
        };
        let mut skip = vec![];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan.row(path, "sound", axes.clone(), phase)?;
            let stmt = plan.statement(&row)?;
            let section = |code: &str| -> Result<Range<usize>, String> {
                let mut lines = row.begin();
                lines.extend(row.finish(code)?);
                once(words, &lines.join("\n"))
            };
            skip.push(section(&stmt.code)?);
            if row.save() {
                once(words, &stmt.checks.join("\n"))?;
                section(CHECK)?;
            } else {
                skip.push(section(&readback(path))?);
            }
        }
        let stats = tree
            .field(path, &skip)
            .ok_or_else(|| format!("Unknown packed voice use {path}"))?;
        if proof(path, width, stats) != format!("{TAG}{s}") {
            return Err(format!("Changed sound ownership {path}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = r#"sound[4] voices;
void start(int i) {
    UMSX_SoundPlayForPlayer(SoundLink("clip", -1), c_maxPlayers, PlayerGroupSingle(i), 50.0, 0.0);
    voices[i] = SoundLastPlayed();
}
void stop(int i) {
    UMSX_SoundPause(voices[EventPlayer()], true);
    UMSX_SoundStop(voices[i], false);
}"#;
    fn stats(s: &str) -> Option<(usize, usize)> {
        let w = tokens(s).ok()?;
        Tree::new(&w, true).ok()?.field("voices[i0]", &[])
    }
    #[test]
    fn only_observed_commands_may_consume_a_retired_voice() {
        assert_eq!(stats(SOURCE), Some((1, 2)));
        for (old, new) in [
            ("voices[i] =", "Wait(0.1,c_timeGame);voices[i] ="),
            ("voices[i] =", "voices[getIndex()] ="),
            (
                "UMSX_SoundPlayForPlayer",
                "if (flag) UMSX_SoundPlayForPlayer",
            ),
            ("UMSX_SoundStop", "SoundStop"),
            ("UMSX_SoundPause", "Inspect"),
            (r#"SoundLink("clip", -1)"#, "link"),
            ("SoundLastPlayed()", "other"),
            (
                "UMSX_SoundPause",
                "if (voices[0]==null) return; UMSX_SoundPause",
            ),
            ("UMSX_SoundPause", "copy(voices); UMSX_SoundPause"),
            ("UMSX_SoundPause", "sound[4] voices; UMSX_SoundPause"),
        ] {
            assert!(stats(&SOURCE.replace(old, new)).is_none(), "{new}");
        }
    }

    #[test]
    fn owner_index_and_pause_must_preserve_the_last_played_register() {
        let s = SOURCE.replace(
            "voices[i] =",
            "UMSX_SoundPause(voices[UnitGetOwner(u)], true); voices[UnitGetOwner(u)] =",
        );
        assert_eq!(stats(&s), Some((1, 3)));
        for replacement in ["UnitGetOwner(nextUnit())", "switchVoice()"] {
            assert!(stats(&s.replacen("UnitGetOwner(u)", replacement, 1)).is_none());
        }
    }

    #[test]
    fn loop_and_target_reads_survive_worker_lowering() {
        let s = SOURCE
            .replace(
                "voices[EventPlayer()]",
                "voices[UnitGetOwner(EventUnitTargetUnit())]",
            )
            .replace(
                "voices[i], false",
                "voices[IntLoopCurrentDeprecated()], false",
            );
        assert_eq!(stats(&s), Some((1, 2)));
        assert_eq!(
            stats(&s.replace("EventUnitTargetUnit()", "savedTarget")),
            Some((1, 2))
        );
        assert!(stats(&s.replace("IntLoopCurrentDeprecated", "IntLoopStep")).is_none());
    }

    #[test]
    fn validates_the_full_record_not_just_the_member_name() {
        let s = SOURCE
            .replace("sound[4] voices;", "State state;")
            .replace("voices[", "state.voices[");
        let matches = |s: &str| {
            let words = tokens(s).unwrap();
            Tree::new(&words, true)
                .unwrap()
                .field("state.voices[i0]", &[])
        };
        assert_eq!(matches(&s), Some((1, 2)));
        assert_eq!(
            matches(&format!("{s} void f(){{state.other=1;}}")),
            Some((1, 2))
        );
        assert!(matches(&format!("{s} void f(){{state=old;}}")).is_none());
    }
}
