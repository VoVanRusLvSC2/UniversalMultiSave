//! Match sound waits using complete expression and statement boundaries.
//! Keep voice presence independent of a handle that can expire during load.
use super::{continuation::replayable_link, registrations::patch};
use crate::{
    calls::Syntax,
    positions::Positions,
    source::ScalarText,
    templates::{fill, sections},
    tokens, Kind,
};
use std::collections::{BTreeMap, HashSet};

fn number(text: &str) -> bool {
    let (whole, frac) = text.split_once('.').unwrap_or((text, "0"));
    [whole, frac]
        .iter()
        .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(crate::word)
}
fn group(text: &str) -> bool {
    word(text)
        || text == "PlayerGroupAll()"
        || text
            .strip_prefix("PlayerGroupSingle(")
            .and_then(|s| s.strip_suffix(')'))
            .is_some_and(word)
}
fn zero(text: &str) -> bool {
    number(text) && text.bytes().all(|b| matches!(b, b'0' | b'.'))
}

fn play<'a>(name: &str, args: &[&'a str]) -> Option<(&'a str, Option<&'a str>)> {
    let link = *args.first()?;
    if !replayable_link(link) {
        return None;
    }
    let literal = link.starts_with("SoundLink(");
    match (name.strip_prefix("UMSX_").unwrap_or(name), args) {
        ("SoundPlay", [_, audience, volume, start])
            if literal && group(audience) && number(volume) && number(start) =>
        {
            Some((link, Some(start)))
        }
        ("SoundPlay", [_, audience, volume, start])
            if !literal && word(audience) && word(volume) && zero(start) =>
        {
            Some((link, None))
        }
        ("SoundPlayForPlayer", [_, player, audience, volume, start])
            if literal && word(player) && group(audience) && number(volume) && zero(start) =>
        {
            Some((link, None))
        }
        _ => None,
    }
}

/// Only a direct assignment of SoundLastPlayed to a plain local may
/// intervene. In particular a computed subscript can execute another call.
pub fn waits(actions: &str) -> Result<String, String> {
    if !actions.contains("SoundWait") {
        return Ok(actions.into());
    }
    let script = Syntax::parse(actions)?;
    let view = ScalarText::new(actions);
    let ts = &script.items;
    let mut edits = vec![];
    let parts = sections(galaxy!("FrameAudio"));
    let mut waits = BTreeMap::new();
    for c in script.calls("SoundWait") {
        if c.name != "SoundWait" || c.spans.len() != 3 {
            continue;
        }
        let Some(end) = ts.get(c.after).filter(|t| t.text == ";") else {
            continue;
        };
        let arg = |i: usize| view.slice(c.spans[i].0, c.spans[i].1);
        if arg(0) == "SoundLastPlayed()" && number(arg(1)) && arg(2) == "c_soundOffsetEnd" {
            waits.insert(c.index, (arg(1), end.end));
        }
    }
    for c in script.calls("") {
        if !matches!(
            c.name,
            "SoundPlay" | "UMSX_SoundPlay" | "SoundPlayForPlayer" | "UMSX_SoundPlayForPlayer"
        ) || (c.index > 0 && !matches!(ts[c.index - 1].text, "{" | "}" | ";" | ":"))
        {
            continue;
        }
        let Some(stop) = ts.get(c.after).filter(|t| t.text == ";") else {
            continue;
        };
        let args = c
            .spans
            .iter()
            .map(|&(a, b)| view.slice(a, b))
            .collect::<Vec<_>>();
        let Some((link, start)) = play(c.name, &args) else {
            continue;
        };
        let mut next = c.after + 1;
        let mut last = stop.end;
        if start.is_some()
            && ts.get(next..next + 6).is_some_and(|s| {
                s[0].kind == Kind::Name
                    && s[1..]
                        .iter()
                        .map(|t| t.text)
                        .eq(["=", "SoundLastPlayed", "(", ")", ";"])
            })
        {
            next += 6;
            last = ts[next - 1].end;
        }
        let Some(&(offset, end)) = waits.get(&next) else {
            continue;
        };
        // Preserve all comments between the calls. The generated wait itself
        // must be a complete statement on one line for continuation lowering.
        let gap = view.slice(last, ts[next].start);
        if !gap.trim().is_empty() {
            continue;
        }
        let offset = start.map_or_else(|| offset.to_string(), |s| format!("{offset},{s}"));
        let source = fill(
            parts["wait"],
            &[
                ("link", link),
                ("offset", &offset),
                ("play", view.slice(c.start, last)),
            ],
        );
        edits.push((c.start, end, source));
    }
    patch(actions, edits)
}

type Producer = (String, usize, String);
type Stop = (String, usize);
type Test = (String, usize, usize, bool);
pub type Facts = (Vec<Producer>, Vec<Stop>, Vec<Test>, Vec<Stop>);
pub type Bound = (String, HashSet<String>, Vec<String>);

pub fn references(
    actions: &str,
    decl: &str,
    (producers, stops, tests, writes): Facts,
) -> Result<Bound, String> {
    let parsed = tokens(decl)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let locals: HashSet<_> = parsed
        .windows(3)
        .filter(|w| w[0].text == "sound" && w[1].kind == Kind::Name && w[2].text == ";")
        .map(|w| w[1].text)
        .collect();
    let allowed: HashSet<_> = producers
        .iter()
        .filter(|(v, _, _)| locals.contains(v.as_str()))
        .map(|t| t.0.clone())
        .collect();
    let mut names = BTreeMap::new();
    let positions = Positions::new(actions);
    let view = ScalarText::new(actions);
    let len = actions.chars().count();
    let offset = |n: usize| {
        n.checked_sub("bool Test(){\n".len())
            .map(|pos| positions.scalar(pos))
            .filter(|&n| n <= len)
            .ok_or("Invalid sound binding offset")
    };
    let mut edits = vec![];
    for (name, start, end, equal) in tests {
        if !allowed.contains(&name) {
            continue;
        }
        let flag = format!("uwSoundSet47_{name}");
        if actions.contains(&flag) || decl.contains(&flag) {
            return Err("ambiguous sound presence variable".into());
        }
        let (a, b) = (offset(start)?, offset(end)?);
        if b <= a || view.slice(a, b).contains('\n') {
            return Err("multiline sound comparison".into());
        }
        let neg = if equal { "!" } else { "" };
        edits.push((a, b, format!("{neg}{flag}")));
        names.insert(name, flag);
    }
    let parts = sections(galaxy!("FrameAudio"));
    for (name, end) in writes {
        if let Some(flag) = names.get(&name) {
            let at = offset(end)?;
            if at == 0 || view.slice(at - 1, at) != ";" {
                return Err("invalid playback assignment boundary".into());
            }
            edits.push((
                at,
                at,
                fill(parts["presence"], &[("flag", flag), ("name", &name)]),
            ));
        }
    }
    let patched = patch(actions, edits)?;
    let mut lines: Vec<_> = patched.lines().map(String::from).collect();
    for (var, line, name) in producers {
        if allowed.contains(&var) && !name.starts_with("UMSX_") {
            let row = lines
                .get_mut(line.wrapping_sub(1))
                .filter(|s| s.starts_with(&(name + "(")))
                .ok_or("ambiguous sound producer")?;
            row.insert_str(0, "UMSX_")
        }
    }
    for (var, line) in stops {
        if allowed.contains(&var) {
            let row = lines
                .get_mut(line.wrapping_sub(1))
                .filter(|s| s.starts_with("SoundStop("))
                .ok_or("ambiguous sound consumer")?;
            row.replace_range(.."SoundStop".len(), "UMSW_StopSound");
        }
    }
    Ok((lines.join("\n"), allowed, names.into_values().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_cue_needs_an_adjacent_producer() {
        let play = r#"UMSX_SoundPlay(SoundLink("clip,1", -1),PlayerGroupSingle(p),100.0,1.5);"#;
        let wait = "SoundWait(SoundLastPlayed(),0.25,c_soundOffsetEnd);";
        let safe = format!("{play}\nvoice=SoundLastPlayed();\n{wait}");
        let out = waits(&safe).unwrap();
        assert!(out.contains("UMSW_Audio(SoundLink(\"clip,1\", -1),0.25,1.5);"));
        assert_eq!(out.matches(play).count(), 1);
        for source in [
            safe.replace("voice=", "list[Next()]="),
            safe.replace("voice=", "Update();voice="),
            format!("/* {safe} */"),
            format!("if(enabled)\n{safe}"),
            safe.replace("1.5", "Now()"),
        ] {
            assert_eq!(waits(&source).unwrap(), source)
        }
    }
}
