//! Follow the event cursor through direct calls, guarded arms and frame
//! storage. Delimiters, comparisons and assignments are exact token runs.
use super::{decimal, word};
pub type Words<'a> = &'a [&'a str];

pub(super) fn tokens(text: &str) -> Result<Vec<&str>, String> {
    crate::tokens(text)
        .map(|t| t.map(|x| x.text).map_err(|e| e.to_string()))
        .collect()
}
pub(super) fn positions<'a>(w: Words<'a>, pat: Words<'a>) -> impl Iterator<Item = usize> + 'a {
    w.windows(pat.len().max(1))
        .enumerate()
        .filter_map(move |(i, row)| (row == pat).then_some(i))
}
fn at(w: Words, i: usize, p: Words) -> bool {
    w.get(i..i + p.len()) == Some(p)
}
fn digit_column(s: &str, prefix: &str) -> bool {
    s.strip_prefix(prefix).is_some_and(decimal)
}
pub(super) fn worker(name: &str) -> bool {
    digit_column(name, "UMSW_Run") || digit_column(name, "UMSX_Action")
}
fn column<'a>(w: Words<'a>, key: &str, kind: &str) -> Option<&'a str> {
    w.windows(7)
        .find(|row| {
            row[0] == key
                && row[1] == "="
                && digit_column(row[2], kind)
                && row[3..] == ["[", "uwSlot", "]", ";"]
        })
        .map(|row| row[2])
}
fn stores(w: Words, slot: &str, var: &str) -> Vec<usize> {
    positions(w, &[slot, "[", "uwSlot", "]", "=", var, ";"]).collect()
}

/// Return the frame columns only after checking both the original callback
/// and a reload path on the same row of the same handler.
fn captured(w: Words, before: usize, owner: &str, player: bool) -> bool {
    let prefix = &w[..before];
    let Some(slot) = column(prefix, "uwEventDialogControl", "uwDatacontrol") else {
        return false;
    };
    if positions(
        prefix,
        &[
            "uwParent",
            "=",
            "UMSW_Parent",
            "(",
            owner,
            ",",
            "uwSlot",
            ")",
            ";",
        ],
    )
    .next()
    .is_none()
        || positions(
            prefix,
            &[
                "uwEventDialogControl",
                "=",
                "EventDialogControl",
                "(",
                ")",
                ";",
            ],
        )
        .count()
            != 1
        || positions(w, &["uwEventDialogControl", "="]).count() != 2
    {
        return false;
    }
    let clicks = stores(w, slot, "uwEventDialogControl");
    if clicks.is_empty() {
        return false;
    }
    if !player {
        return true;
    }
    let Some(index) = column(prefix, "uwEventPlayer", "uwDataplayer") else {
        return false;
    };
    if positions(
        prefix,
        &["uwEventPlayer", "=", "EventPlayer", "(", ")", ";"],
    )
    .count()
        != 1
        || positions(w, &["uwEventPlayer", "="]).count() != 2
    {
        return false;
    }
    let players = stores(w, index, "uwEventPlayer");
    players.len() == clicks.len() && players.iter().zip(clicks).all(|(a, b)| a.abs_diff(b) == 7)
}

pub(super) fn comparisons(
    w: Words,
    owner: &str,
    target: &str,
    reverse: bool,
    excluded: bool,
    resumed: bool,
) -> Result<usize, String> {
    let operand = if resumed {
        target.replace("[EventPlayer()]", "[uwEventPlayer]")
    } else {
        target.to_string()
    };
    let op = if excluded { "!=" } else { "==" };
    let cursor = if resumed {
        "uwEventDialogControl"
    } else {
        "EventDialogControl()"
    };
    let expr = if reverse {
        format!("{operand}{op}{cursor}")
    } else {
        format!("{cursor}{op}{operand}")
    };
    let pat = tokens(&expr)?;
    let mut hits = positions(w, &pat).filter(|&i| {
        (!reverse || i == 0 || matches!(w[i - 1], "(" | "&&" | "||" | "return" | "=" | ","))
            && matches!(w.get(i + pat.len()), Some(&(")" | "&&" | "||" | ";")))
    });
    let Some(first) = hits.next() else {
        return Ok(0);
    };
    if resumed && !captured(w, first, owner, operand.contains("[uwEventPlayer]")) {
        return Err(format!("Broken click context for {operand}"));
    }
    Ok(1 + hits.count())
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic()) && word(s)
}
fn local_target(w: Words, resumed: bool) -> bool {
    if w.first().is_none_or(|s| !identifier(s)) {
        return false;
    }
    if resumed && w[1..] == ["[", "uwEventPlayer", "]"]
        || !resumed && w[1..] == ["[", "EventPlayer", "(", ")", "]"]
    {
        return true;
    }
    let mut tail = &w[1..];
    while let [".", field, rest @ ..] = tail {
        if !word(field) {
            return false;
        }
        tail = rest;
    }
    match tail {
        [] => true,
        ["[", index, "]"] => decimal(index) && (*index == "0" || !index.starts_with('0')),
        _ => false,
    }
}
fn after_arm(w: Words, start: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, t) in w.iter().enumerate().skip(start) {
        match *t {
            "{" => depth += 1,
            "}" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return (w.get(i + 1) == Some(&"else")).then_some(i + 2);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn local_hits(w: Words, alias: &str, target: &str) -> usize {
    if positions(w, &["int", alias, ";"]).count() != 1 {
        return 0;
    }
    let mut hits = 0;
    for i in positions(w, &[alias, "=", "EventDialogControl", "(", ")", ";"]) {
        if i == 0 || !matches!(w[i - 1], ";" | "{" | "}") {
            continue;
        }
        let mut j = i + 6;
        while at(w, j, &["if", "(", alias, "=="]) {
            let Some(brace) = w[j + 4..]
                .iter()
                .position(|v| *v == "{")
                .map(|offset| j + 4 + offset)
            else {
                break;
            };
            if w[brace - 1] != ")" {
                break;
            }
            let arm = &w[j + 4..brace - 1];
            if !local_target(arm, false) {
                break;
            }
            hits += usize::from(arm.concat() == target);
            let Some(next) = after_arm(w, brace) else {
                break;
            };
            j = next;
        }
    }
    hits
}

// Only compiler-issued PC guards may appear between capture and dispatch.
fn pc(w: Words) -> bool {
    match w {
        ["false"] => true,
        ["(", "uwPc", ">=", lo, "&&", "uwPc", "<=", hi, ")"] => decimal(lo) && decimal(hi),
        _ => false,
    }
}
fn arm<'a>(w: Words<'a>, alias: &'a str) -> Option<Words<'a>> {
    let w = w
        .strip_prefix(&["if", "("])?
        .strip_suffix(&[")", ")", ")"])?;
    let split = w.iter().position(|s| *s == "||")?;
    if !pc(&w[..split]) {
        return None;
    }
    let path = w[split..].strip_prefix(&["||", "(", "uwPc", "==", "0", "&&", "(", alias, "=="])?;
    local_target(path, true).then_some(path)
}

pub fn resumed_local_hits(w: Words, owner: &str, alias: &str, target: &str) -> usize {
    let player = target.ends_with("[EventPlayer()]");
    let operand = target.replace("[EventPlayer()]", "[uwEventPlayer]");
    if positions(w, &["int", alias, ";"]).count() != 1 {
        return 0;
    }
    let assignment = [alias, "=", "uwEventDialogControl", ";"];
    let mut initial = positions(w, &assignment);
    let Some(start) = initial.next() else {
        return 0;
    };
    if initial.next().is_some() || !captured(w, start, owner, player) {
        return 0;
    }
    let slot = column(&w[..start], "uwEventDialogControl", "uwDatacontrol");
    for i in positions(w, &[alias, "="]) {
        if i == start {
            continue;
        }
        let Some(&field) = w.get(i + 2) else { return 0 };
        if i > start
            || !digit_column(field, "uwDatacontrol")
            || Some(field) == slot
            || !at(w, i + 3, &["[", "uwSlot", "]", ";"])
            || stores(w, field, alias).is_empty()
        {
            return 0;
        }
    }
    let mut j = start + 4;
    if at(w, j, &["}", "if"]) {
        let Some(offset) = w[j..].iter().take(18).position(|s| *s == "{") else {
            return 0;
        };
        let Some(guard) = w[j..j + offset]
            .strip_prefix(&["}", "if", "(", "uwPc", "==", "0", "||"])
            .and_then(|s| s.strip_suffix(&[")"]))
        else {
            return 0;
        };
        if !pc(guard) {
            return 0;
        }
        j += offset + 1;
    }
    let mut hits = 0;
    while at(w, j, &["if", "("]) {
        let Some(brace) = w[j..]
            .iter()
            .position(|s| *s == "{")
            .map(|offset| offset + j)
        else {
            return 0;
        };
        let Some(path) = arm(&w[j..brace], alias) else {
            return 0;
        };
        if player && path.get(2) != Some(&"uwEventPlayer") {
            return 0;
        }
        hits += usize::from(path.concat() == operand);
        let Some(next) = after_arm(w, brace) else {
            break;
        };
        j = next;
    }
    hits
}
