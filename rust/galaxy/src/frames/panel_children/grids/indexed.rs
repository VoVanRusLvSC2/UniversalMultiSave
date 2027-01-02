//! The parent is indexed by (seat, row). Its optional buttons are
//! recorded by (row, seat, column). Match actual arguments, never names.
use super::super::variants::{call_end, slot};
use super::{shapes::Evidence, *};

pub(super) const FORWARD:&str=concat!(
    "void UMSW90_Empty(int panel);\n",
    "void UMSW90_Button(int panel,int w,int h,int anchor,int dx,int dy,text tooltip,text caption,string hover);\n",
    "void UMSW90_Bind(int panel,int column);\n",
);
pub(super) const OBSERVE: &str = galaxy!("IndexedSections92");

// Stale slots in the previous generation are harmless only when they
// are consumed by a click comparison or a guarded, write-only effect.
fn effect(p: &Program<'_>, i: usize, after: usize) -> Option<()> {
    let w = p.w;
    let (at, flash) = match w.get(i.checked_sub(2)?..i)? {
        [_, "("] => (i - 2, true),
        [_, ","] if w.get(i.checked_sub(3)?) == Some(&"(") => (i.checked_sub(4)?, false),
        _ => return None,
    };
    let end = call_end(p, at)?;
    if !matches!(
        w.get(after..=end)?,
        [",", "PlayerGroupSingle", "(", _, ")", ")", ";"]
    ) {
        return None;
    }
    let (a, b) = p.body(w[at])?;
    let (id, group, level) = match w.get(a + 1..b - 1)? {
        ["int", id, ",", "playergroup", group] if flash => (*id, *group, ""),
        ["fixed", level, ",", "int", id, ",", "playergroup", group] if !flash => {
            (*id, *group, *level)
        }
        _ => return None,
    };
    let body = &w[b + 1..p.pairs[b]];
    let guard = format!("if(({id}!=c_invalidDialogControlId)&&({id}!=c_invalidDialogControlId)){{");
    let rest = body.strip_prefix(tokens(&guard).ok()?.as_slice())?;
    match rest {
        [op, "(", item, ",", asset, ",", players, ")", ";", "}"]
            if flash
                && bare(op) == "libNtve_gf_SetDialogItemFlash"
                && *item == id
                && asset.starts_with('"')
                && *players == group =>
        {
            Some(())
        }
        [op, "(", item, ",", players, ",", "0.0", ",", amount, ")", ";", "}"]
            if !flash
                && bare(op) == "DialogControlFadeTransparency"
                && *item == id
                && *players == group
                && *amount == level =>
        {
            Some(())
        }
        _ => None,
    }
}

fn references(
    p: &Program<'_>,
    path: &str,
    mut writes: BTreeSet<usize>,
    raw: bool,
    e: &mut Evidence,
) -> Option<()> {
    let (base, member) = path.strip_suffix("[i1][i2]")?.split_once("[i0].")?;
    let w = p.w;
    for i in positions(w, &[base, "["]) {
        let Some((name, j)) = slot(p, i, base) else {
            continue;
        };
        if name != member || writes.remove(&i) {
            continue;
        }
        if w.get(j) != Some(&"[") {
            return None;
        }
        let col = p.pairs[j] + 1;
        if w.get(col) != Some(&"[") {
            return None;
        }
        let after = p.pairs[col] + 1;
        let tail = w.get(after..)?;
        if tail.starts_with(&["=", "c_invalidDialogControlId", ";"]) {
            continue;
        }
        if tail.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            return None;
        }
        if !tail.starts_with(&["==", "EventDialogControl", "(", ")"]) {
            if raw {
                effect(p, i, after)?;
            }
            continue;
        }
        if w.get(j..col)? != ["[", "EventPlayer", "(", ")", "]"] || j != i + 6 || after != col + 3 {
            return None;
        }
        let fun = (0..i).rev().find(|&k| {
            w[k] == "bool"
                && w[k + 2] == "("
                && w.get(p.pairs[k + 2] + 1) == Some(&"{")
                && p.pairs[p.pairs[k + 2] + 1] > i
        })?;
        let name = w[fun + 1];
        let q = format!("\"{name}\"");
        let s = single(positions(w, &["=", "TriggerCreate", "(", &q, ")", ";"]))?;
        let t = w[s.checked_sub(1)?];
        p.listener(t, name)?;
        e.listeners.insert((t.into(), name.into(), e.choice?.first));
        e.patterns
            .push(format!("click:{name}:{}:{}", w[i + 2], w[col + 1]));
    }
    (writes.is_empty() && e.listeners.len() == 1 && e.patterns.len() == 2).then_some(())
}

pub(super) fn analyze(
    p: &Program<'_>,
    window: &str,
    cells: &Cells,
    raw: bool,
    packed: bool,
) -> Option<Evidence> {
    let w = p.w;
    let (base, member) = window.strip_suffix("[i0][i1]")?.split_once('.')?;
    let (buttons, &('B', width)) = cells.first_key_value()? else {
        return None;
    };
    if cells.len() != 1 || !(1..=24).contains(&width) {
        return None;
    }
    let mut e = Evidence::default();
    let mut arg = None;
    let mut builder = None;
    let mut placeholder = false;
    let mut retirements = 0;
    for i in positions(w, &[base, ".", member, "["]) {
        if arg == Some(i) {
            continue;
        }
        let [seat, "]", "[", row, "]"] = w.get(i + 4..i + 9)? else {
            return None;
        };
        if !identifier(seat) || !identifier(row) || seat == row {
            return None;
        }
        let j = i + 9;
        let tail = &w[j..];
        if !tail.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
            if raw && !tail.starts_with(&["=", "c_invalidDialogId", ";"]) {
                match w.get(i.checked_sub(2)?..i)? {
                    ["DialogSetVisible", "("] if tail.first() == Some(&",") => (),
                    ["DialogDestroy", "("] if tail.starts_with(&[")", ";"]) => retirements += 1,
                    _ => return None,
                }
            }
            continue;
        }
        if i < 3 || w[i - 1] != ";" {
            return None;
        }
        let creator = (0..i - 2)
            .rev()
            .take_while(|&k| !matches!(w[k], ";" | "{" | "}"))
            .find(|&k| bare(w[k]) == "DialogCreate" && p.pairs[k + 1] == i - 2)?;
        let call = j + 5;
        let target = w[i..j].concat();
        if w.get(call) == Some(&"}") {
            if placeholder {
                return None;
            }
            placeholder = true;
            e.edits.push((j + 4, format!("UMSW90_Empty({target});")));
            continue;
        }
        let name = *w.get(call)?;
        let end = call_end(p, call)?;
        let expected = format!("{name}({seat},{target},{row});");
        let show = format!("DialogSetVisible({target},PlayerGroupSingle({seat}),true);");
        let retired = format!("({target});");
        let suffix = tokens(&retired).ok()?;
        let prev = creator.checked_sub(suffix.len() + 1)?;
        if builder.replace((name, call)).is_some()
            || !identifier(name)
            || !matches!(w[prev], "DialogDestroy" | "UMSL47_HideDialog")
            || w[prev + 1..creator] != suffix
            || w[call..=end] != tokens(&expected).ok()?
            || !w[end + 1..].starts_with(&tokens(&show).ok()?)
        {
            return None;
        }
        arg = Some(call + 4);
        e.edits.push((j + 4, format!("UMSW77_Open({target});")));
        e.edits.push((end, format!("UMSW90_End({target});")));
    }
    let (name, call) = builder?;
    if !placeholder
        || raw && retirements != 1
        || w.contains(&format!("\"{name}\"").as_str())
        || positions(w, &[name]).any(|i| i != call && (i == 0 || w[i - 1] != "void"))
    {
        return None;
    }
    let writes = sections::rows(p, name, &mut e, packed, Some((buttons, width)))?;
    references(p, buttons, writes, raw, &mut e)?;
    Some(e)
}
