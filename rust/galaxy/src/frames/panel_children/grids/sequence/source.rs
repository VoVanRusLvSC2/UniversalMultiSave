//! Match the two producers independently, then compare their complete
//! publication sequence with the two lowered workers.
use super::*;

pub(super) fn span(p: &Program<'_>, pos: usize) -> Option<(usize, usize)> {
    let f = shapes::enter(p, pos)?;
    Some((f, p.pairs[p.pairs[f + 2] + 1]))
}

pub(super) fn assignment(w: Words<'_>, at: usize) -> Option<&str> {
    if !identifier(w.get(at)?)
        || !w
            .get(at + 1..)?
            .starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
    {
        return None;
    }
    Some(w[at])
}

pub(super) fn stocks(
    p: &Program<'_>,
    start: usize,
    end: usize,
) -> Option<Vec<(usize, usize, char)>> {
    let mut draws = vec![];
    for i in start..end {
        let f = bare(p.w[i]);
        if p.w[i + 1] != "(" || !f.starts_with("libNtve_gf_CreateDialogItem") {
            continue;
        }
        let (kind, n) = match f {
            "libNtve_gf_CreateDialogItemImage" => ('I', 12),
            "libNtve_gf_CreateDialogItemLabel" => ('L', 10),
            _ => return None,
        };
        sections::stock_args(p, i, n)?;
        let after = call_end(p, i)? + 1;
        if after > end || !matches!(p.w[i - 1], "{" | "}" | ";") {
            return None;
        }
        draws.push((i, after, kind));
    }
    Some(draws)
}

fn handlers(p: &Program<'_>, trigger: &str) -> Option<(usize, usize)> {
    let w = p.w;
    let init = single(positions(w, &[trigger, "=", "TriggerCreate", "("]))?;
    let name = w[init + 4].strip_prefix('"')?.strip_suffix('"')?;
    let (_, b) = p.body(name)?;
    let call = single(positions(
        w,
        &[
            "TriggerExecute",
            "(",
            trigger,
            ",",
            "true",
            ",",
            "false",
            ")",
            ";",
        ],
    ))?;
    for i in positions(w, &[trigger]) {
        if i != init && i != call + 2 && !w[..i].ends_with(&["trigger"]) {
            return None;
        }
    }
    for i in positions(w, &[name]) {
        if i == 0 || w[i - 1] != "bool" {
            return None;
        }
    }
    Some((b, p.pairs[b]))
}

// No surviving external reader may observe retirement of this group.
fn uses(p: &Program<'_>, s: &Sequence, main: (usize, usize), side: (usize, usize)) -> Option<()> {
    let w = p.w;
    for (name, dialog, array) in [
        (&s.owner, true, false),
        (&s.prefix, false, true),
        (&s.tip, false, false),
    ] {
        let mut decl = false;
        let mut init = false;
        for i in positions(w, &[name]) {
            if i < 2 {
                return None;
            }
            if !decl
                && w.get(i + 1) == Some(&";")
                && (if array {
                    w[i - 1] == "]" && w[p.pairs[i - 1].checked_sub(1)?] == "int"
                } else {
                    w[i - 1] == "int"
                })
            {
                decl = true;
                continue;
            }
            let last = if array {
                if w.get(i + 1) != Some(&"[") {
                    return None;
                }
                p.pairs[i + 1] + 1
            } else {
                i + 1
            };
            let sentinel = if dialog {
                "c_invalidDialogId"
            } else {
                "c_invalidDialogControlId"
            };
            if !init
                && w.get(last..)?.starts_with(&["=", sentinel, ";"])
                && matches!(
                    w[shapes::enter(p, i)? + 1],
                    "InitGlobals" | "umsSourceInitGlobals"
                )
            {
                init = true;
                continue;
            }
            if !(main.0 < i && i < main.1 || side.0 < i && i < side.1) {
                return None;
            }
            if *w.get(last)? == "=" {
                if !w[last..].starts_with(&[
                    "=",
                    if dialog {
                        "DialogLastCreated"
                    } else {
                        "DialogControlLastCreated"
                    },
                    "(",
                    ")",
                    ";",
                ]) {
                    return None;
                }
                continue;
            }
            if w[i - 1] != "("
                || !matches!(
                    (dialog, w[i - 2]),
                    (
                        true,
                        "DialogSetImageVisible"
                            | "DialogSetVisible"
                            | "DialogDestroy"
                            | "libNtve_gf_CreateDialogItemImage"
                    ) | (
                        false,
                        "DialogControlFadeTransparency" | "libNtve_gf_SetDialogItemRotation"
                    )
                )
            {
                return None;
            }
        }
        if !(decl && init) {
            return None;
        }
    }
    Some(())
}

fn calls(p: &Program<'_>, start: usize, end: usize, side: bool) -> Option<Vec<usize>> {
    let w = p.w;
    let mut waits = vec![];
    for i in start..end {
        if matches!(w[i], "break" | "continue" | "?" | "for" | "switch" | "if")
            || (!side && matches!(w[i], "while" | "{" | "}"))
        {
            return None;
        }
        if w[i] == "return" && i + 3 != end {
            return None;
        }
        if w[i + 1] != "(" || !identifier(w[i]) {
            continue;
        }
        match w[i] {
            "Wait" => {
                call_end(p, i)?;
                waits.push(i);
            }
            "while" | "libNtve_gf_SetDialogItemRotation" if side => (),
            "DialogSetImageVisible"
            | "DialogSetVisible"
            | "DialogDestroy"
            | "TriggerExecute"
            | "SoundPlay"
            | "SoundLink"
            | "libNtve_gf_SetDialogItemDesaturated"
            | "libNtve_gf_SetDialogItemDesaturationColor"
            | "libNtve_gf_SetDialogItemStyle"
            | "libNtve_gf_SetDialogItemText"
                if !side =>
            {
                ()
            }
            "libNtve_gf_CreateDialogItemImage"
            | "libNtve_gf_CreateDialogItemLabel"
            | "DialogControlFadeTransparency"
            | "DialogControlLastCreated"
            | "DialogLastCreated"
            | "StringToText"
            | "StringExternal"
            | "PlayerGroupAll"
            | "ColorWithAlpha"
            | "Color" => (),
            _ => return None,
        }
    }
    Some(waits)
}

pub(super) fn plan(
    p: &Program<'_>,
    owner: &str,
    fields: &BTreeMap<String, usize>,
) -> Option<Sequence> {
    let w = p.w;
    let at = factory::site(p, owner, false)?;
    let main = span(p, at)?;
    let body = p.pairs[main.0 + 2] + 1;
    let end = main.1;
    let local = &w[at..end];
    let launch = at + single(positions(local, &["TriggerExecute", "("]))?;
    let trigger = w[launch + 2];
    let side = handlers(p, trigger)?;
    let hide = at + single(positions(local, &["DialogDestroy", "(", owner, ")", ";"]))?;
    let waits = calls(p, at, end, false)?;
    if waits.len() < 2
        || launch >= waits[0]
        || hide < *waits.last()?
        || hide + 8 != end
        || (body + 1..at).any(|j| w[j] == "{" && p.pairs[j] > at)
    {
        return None;
    }
    let prefix = stocks(p, at, launch)?;
    let mut array = None;
    for (n, (a, b, kind)) in prefix.iter().copied().enumerate() {
        if kind != 'I'
            || !w[a + 2..].starts_with(&["DialogLastCreated", "(", ")", ","])
            || !w[b + 1..].starts_with(&[
                "[",
                &(n + 1).to_string(),
                "]",
                "=",
                "DialogControlLastCreated",
                "(",
                ")",
                ";",
            ])
            || *array.get_or_insert(w[b]) != w[b]
        {
            return None;
        }
    }
    let array = array?;
    let width = prefix.len() + 1;
    if width > 25 || fields.get(&format!("{array}[i0]")) != Some(&width) {
        return None;
    }
    let late = stocks(p, launch, end)?;
    let (label, _, kind) = *late.last()?;
    if late.len() < 2
        || late.len() > 17
        || kind != 'L'
        || late[0].0 < waits[0]
        || label >= waits[1]
        || late
            .iter()
            .any(|(i, _, _)| !w[i + 2..].starts_with(&["DialogLastCreated", "(", ")", ","]))
    {
        return None;
    }
    // After the second wait the implicit control is the caption.
    // No other cursor use may cross a suspension without a rebinding.
    for i in waits[0]..end {
        if w[i] == "DialogLastCreated" && !late.iter().any(|&(a, _, _)| i == a + 2) {
            return None;
        }
        if i > waits[1]
            && w[i] == "DialogControlLastCreated"
            && (w[i - 1] != "("
                || !matches!(
                    w[i - 2],
                    "DialogControlFadeTransparency" | "libNtve_gf_SetDialogItemText"
                ))
        {
            return None;
        }
    }
    let mut locals = vec![];
    for &(_, b, k) in &late[..late.len() - 1] {
        let name = assignment(w, b)?;
        if k != 'I' || locals.iter().any(|l| l == name) {
            return None;
        }
        single(positions(&w[body..at], &["int", name, ";"]))?;
        single(positions(
            &w[body..at],
            &[name, "=", "c_invalidDialogControlId", ";"],
        ))?;
        for j in positions(local, &[name]).map(|j| at + j) {
            if j != b && !w[..j].ends_with(&["DialogControlFadeTransparency", "("]) {
                return None;
            }
        }
        locals.push(name.to_owned());
    }
    let effects = stocks(p, side.0, side.1)?;
    let flashes = effects.len().checked_sub(1)?;
    if !(1..=24).contains(&flashes)
        || effects
            .iter()
            .any(|&(i, _, k)| k != 'I' || w[i + 2..i + 4] != [owner, ","])
    {
        return None;
    }
    let tip = assignment(w, effects[flashes].1)?;
    if fields.len() != 2 || fields.get(tip) != Some(&0) {
        return None;
    }
    let secondary = calls(p, effects[0].0, side.1, true)?;
    if secondary.len() != effects.len() {
        return None;
    }
    for (n, &(_, b, _)) in effects.iter().enumerate() {
        if secondary[n] < b
            || n < flashes && (secondary[n] >= effects[n + 1].0 || assignment(w, b).is_some())
        {
            return None;
        }
    }
    let test = side.0 + single(positions(&w[side.0..side.1], &["while", "(", "("]))?;
    let flag = w[test + 3];
    let create = p.pairs[at - 2].checked_sub(1)?;
    let flag_on = create.checked_sub(4)?;
    let flag_off = hide.checked_sub(4)?;
    // The animation cannot outlive this pair through a third writer.
    if positions(w, &[flag, "="]).any(|i| {
        i != flag_on
            && i != flag_off
            && !(w.get(i + 2..i + 4) == Some(&["false", ";"])
                && shapes::enter(p, i)
                    .is_some_and(|f| matches!(w[f + 1], "InitGlobals" | "umsSourceInitGlobals")))
    }) {
        return None;
    }
    if !w[test + 4..].starts_with(&["==", "true", ")", ")", "{"])
        || test < effects[flashes].1
        || test > secondary[flashes]
        || !w[..hide].ends_with(&[flag, "=", "false", ";"])
        || !w[..create].ends_with(&[flag, "=", "true", ";"])
    {
        return None;
    }
    let seq = Sequence {
        owner: owner.into(),
        prefix: array.into(),
        width,
        tip: tip.into(),
        locals,
        flashes,
        trigger: trigger.into(),
        limit: waits.len(),
        main: 0,
        side: 0,
    };
    uses(p, &seq, main, side)?;
    Some(seq)
}
