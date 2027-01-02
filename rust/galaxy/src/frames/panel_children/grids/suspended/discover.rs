use super::*;

pub(super) fn find(
    raw: &Program<'_>,
    available: &BTreeMap<String, usize>,
    live: &Program<'_>,
) -> Vec<Window> {
    let mut result = vec![];
    let mut attempted = BTreeSet::new();
    for at in positions(live.w, &["=", "DialogLastCreated", "(", ")", ";"]).filter(|&i| i > 0) {
        let name = live.w[at - 1];
        if !identifier(name)
            || !attempted.insert(name)
            || !live.w.get(at + 5..).is_some_and(|s| {
                s.starts_with(&["DialogSetImageVisible", "(", name, ",", "false", ")", ";"])
            })
        {
            continue;
        }
        let Some(scope) = shapes::enter(live, at) else {
            continue;
        };
        let worker = live.w[scope + 1];
        if !worker.starts_with("UMSW_Run")
            || !live.w[scope..at]
                .windows(3)
                .any(|s| s == ["int", name, ";"])
        {
            continue;
        }
        if let Some(window) = inspect(raw, available, live, worker, name) {
            result.push(window)
        }
    }
    result
}

pub(super) fn child(p: &Program<'_>, at: usize) -> Option<(char, usize, String)> {
    published(p, at, false)
}

pub(in super::super) fn published(
    p: &Program<'_>,
    at: usize,
    button: bool,
) -> Option<(char, usize, String)> {
    let w = p.w;
    let kind = match bare(w[at]) {
        "libNtve_gf_CreateDialogItemImage" => {
            sections::stock_args(p, at, 12)?;
            'I'
        }
        "libNtve_gf_CreateDialogItemLabel" => {
            sections::stock_args(p, at, 10)?;
            'L'
        }
        "libNtve_gf_CreateDialogItemButton" if button => {
            sections::stock_args(p, at, 9)?;
            'B'
        }
        _ => return None,
    };
    let end = call_end(p, at)?;
    let name = *w.get(end + 1)?;
    if !identifier(name) {
        return None;
    }
    let mut next = end + 2;
    if w.get(next) == Some(&"[") {
        w.get(next + 1)?.parse::<usize>().ok()?;
        if w.get(next + 2) != Some(&"]") {
            return None;
        }
        next += 3;
    }
    if !w[next..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
        return None;
    }
    Some((kind, end, w[end + 1..next].concat()))
}

fn inspect(
    p: &Program<'_>,
    available: &BTreeMap<String, usize>,
    live: &Program<'_>,
    worker: &str,
    local: &str,
) -> Option<Window> {
    let w = p.w;
    let start = single(positions(
        w,
        &[local, "=", "DialogLastCreated", "(", ")", ";"],
    ))?;
    let scope = shapes::enter(p, start)?;
    let body = p.pairs[scope + 2] + 1;
    let close = p.pairs[body];
    let init = single(positions(
        &w[body..start],
        &[local, "=", "c_invalidDialogId", ";"],
    ))? + body;
    let decl = single(positions(&w[body..init], &["int", local, ";"]))? + body + 1;
    let destroy = single(positions(
        &w[start..close],
        &["DialogDestroy", "(", local, ")", ";"],
    ))? + start;
    if w.get(start.checked_sub(2)?..start)? != [")", ";"]
        || w[p.pairs[start - 2].checked_sub(1)?] != "DialogCreate"
        || !w[start + 6..].starts_with(&[
            "DialogSetImageVisible",
            "(",
            local,
            ",",
            "false",
            ")",
            ";",
        ])
    {
        return None;
    }
    let mut window = Window {
        worker: worker.into(),
        local: local.into(),
        shape: String::new(),
        stops: 0,
        fields: vec![],
        families: BTreeMap::new(),
        borrowers: BTreeMap::new(),
        lists: vec![],
        completed: BTreeSet::new(),
    };
    let sites = BTreeSet::from([init, decl, start, destroy + 2]);
    let mut assignments = BTreeSet::new();
    let mut depth = 0;
    let mut cursor = None;
    let mut yielded = false;
    for i in body + 1..close {
        if w[i].starts_with("libNtve_gf_CreateDialogItem")
            || w[i].starts_with("DialogControlCreate")
        {
            cursor = None;
        }
        if let Some(binding) = cursor {
            if matches!(w[i], "Wait" | "TriggerExecute") {
                yielded = true;
            }
            if w[i] == "DialogControlLastCreated"
                && i != binding
                && (yielded
                    || w[i - 1] != "("
                    || !matches!(
                        w[i - 2],
                        "DialogControlFadeTransparency"
                            | "libNtve_gf_SetDialogItemRenderPriority"
                            | "libNtve_gf_SetDialogItemStyle"
                    ))
            {
                return None;
            }
        }
        match w[i] {
            "{" => depth += 1,
            "}" => depth -= 1,
            "return" if i > start && i < destroy => return None,
            "Wait" if i > start && i < destroy => {
                if window.shape.is_empty() {
                    return None;
                }
                window.stops |= 1 << window.shape.len();
            }
            "DialogLastCreated"
                if i > start + 2 && i < destroy && !w[start + 6..i].contains(&"DialogCreate") =>
            {
                return None
            }
            _ => (),
        }
        if (i == start || i == destroy) && depth != 0 {
            return None;
        }
        if w[i] != local || sites.contains(&i) {
            continue;
        }
        if depth != 0 || i <= start || i >= destroy || w[i - 1] != "(" || w[i + 1] != "," {
            return None;
        }
        if matches!(w[i - 2], "DialogSetImageVisible" | "DialogSetVisible") {
            continue;
        }
        let (kind, end, name) = child(p, i - 2)?;
        if window.shape.len() >= 24 {
            return None;
        }
        let family = indexed_path(&name);
        cursor = Some(end + 3 + if name.contains('[') { 3 } else { 0 });
        yielded = false;
        let field = if let Some(&size) = available.get(&family) {
            if size > 0
                && name
                    .split_once('[')?
                    .1
                    .strip_suffix(']')?
                    .parse::<usize>()
                    .ok()?
                    >= size
            {
                return None;
            }
            if window.fields.contains(&name) {
                return None;
            }
            window.families.insert(family, true);
            assignments.insert(end + 1);
            name
        } else {
            // A private temporary used only for appearance before suspension.
            single(positions(&w[body..start], &["int", &name, ";"]))?;
            for j in positions(&w[body..close], &[&name]).map(|j| body + j) {
                if j == end + 1
                    || w[j - 1] == "int"
                    || w[j + 1..].starts_with(&["=", "c_invalidDialogControlId", ";"])
                {
                    continue;
                }
                if j <= end
                    || w[end..j].contains(&"Wait")
                    || w[j - 1] != "("
                    || !matches!(
                        w[j - 2],
                        "DialogControlFadeTransparency" | "libNtve_gf_SetDialogItemStyle"
                    )
                {
                    return None;
                }
            }
            String::new()
        };
        window.shape.push(kind);
        window.fields.push(field);
    }
    if window.stops == 0 || window.stops & (1 << window.shape.len()) == 0 {
        return None;
    }
    for (family, all) in &mut window.families {
        let root = family.split('[').next()?;
        if matches!(root, "umsPhase97" | "umsWindow97") {
            return None;
        }
        let mut init = false;
        let mut declared = false;
        for i in positions(w, &[root]) {
            if assignments.contains(&i) {
                continue;
            }
            if !declared
                && w.get(i + 1) == Some(&";")
                && (w.get(i.checked_sub(1)?) == Some(&"int")
                    || w[i - 1] == "]" && w.get(p.pairs[i - 1].checked_sub(1)?) == Some(&"int"))
            {
                declared = true;
                continue;
            }
            let next = if family.ends_with("[i0]") {
                if w.get(i + 1) != Some(&"[") {
                    return None;
                }
                p.pairs[i + 1] + 1
            } else {
                i + 1
            };
            if w[next..].starts_with(&["=", "c_invalidDialogControlId", ";"]) && !init {
                if !matches!(
                    w[shapes::enter(p, i)? + 1],
                    "InitGlobals" | "umsSourceInitGlobals"
                ) {
                    return None;
                }
                init = true;
                continue;
            }
            if w[next..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
                *all = false;
                continue;
            }
            if i < 2 || w[i - 1] != "(" {
                return None;
            }
            let op = w[i - 2];
            if matches!(
                op,
                "DialogControlFadeTransparency"
                    | "DialogControlSetPosition"
                    | "DialogControlSetVisible"
                    | "libNtve_gf_SetDialogItemText"
                    | "libNtve_gf_SetDialogItemRenderPriority"
                    | "libNtve_gf_SetDialogItemStyle"
                    | "libNtve_gf_SetDialogItemDesaturationColor"
                    | "libNtve_gf_SetDialogItemDesaturated"
            ) {
                continue;
            }
            let field = w[i..next].concat();
            let site = window.fields.iter().position(|f| *f == field);
            if op == "DialogControlDestroy" {
                if site.is_some() && (i <= start || i >= destroy) {
                    return None;
                }
                continue;
            }
            let site = site?;
            let (callback, param) = borrower(p, live, op, &field)?;
            if window.borrowers.insert(callback, (param, site)).is_some() {
                return None;
            }
        }
        if !init || !declared {
            return None;
        }
    }
    window.families.values().any(|a| *a).then_some(window)
}

// Editor-generated asynchronous action: a single mailbox copy, a single
// caller, a private worker which only moves that same control.
fn borrower(
    p: &Program<'_>,
    live: &Program<'_>,
    op: &str,
    field: &str,
) -> Option<(String, String)> {
    let w = p.w;
    let (a, b) = p.body(op)?;
    let param = w[a + 2];
    let mail = w[b + 1];
    if w[a + 1] != "int"
        || !w[b + 2..].starts_with(&["=", param, ";"])
        || w[b..p.pairs[b]].contains(&"Wait")
    {
        return None;
    }
    let at = single(positions(w, &[op, "("]).filter(|&i| i == 0 || w[i - 1] != "void"))?;
    let arg = tokens(field).ok()?;
    if !w[at + 2..].starts_with(&arg) || w.get(at + 2 + arg.len()) != Some(&",") {
        return None;
    }
    single(positions(w, &[mail, "=", param, ";"]))?;
    let load = single(positions(w, &["int", param, "=", mail, ";"]))?;
    let root = shapes::enter(p, load)?;
    let close = p.pairs[p.pairs[root + 2] + 1];
    for i in positions(&w[load + 5..close], &[param]).map(|j| load + 5 + j) {
        if w[i - 2..i] != ["DialogControlSetPosition", "("] || w[i + 1] != "," {
            return None;
        }
    }
    let use_at = single(positions(live.w, &[param, "=", mail, ";"]))?;
    let name = live.w[shapes::enter(live, use_at)? + 1];
    name.starts_with("UMSW_Run")
        .then(|| (name.into(), param.into()))
}
