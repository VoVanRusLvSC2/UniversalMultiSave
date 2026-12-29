//! Independently reconstruct placement IDs from the packed IO dispatch and
//! the animation table from the live hook. The report supplies the original
//! XML defaults. Neither side alone is enough to authorize replay.
use super::{coordinate, tint, Journal, Values};
use crate::{
    calls::Syntax,
    packed::{positions, tokens, Words},
    source::ScalarText,
};
use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

fn row<'a>(rows: &'a [String], key: &str) -> Result<Option<&'a str>, String> {
    let mut found = rows
        .iter()
        .filter_map(|s| s.strip_prefix(key).and_then(|t| t.strip_prefix('\t')));
    let value = found.next();
    if found.next().is_some() {
        return Err(format!("Duplicate {key} evidence"));
    }
    Ok(value)
}
fn id(s: &str) -> Result<i32, String> {
    s.parse::<i32>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == s)
        .ok_or_else(|| "Invalid placement ID".into())
}
fn number(s: &str) -> Result<usize, String> {
    s.parse::<usize>()
        .ok()
        .filter(|n| n.to_string() == s)
        .ok_or_else(|| "Invalid placement count".into())
}
fn baseline(
    text: &str,
    separator: char,
    ids: &BTreeSet<i32>,
    valid: fn(&str) -> bool,
) -> Result<Values, String> {
    let mut map = Values::new();
    if text != "-" {
        for entry in text.split(separator) {
            let (key, value) = entry.split_once(':').ok_or("Malformed placement default")?;
            let key = id(key)?;
            if !ids.contains(&key) || !valid(value) || map.insert(key, value.into()).is_some() {
                return Err("Invalid or duplicate placement default".into());
            }
        }
    }
    Ok(map)
}
fn once(words: Words, fragment: &str, label: &str) -> Result<Range<usize>, String> {
    let expected = tokens(fragment)?;
    let mut matches = positions(words, &expected);
    let at = matches
        .next()
        .filter(|_| matches.next().is_none())
        .ok_or_else(|| format!("Missing or changed placement {label}"))?;
    Ok(at..at + expected.len())
}

fn commands(
    script: &str,
    syntax: &Syntax,
    words: Words,
    check: &mut dyn FnMut(&str) -> Result<bool, String>,
) -> Result<Vec<String>, String> {
    let start = words
        .iter()
        .position(|&w| w == "UMSD47_Animation")
        .ok_or("Missing placement animation")?;
    let open = syntax.closes.get(start + 1).copied().unwrap_or_default() + 1;
    if words.get(open) != Some(&"{") {
        return Err("Malformed animation hook".into());
    }
    let end = syntax.closes[open];
    let view = ScalarText::new(script);
    let mut commands = Vec::new();
    let mut unique = HashSet::new();
    for call in syntax
        .calls("libNtve_gf_PlayAnimation")
        .filter(|c| c.index > open && c.index < end)
    {
        if call.name != "libNtve_gf_PlayAnimation" || call.spans.len() != 5 {
            return Err("Unexpected animation signature".into());
        }
        let mut args = vec![];
        for &(lo, hi) in &call.spans[1..] {
            if lo >= hi {
                return Err("Empty placement animation argument".into());
            }
            args.push(view.slice(lo, hi));
        }
        if args[0] != "c_animNameDefault"
            || !args[1].starts_with('"')
            || tokens(args[1])?.len() != 1
        {
            return Err("Invalid placed animation target".into());
        }
        let mut sample = vec!["ActorFromDoodad(DoodadFromId(1))"];
        sample.extend(&args);
        let cmd = args.join(", ");
        // Only previously approved constructor names and constants. Compare
        // both dispatchers with the same namespace digest below.
        if crate::presentation::replay::token(call.name, &sample, &mut |text| check(text))?
            .is_none()
            || !unique.insert(cmd.clone())
        {
            return Err("Invalid or duplicate placement animation".into());
        }
        commands.push(cmd);
    }
    Ok(commands)
}

fn load_defaults(plan: &mut Journal, rows: &[String]) -> Result<(), String> {
    if let Some(value) = row(rows, "DoodadTint50")? {
        plan.tints = Some(baseline(value, ';', &plan.ids, tint)?);
    }
    if let Some(value) = row(rows, "DoodadHeight50")? {
        let (_, z) = value.split_once('\t').ok_or("Missing placement heights")?;
        plan.heights = baseline(z, ',', &plan.ids, coordinate)?;
    }
    if let Some(value) = row(rows, "DoodadPosition50")? {
        let (_, xy) = value
            .split_once('\t')
            .ok_or("Missing placement positions")?;
        for entry in xy.split(',') {
            let mut fields = entry.split(':');
            let (Some(key), Some(x), Some(y), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err("Invalid placement position".into());
            };
            let key = id(key)?;
            if !plan.ids.contains(&key)
                || !coordinate(x)
                || !coordinate(y)
                || plan.origins.insert(key, [x.into(), y.into()]).is_some()
            {
                return Err("Invalid or duplicate placement position".into());
            }
        }
    }
    Ok(())
}

pub fn verify(
    script: &str,
    rows: &[String],
    check: &mut dyn FnMut(&str) -> Result<bool, String>,
) -> Result<(), String> {
    let claim = row(rows, "EstimatedDoodad")?;
    if claim.is_none() {
        if rows.iter().any(|r| {
            [
                "DoodadJournal50",
                "DoodadHeight50",
                "DoodadPosition50",
                "DoodadTint50",
            ]
            .iter()
            .any(|k| r.starts_with(k))
        }) || (script.contains("UMSD47_IO") && tokens(script)?.contains(&"UMSD47_IO"))
        {
            return Err("Missing placed action inventory".into());
        }
        return Ok(());
    }
    let syntax = Syntax::parse(script)?;
    let words: Vec<_> = syntax.items.iter().map(|t| t.text).collect();
    let mut plan = Journal {
        commands: commands(script, &syntax, &words, check)?,
        ..Journal::default()
    };
    let mut callbacks = [0; 2];
    let mut definitions = HashSet::new();
    for c in syntax.calls("UMSD") {
        if words.get(c.after) == Some(&"{") {
            if !definitions.insert(c.name) {
                return Err("Duplicate placement helper".into());
            }
            continue;
        }
        if !matches!(c.name, "UMSD47_One" | "UMSD47_IO") {
            continue;
        }
        if words.get(c.after) != Some(&";") {
            return Err("Invalid placement call".into());
        }
        match (c.name, &words[c.index + 2..c.after - 1]) {
            ("UMSD47_One", [placed, ",", "save"]) => {
                if !plan.ids.insert(id(placed)?) {
                    return Err("Duplicate placement".into());
                }
            }
            ("UMSD47_IO", ["true"]) => callbacks[0] += 1,
            ("UMSD47_IO", ["false"]) => callbacks[1] += 1,
            _ => return Err("Invalid placement dispatch".into()),
        }
    }
    if plan.ids.is_empty() || callbacks != [1, 1] {
        return Err("Missing placement or lifecycle callback".into());
    }
    load_defaults(&mut plan, rows)?;
    let (hooks, replay) = plan.emit();
    let hook = once(&words, &hooks, "capture helpers")?;
    let io = once(&words, &replay, "replay helpers")?;
    let mut used = BTreeSet::new();
    let mut sites = 0;
    for c in syntax.calls("UMSD") {
        if hook.contains(&c.index) || io.contains(&c.index) {
            continue;
        }
        if !c.name.starts_with("UMSD47_")
            && !matches!(c.name, "UMSD50_Valid" | "UMSD49_PlacementTint")
        {
            continue;
        }
        if words.get(c.after) != Some(&";") {
            return Err("Unexpected placement reference".into());
        }
        let args = &words[c.index + 2..c.after - 1];
        if args.last() == Some(&",") || c.spans.iter().any(|&(a, b)| a >= b) {
            return Err("Missing placement operand".into());
        }
        let literal = match args {
            ["DoodadFromId", "(", n, ")", ",", ..] => Some(id(n)?),
            ["DoodadFromId", ..] => return Err("Malformed literal placement".into()),
            _ => None,
        };
        if literal.is_some_and(|k| !plan.ids.contains(&k)) {
            return Err("Untracked literal placement".into());
        }
        match (c.name, c.spans.len()) {
            ("UMSD47_IO", _) => continue,
            ("UMSD47_Height", 2) => plan.direct.extend(literal),
            ("UMSD47_Tint", 3) if plan.tints.is_some() => (),
            ("UMSD47_Move", 3) => plan.moves.push(literal.ok_or("Missing position proof")?),
            ("UMSD47_Animation", 2) => {
                let [.., ",", n] = args else {
                    return Err("Malformed placement animation".into());
                };
                let index = number(n)?;
                if !(1..=plan.commands.len()).contains(&index) {
                    return Err("Unknown placement animation".into());
                }
                // Recipe numbers are allocated in first-use order by the AST
                // pass. Swapping two otherwise valid indices also loses state.
                if used.insert(index) && index != used.len() {
                    return Err("Out-of-order placement animation".into());
                }
            }
            _ => return Err(format!("Unexpected placed action {}", c.name)),
        }
        sites += 1;
    }
    plan.direct.sort_unstable();
    plan.moves.sort_unstable();
    if sites == 0
        || used.len() != plan.commands.len()
        || plan.moves.iter().copied().collect::<BTreeSet<_>>()
            != plan.origins.keys().copied().collect()
    {
        return Err("Missing placement actions or defaults".into());
    }
    let expected = plan.report(sites);
    let expected: Vec<_> = expected.lines().map(String::from).collect();
    for key in [
        "EstimatedDoodad",
        "DoodadJournal50",
        "DoodadTint50",
        "DoodadHeight50",
        "DoodadPosition50",
    ] {
        if row(&expected, key)? != row(rows, key)? {
            return Err(format!("Inconsistent {key} evidence"));
        }
    }
    Ok(())
}
