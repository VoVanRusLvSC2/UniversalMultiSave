//! Anonymous, conditional rows. Observe actual constructors during the
//! original call. A restore never re-evaluates an item query or a predicate.
use super::super::variants::call_end;
use super::{
    shapes::{range, Evidence},
    *,
};

pub(super) const FORWARD:&str=concat!(
    "void UMSW90_Image(int panel,int w,int h,int anchor,int dx,int dy,text tooltip,string image,int kind,bool tiled,color tint,int blend);\n",
    "void UMSW90_Label(int panel,int w,int h,int anchor,int dx,int dy,text caption,color tint,bool writeout,fixed duration);\n",
    "void UMSW90_End(int panel);\n",
);
pub(super) const OBSERVE: &str = galaxy!("AnonymousSections90");

// A maximal sequence bounds each section independently. Do not expand
// the Cartesian product of optional rows into generated Galaxy branches.
fn layouts(e: &mut Evidence, sections: &[(usize, usize)]) -> Option<()> {
    let mut recipe = String::new();
    for &(n, k) in sections {
        let pairs = n.checked_mul(k)?;
        if pairs > 47 || recipe.len() + 1 + pairs * 2 > 96 {
            return None;
        }
        recipe.push('L');
        recipe.push_str(&"IL".repeat(pairs));
    }
    e.shapes.insert(recipe, "+".into());
    Some(())
}

// Only top-level commas delimit arguments. In particular a false inside
// the text or color expression cannot establish disabled writeout.
pub(super) fn stock_args(p: &Program<'_>, at: usize, arity: usize) -> Option<()> {
    checked_args(p, at, arity, false)
}

pub(super) fn checked_args(p: &Program<'_>, at: usize, arity: usize, timed: bool) -> Option<()> {
    let w = p.w;
    let end = p.pairs[at + 1];
    let mut i = at + 2;
    let mut args = 1;
    while i < end {
        if w[i] == "," {
            if arity == 10
                && args == 8
                && w.get(i + 1..i + 3)? != ["false", ","]
                && !(timed && w.get(i + 1..i + 3)? == ["true", ","])
            {
                return None;
            }
            args += 1;
        }
        i = p.pairs[i].max(i) + 1;
    }
    (args == arity).then_some(())
}

// A diagnostic emitted by the original builder is never replayed.
fn diagnostic(p: &Program<'_>, i: usize) -> Option<()> {
    let w = p.w;
    call_end(p, i)?;
    let (a, b) = p.body(w[i])?;
    let ["text", arg] = w.get(a + 1..b - 1)? else {
        return None;
    };
    let body = &w[b + 1..p.pairs[b]];
    if w[a - 2] != "void"
        || !matches!(body,["if","(","(",_,".",_,"==","true",")",")","{","TriggerDebugOutput","(",_,",",message,",","true",")",";","}"] if message==arg)
    {
        return None;
    }
    Some(())
}

// A section starts with a top-level caption, followed by a bounded
// loop. Each image and its caption must share the same enclosing block.
pub(super) fn rows(
    p: &Program<'_>,
    name: &str,
    e: &mut Evidence,
    packed: bool,
    buttons: Option<(&str, usize)>,
) -> Option<BTreeSet<usize>> {
    let w = p.w;
    let (a, b) = p.body(name)?;
    let (host, cell) = match (w.get(a + 1..b - 1)?, buttons) {
        (["int", host, ",", "int", _], None) => (*host, None),
        (["int", seat, ",", "int", host, ",", "int", row], Some((path, _)))
            if seat != row && host != seat && host != row =>
        {
            (
                *host,
                Some(
                    path.replace("[i0]", &format!("[{row}]"))
                        .replace("[i1]", &format!("[{seat}]")),
                ),
            )
        }
        _ => return None,
    };
    if w[a - 2] != "void" {
        return None;
    }
    let mut sections = vec![];
    let mut header = false;
    let mut active = None;
    let mut image = None;
    let mut button = None;
    let mut column = None;
    let mut reads = BTreeSet::new();
    let mut writes = BTreeSet::new();
    let mut fade = None;
    let mut blocks = vec![b];
    let mut tooltip = None;
    let mut trace = format!("{name}:");
    for i in b + 1..p.pairs[b] {
        let f = bare(w[i]);
        let block = *blocks.last()?;
        if w[i] == host && !e.renames.last().is_some_and(|(k, _)| *k + 2 == i) {
            return None;
        }
        match f {
            "{" => {
                blocks.push(i);
                trace.push('{');
            }
            "}" => {
                if image == Some(block) || button == Some(block) {
                    return None;
                }
                blocks.pop()?;
                if active == Some(block) {
                    active = None
                }
                trace.push('}');
            }
            "while" | "switch" | "break" | "continue" | "return" | "do" => return None,
            "for" => {
                let (axis, first, end) = range(p, b, i)?;
                let open = p.pairs[i + 1] + 1;
                if block != b
                    || !header
                    || w.get(open) != Some(&"{")
                    || w[open + 1..=p.pairs[open]].windows(3).any(|s| {
                        s[0] == axis
                            && (s[1] == "="
                                || s[2] == "="
                                    && matches!(
                                        s[1],
                                        "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^"
                                    ))
                    })
                {
                    return None;
                }
                header = false;
                active = Some(open);
                if let Some((_, width)) = buttons {
                    if sections.len() > 1 {
                        return None;
                    }
                    if let [(trips, pairs)] = sections.as_slice() {
                        if end > width {
                            return None;
                        }
                        column = Some(axis);
                        e.choice = Some(Choice {
                            pairs: trips * pairs,
                            first,
                            end,
                        });
                    }
                }
                trace.push_str(&format!("F{first}-{end}"));
                sections.push((end - first, 0usize));
            }
            "if" => {
                if w[i + 1] != "(" || w.get(p.pairs[i + 1] + 1) != Some(&"{") {
                    return None;
                }
            }
            "libNtve_gf_CreateDialogItemLabel"
            | "libNtve_gf_CreateDialogItemImage"
            | "libNtve_gf_CreateDialogItemButton"
            | "UMSW90_Button"
            | "UMSW90_Image"
            | "UMSW90_Label" => {
                let end = call_end(p, i)?;
                let (wrapper, arity) = if f.ends_with("Button") {
                    ("UMSW90_Button", 9)
                } else if f.ends_with("Label") {
                    ("UMSW90_Label", 10)
                } else {
                    ("UMSW90_Image", 12)
                };
                if packed != (w[i] == wrapper)
                    || (!packed && f.starts_with("UMSW90_"))
                    || !matches!(w[i - 1], "{" | "}" | ";")
                    || w.get(i + 2..i + 4)? != [host, ","]
                {
                    return None;
                }
                stock_args(p, i, arity)?;
                if arity == 9 {
                    let axis = column?;
                    if active.is_none() || image.is_some() || button.replace(block).is_some() {
                        return None;
                    }
                    let target = cell.as_ref()?.replace("[i2]", &format!("[{axis}]"));
                    let assignment = format!("{target}=DialogControlLastCreated();");
                    let stmt = tokens(&assignment).ok()?;
                    let close = end + stmt.len();
                    if w.get(end + 1..=close)? != stmt {
                        return None;
                    }
                    writes.insert(end + 1);
                    reads.insert(close - 3);
                    e.edits
                        .push((close, format!("UMSW90_Bind({host},{axis});")));
                    let at = close + 1;
                    if bare(w.get(at)?) == "DialogControlFadeTransparency" {
                        let f_end = call_end(p, at)?;
                        if !matches!(
                            w.get(at + 1..=f_end)?,
                            [
                                "(",
                                "DialogControlLastCreated",
                                "(",
                                ")",
                                ",",
                                "PlayerGroupAll",
                                "(",
                                ")",
                                ",",
                                "0.0",
                                ",",
                                _,
                                ")",
                                ";"
                            ]
                        ) {
                            return None;
                        }
                        fade = Some(at);
                        reads.insert(at + 2);
                    }
                    trace.push('B');
                } else if arity == 10 {
                    if block == b {
                        if header {
                            return None;
                        }
                        header = true;
                    } else {
                        if image.take() != Some(block) {
                            return None;
                        }
                        sections.last_mut()?.1 += 1;
                    }
                    trace.push('L');
                } else {
                    if active.is_none() || image.replace(block).is_some() {
                        return None;
                    }
                    if column.is_some() && button.take() != Some(block) {
                        return None;
                    }
                    let t = end + 1;
                    if bare(w.get(t)?) != "libNtve_gf_SetDialogItemTooltip"
                        || !matches!(
                            w.get(t + 1..t + 13)?,
                            [
                                "(",
                                "DialogControlLastCreated",
                                "(",
                                ")",
                                ",",
                                _,
                                ",",
                                "PlayerGroupAll",
                                "(",
                                ")",
                                ")",
                                ";"
                            ]
                        )
                    {
                        return None;
                    }
                    tooltip = Some(t);
                    trace.push('I');
                }
                e.renames.push((i, wrapper));
            }
            "libNtve_gf_SetDialogItemTooltip" if tooltip == Some(i) => (),
            "DialogControlFadeTransparency" if fade == Some(i) => (),
            "DialogControlLastCreated" if tooltip == i.checked_sub(2) || reads.contains(&i) => (),
            _ if identifier(f) && w[i + 1] == "(" => {
                // Only expression operands can be opaque (e.g. mod asset
                // lookups). Check both engine cursors after evaluating them.
                if matches!(w[i - 1], "{" | "}" | ";") {
                    diagnostic(p, i)?;
                } else if f.contains("Dialog")
                    || f.starts_with("Trigger")
                    || f.starts_with("Wait")
                    || !matches!(w[i - 1], "=" | "+" | "," | "(")
                {
                    return None;
                }
            }
            _ => (),
        }
    }
    if header || image.is_some() || sections.is_empty() || sections.iter().any(|&(_, k)| k == 0) {
        return None;
    }
    e.patterns.push(trace);
    if buttons.is_some() {
        e.choice?;
        if writes.is_empty() || button.is_some() {
            return None;
        }
    } else {
        layouts(e, &sections)?;
    }
    Some(writes)
}

pub(super) fn analyze(p: &Program<'_>, window: &str, raw: bool, packed: bool) -> Option<Evidence> {
    let w = p.w;
    let (base, member) = window.strip_suffix("[i0]")?.split_once('.')?;
    let mut e = Evidence::default();
    let mut builder = None;
    let mut arg = None;
    for i in positions(w, &[base, ".", member, "["]) {
        if Some(i) == arg {
            continue;
        }
        let j = i + 6;
        if w.get(i + 5) != Some(&"]") || !identifier(w[i + 4]) {
            return None;
        }
        if !w[j..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
            if raw
                && !(w[j..].starts_with(&["=", "c_invalidDialogId", ";"])
                    || w.get(i.checked_sub(2)?..i)? == ["DialogSetVisible", "("]
                        && w.get(j) == Some(&","))
            {
                return None;
            }
            continue;
        }
        if i < 3
            || w[i - 1] != ";"
            || !(0..i - 2)
                .rev()
                .take_while(|&k| !matches!(w[k], ";" | "{" | "}"))
                .any(|k| bare(w[k]) == "DialogCreate" && p.pairs[k + 1] == i - 2)
        {
            return None;
        }
        let call = j + 5;
        let name = *w.get(call)?;
        let end = call_end(p, call)?;
        if builder.replace((name, call)).is_some()
            || !identifier(name)
            || w.get(call + 2..call + 8)? != &w[i..j]
            || w.get(call + 8..=end)? != [",", w[i + 4], ")", ";"]
        {
            return None;
        }
        arg = Some(call + 2);
        let target = w[i..j].concat();
        e.edits.push((j + 4, format!("UMSW77_Open({target});")));
        e.edits.push((end, format!("UMSW90_End({target});")));
    }
    let (name, call) = builder?;
    let quoted = format!("\"{name}\"");
    if w.contains(&quoted.as_str())
        || positions(w, &[name]).any(|i| i != call && (i == 0 || w[i - 1] != "void"))
    {
        return None;
    }
    rows(p, name, &mut e, packed, None)?;
    Some(e)
}
