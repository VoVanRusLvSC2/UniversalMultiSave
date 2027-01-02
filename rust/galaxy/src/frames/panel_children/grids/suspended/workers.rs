use super::*;
type Edit = (usize, usize, String);

// The token replaces a raw engine handle only in the park/reload pair.
// Ordinary calls and locals in a running worker still see native handles.
fn spill(
    p: &Program<'_>,
    worker: &str,
    local: &str,
    key: &str,
    site: Option<usize>,
    packed: bool,
    changes: &mut Vec<Edit>,
) -> Option<usize> {
    let w = p.w;
    let (_, b) = p.body(worker)?;
    let end = p.pairs[b];
    let id = worker.strip_prefix("UMSW_Run")?;
    id.parse::<usize>().ok()?;
    single(positions(
        &w[b..end],
        &["uwSlot", "=", "UMSW_Claim", "(", id, ")", ";"],
    ))?;
    let read = single(
        positions(&w[b..end], &[local, "="])
            .map(|j| b + j + 2)
            .filter(|&j| {
                if packed {
                    w[j] == if site.is_some() {
                        "UMSW97_Cell"
                    } else {
                        "UMSW97_Resume"
                    }
                } else {
                    w[j].starts_with("uwDataint")
                }
            }),
    )?;
    let stop = read + w[read..end].iter().position(|&s| s == ";")?;
    let cell = single(w[read..stop].iter().enumerate().filter_map(|(i, s)| {
        s.strip_prefix("uwDataint")?
            .parse::<usize>()
            .ok()
            .map(|_| read + i)
    }))?;
    let data = w[cell];
    let value = format!("UMSW97_Resume(\"{key}\",{data}[uwSlot])");
    let (reload, save) = if let Some(n) = site {
        (
            format!("UMSW97_Cell({value},{n})"),
            format!("UMSW97_Borrow(\"{key}\",{local},{n})"),
        )
    } else {
        (value, format!("UMSW97_Token(\"{key}\",{local})"))
    };
    let save = format!("UMSW97_Spill(\"{key}\",{save})");
    let expected = if packed {
        reload.clone()
    } else {
        format!("{data}[uwSlot]")
    };
    if w[read..stop] != tokens(&expected).ok()? {
        return None;
    }
    changes.push((read, stop, reload));
    let mut stores = 0;
    for i in positions(&w[b..end], &[data, "[", "uwSlot", "]"]).map(|i| b + i) {
        if i == cell {
            continue;
        }
        if w[i + 4] != "=" {
            return None;
        }
        let at = i + 5;
        let rhs = if packed { save.as_str() } else { local };
        let words = tokens(rhs).ok()?;
        if !w[at..].starts_with(&words) || w.get(at + words.len()) != Some(&";") {
            return None;
        }
        changes.push((at, at + words.len(), save.clone()));
        stores += 1;
    }
    (stores > 0).then_some(stores)
}

pub(super) fn edits(p: &Program<'_>, window: &Window, packed: bool) -> Option<Vec<Edit>> {
    let w = p.w;
    let key = window.key();
    let mut changes = vec![];
    let local = window.local.as_str();
    let (_, b) = p.body(&window.worker)?;
    let end = p.pairs[b];
    let body = &w[b..end];
    let start = b + single(positions(
        body,
        &[local, "=", "DialogLastCreated", "(", ")", ";"],
    ))?;
    if w[start - 2] != ")"
        || w[start - 1] != ";"
        || bare(w[p.pairs[start - 2].checked_sub(1)?]) != "DialogCreate"
    {
        return None;
    }
    let destroy = b + single(
        positions(body, &["(", local, ")", ";"]).filter_map(|index| {
            let at = index.checked_sub(1)?;
            (body[at] == "UMSX_DialogDestroy" || !packed && body[at] == "DialogDestroy")
                .then_some(at)
        }),
    )?;
    if destroy <= start {
        return None;
    }
    let stores = spill(p, &window.worker, local, &key, None, packed, &mut changes)?;
    for (worker, (var, n)) in &window.borrowers {
        if *n >= window.fields.len() || window.fields[*n].is_empty() {
            return None;
        }
        spill(p, worker, var, &key, Some(*n), packed, &mut changes)?;
    }
    let mut add = |at: usize, text: String| -> Option<()> {
        if packed && !w.get(at..)?.starts_with(&tokens(&text).ok()?) {
            return None;
        }
        changes.push((at, at, format!("\n        {text}\n        ")));
        Some(())
    };
    add(start + 6, format!("UMSW97_Open(\"{key}\",{local});"))?;
    let close = format!("UMSW97_Clear{key}({local});");
    add(
        if packed {
            destroy.checked_sub(tokens(&close).ok()?.len())?
        } else {
            destroy
        },
        close,
    )?;
    let mut n = 0;
    let mut stops = 0;
    let mut parks = 0;
    for i in start + 6..destroy {
        if w[i].starts_with("UMSW_Park") && w[i + 1] == "(" {
            parks += 1;
            stops |= 1u32.checked_shl(n as u32)?;
        }
        if w[i] != local || w[i - 1] != "(" || w[i + 1] != "," {
            continue;
        }
        if matches!(bare(w[i - 2]), "DialogSetImageVisible" | "DialogSetVisible") {
            continue;
        }
        let (kind, semi, name) = discover::child(p, i - 2)?;
        let target = window.fields.get(n)?;
        if window.shape.as_bytes()[n] != kind as u8 || (!target.is_empty() && *target != name) {
            return None;
        }
        if target.is_empty() && !body.windows(3).any(|s| s == ["int", &name, ";"]) {
            return None;
        }
        let at = semi + 7 + if name.contains('[') { 3 } else { 0 };
        add(
            at,
            format!("UMSW97_Add(\"{key}\",{local},{name},\"{kind}\",{n});"),
        )?;
        n += 1;
    }
    if n != window.fields.len() || stops != window.stops || parks != stores {
        return None;
    }
    for (_, f) in window.links() {
        let field = tokens(f).ok()?;
        if !window.families.contains_key(&indexed_path(f)) {
            return None;
        }
        for at in positions(body, &field).map(|j| j + b) {
            if at >= 2 && w[at - 1] == "(" && bare(w[at - 2]) == "DialogControlDestroy" {
                return None;
            }
        }
    }
    Some(changes)
}
