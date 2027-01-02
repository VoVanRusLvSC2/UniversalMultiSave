//! Follow the event cursor through direct calls, guarded arms and frame
//! storage. Delimiters, comparisons and assignments are exact token runs.
use super::{decimal, word};
pub use crate::packed::Words;
pub(super) use crate::packed::{positions, tokens};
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

// Current workers claim a numeric frame, then pass the trigger directly at
// every suspension. Each park must save the same event column on that row.
fn parked(w: Words, before: usize, worker: &str, owner: &str, slot: &str) -> bool {
    let Some(id) = worker.strip_prefix("UMSW_Run").filter(|s| decimal(s)) else {
        return false;
    };
    if positions(w, &["UMSW_Claim"]).count() != 1 {
        return false;
    }
    let mut claim = vec!["uwSlot", "=", "UMSW_Claim", "(", id, ")", ";"];
    // Nested activations read their parent before restoring the event.
    // It must reference the very same trigger and claimed frame.
    let nested = w.contains(&"UMSW_Parent");
    if nested {
        if positions(w, &["UMSW_Parent"]).count() != 1 {
            return false;
        }
        claim.extend([
            "uwParent",
            "=",
            "UMSW_Parent",
            "(",
            owner,
            ",",
            "uwSlot",
            ")",
            ";",
        ]);
    }
    claim.extend(["if", "(", "uwSlot", ">", "0", ")", "{"]);
    let Some(at_claim) = positions(&w[..before], &claim).next() else {
        return false;
    };
    let Ok(ends) = crate::packed::delimiters(w) else {
        return false;
    };
    let open = at_claim + claim.len() - 1;
    let close = ends[open];
    if !at(w, close, &["}", "else", "{"])
        || ends[close + 2] >= before
        || column(&w[open..close], "uwEventDialogControl", "uwDatacontrol") != Some(slot)
        || positions(
            &w[close + 2..ends[close + 2]],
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
    {
        return false;
    }
    let mut count = 0;
    for i in positions(w, &["UMSW_Park"]) {
        if i <= close
            || !at(w, i - 2, &["uwSlot", "=", "UMSW_Park", "(", id, ","])
            || !w.get(i + 4).is_some_and(|s| decimal(s) && *s != "0")
            || !at(
                w,
                i + 5,
                &[
                    ",", "uwDelay", ",", owner, ")", ";", "if", "(", "uwSlot", ">", "0", ")", "{",
                ],
            )
        {
            return false;
        }
        let mut body = i + 17;
        if nested {
            // The parent link is committed separately, before the event
            // columns. Require the exact row and the second success guard.
            if !at(
                w,
                body,
                &[
                    "{",
                    "uwParentId",
                    "[",
                    "uwSlot",
                    "]",
                    "=",
                    "uwParent",
                    ";",
                    "}",
                    "if",
                    "(",
                    "uwSlot",
                    ">",
                    "0",
                    ")",
                    "{",
                ],
            ) {
                return false;
            }
            body += 15;
        }
        if stores(&w[body..ends[body]], slot, "uwEventDialogControl").len() != 1 {
            return false;
        }
        count += 1;
    }
    count > 0
        && (!nested || positions(w, &["uwParent", "="]).count() == 1)
        && positions(w, &["uwParentId", "[", "uwSlot", "]", "="]).count()
            == if nested { count } else { 0 }
        && count == stores(w, slot, "uwEventDialogControl").len()
        && positions(w, &["uwSlot", "="]).count() == count + 1
}

/// Return the frame columns only after checking both the original callback
/// and a reload path on the same row of the same handler.
fn captured(w: Words, before: usize, owner: &str, player: bool, worker: Option<&str>) -> bool {
    let prefix = &w[..before];
    let Some(slot) = column(prefix, "uwEventDialogControl", "uwDatacontrol") else {
        return false;
    };
    let legacy = positions(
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
    .count()
        == 1
        && !w.contains(&"UMSW_Park")
        && !w.contains(&"UMSW_Claim");
    if !(legacy || worker.is_some_and(|name| parked(w, before, name, owner, slot)))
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
    worker: Option<&str>,
) -> Result<usize, String> {
    let resumed = worker.is_some();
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
    if resumed && !captured(w, first, owner, operand.contains("[uwEventPlayer]"), worker) {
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
    worker_local_hits(w, owner, alias, target, None)
}

pub(super) fn worker_local_hits(
    w: Words,
    owner: &str,
    alias: &str,
    target: &str,
    worker: Option<&str>,
) -> usize {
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
    if initial.next().is_some() || !captured(w, start, owner, player, worker) {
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
