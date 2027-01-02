//! Build a finite set of layouts from stock constructor statements.
//! Neither helper predicates nor profile reads are executed on restore.
use super::super::variants::{call_end, slot};
use super::*;

type Cell = (String, usize);
type Item = (char, Option<Cell>);
type Row = Vec<Item>;
#[derive(Default)]
pub(super) struct Evidence {
    pub worker: Vec<WorkerEdit>,
    pub cursor: Option<usize>,
    pub choice: Option<Choice>,
    pub edits: Vec<(usize, String)>,
    pub renames: Vec<(usize, &'static str)>,
    pub shapes: BTreeMap<String, String>,
    pub helpers: BTreeSet<String>,
    pub patterns: Vec<String>,
    pub listeners: BTreeSet<(String, String, usize)>,
}

pub(super) fn enter(p: &Program<'_>, pos: usize) -> Option<usize> {
    (0..pos).rev().find(|&i| {
        matches!(p.w[i], "void" | "bool")
            && p.w.get(i + 2) == Some(&"(")
            && p.w.get(p.pairs[i + 2] + 1) == Some(&"{")
            && p.pairs[p.pairs[i + 2] + 1] > pos
    })
}

// The editor may use EventPlayer() for the owner and a local copy for
// its controls. Accept one unconditional capture of a declared local.
pub fn event_seat<'a>(body: &[&'a str]) -> Option<&'a str> {
    let assign = single(positions(body, &["=", "EventPlayer", "(", ")", ";"]))?;
    let var = body[assign.checked_sub(1)?];
    single(positions(&body[..assign], &["int", var, ";"]))?;
    if body[..assign]
        .iter()
        .any(|t| matches!(*t, "{" | "}" | "if" | "while" | "for" | "Wait"))
        || body[assign + 5..]
            .windows(2)
            .any(|p| p[0] == var && matches!(p[1], "=" | "+" | "-" | "*" | "/" | "%"))
    {
        return None;
    }
    Some(var)
}

// On the worker's entry path, prove the same local was passed through
// its entry argument. A resumed frame has different sources for both
// values and must never execute this constructor.
fn worker_seat<'a>(p: &Program<'a>, scope: usize, owner: usize) -> Option<&'a str> {
    let w = p.w;
    let worker = w[scope + 1];
    let number = worker.strip_prefix("UMSW_Run")?.parse::<usize>().ok()?;
    let entry = single(
        positions(w, &[worker, "(", ")", ";"])
            .filter(|&i| i > 0 && !matches!(w[i - 1], "bool" | "void")),
    )?;
    let caller = enter(p, entry)?;
    let prefix = w.get(p.pairs[caller + 2] + 2..entry)?;
    let axis = event_seat(prefix)?;
    let save = single(positions(prefix, &["=", axis, ";"]))?;
    let parameter = prefix[save.checked_sub(1)?];
    let stem = format!("uwEntry{number}");
    if parameter != stem && !parameter.starts_with(&format!("{stem}_")) {
        return None;
    }
    let start = p.pairs[scope + 2] + 2;
    let init = w.get(start..owner)?;
    let load = single(positions(init, &[axis, "=", parameter, ";"]))?;
    let event = single(positions(
        init,
        &["uwEventPlayer", "=", "EventPlayer", "(", ")", ";"],
    ))?;
    let guard = single(positions(init, &["if", "(", "uwPc", "==", "0", ")", "{"]))?;
    if load >= event
        || event >= guard
        || p.pairs[start + guard + 6] <= owner
        || init[load + 4..]
            .windows(2)
            .any(|s| s[0] == axis && s[1] == "=")
        || init[event + 6..]
            .windows(2)
            .any(|s| s == ["uwEventPlayer", "="])
    {
        return None;
    }
    Some(axis)
}

fn kind(p: &Program<'_>, i: usize, owner: &str) -> Option<char> {
    let w = p.w;
    let end = call_end(p, i)?;
    let args = &w[i + 2..end - 1];
    let direct = owner == "DialogLastCreated";
    let offset = if direct { 3 } else { 1 };
    if args.first() != Some(&owner)
        || args.get(offset) != Some(&",")
        || (direct && args.get(1..3)? != ["(", ")"])
    {
        return None;
    }
    match bare(w[i]) {
        "libNtve_gf_CreateDialogItemImage" => Some('I'),
        "libNtve_gf_CreateDialogItemButton" => Some('B'),
        "libNtve_gf_CreateDialogItemLabel" if args.windows(3).any(|s| s == [",", "false", ","]) => {
            Some('L')
        }
        "DialogControlCreate" if args.get(offset + 1..)? == ["c_triggerControlTypeUnitModel"] => {
            Some('M')
        }
        _ => None,
    }
}

fn constructor(s: &str) -> bool {
    let f = bare(s);
    f.starts_with("libNtve_gf_CreateDialogItem") || f.starts_with("DialogControlCreate")
}

fn observe(e: &mut Evidence, p: &Program<'_>, at: usize, owner: &str) -> Option<char> {
    let k = kind(p, at, owner)?;
    let end = call_end(p, at)?;
    let target = if owner == "DialogLastCreated" {
        "DialogLastCreated()"
    } else {
        owner
    };
    e.edits.push((
        end,
        format!(r#"UMSW77_Add({target},DialogControlLastCreated(),"{k}");"#),
    ));
    Some(k)
}

fn helper(p: &Program<'_>, name: &str, e: &mut Evidence) -> Option<Vec<Row>> {
    let (a, b) = p.body(name)?;
    let w = p.w;
    let parent = w[p.pairs[a] - 1];
    if w[p.pairs[a] - 2] != "int" {
        return None;
    }
    let mut group = vec![];
    let mut rows = vec![vec![]];
    let mut depth = 0;
    let mut trace = format!("{name}:");
    for i in b + 1..p.pairs[b] {
        let token = bare(w[i]);
        match token {
            "if" => {
                if depth > 0 {
                    return None;
                }
            }
            "{" => {
                depth += 1;
                if depth > 1 {
                    return None;
                }
                trace.push('{');
            }
            "}" => {
                if depth != 1 {
                    return None;
                }
                depth -= 1;
                trace.push('}');
                if !group.is_empty() {
                    let mut extra = rows.clone();
                    for row in &mut extra {
                        row.extend(group.iter().cloned());
                    }
                    rows.extend(extra);
                    group.clear();
                    if rows.len() > 64 {
                        return None;
                    }
                }
            }
            "else"
                if rows.iter().all(Vec::is_empty)
                    && w.get(i + 1) == Some(&"{")
                    && !w[i + 2..p.pairs[i + 1]].iter().any(|t| constructor(t)) => {}
            "else" | "while" | "for" | "Wait" | "return" | "DialogCreate" | "DialogDestroy" => {
                return None
            }
            f if constructor(f) => {
                let k = observe(e, p, i, parent)?;
                if !matches!(k, 'I' | 'L') {
                    return None;
                }
                trace.push(k);
                if depth > 0 {
                    group.push((k, None));
                } else {
                    for row in &mut rows {
                        row.push((k, None));
                    }
                }
            }
            f if f.starts_with("DialogControl") && f != "DialogControlLastCreated" => return None,
            f if f.starts_with("libNtve_gf_SetDialogItem")
                && f != "libNtve_gf_SetDialogItemStyle" =>
            {
                return None
            }
            _ => {}
        }
        if w[i] == parent && !(i >= 2 && constructor(w[i - 2]) && w[i - 1] == "(") {
            return None;
        }
    }
    if rows.iter().any(|r| r.is_empty()) {
        return None;
    }
    e.patterns.push(trace);
    rows.push(vec![]); // the caller can skip the helper
    rows.sort();
    rows.dedup();
    Some(rows)
}

fn constant(w: Words, name: &str) -> Option<usize> {
    let at = single(positions(w, &["const", "int", name, "="]))?;
    if *w.get(at + 5)? != ";" {
        return None;
    }
    w[at + 4].parse().ok()
}

// Editor count-up loop. Check the direction, inclusive bound, initial
// value and step before expanding any repeated child publications.
pub(super) fn range<'a>(
    p: &Program<'a>,
    start: usize,
    i: usize,
) -> Option<(&'a str, usize, usize)> {
    let w = p.w;
    let var = w[i.checked_sub(4)?];
    let end = *p.pairs.get(i + 1)?;
    let step = w[end.checked_sub(1)?];
    let upper = *w.get(i + 11)?;
    let expected = tokens("for(;((s>=0&&v<=u)||(s<0&&v>=u));v+=s)").ok()?;
    let actual = w.get(i..=end)?;
    let first = w[i - 2].parse::<usize>().ok()?;
    if w[i - 3] != "="
        || w[i - 1] != ";"
        || expected.len() != actual.len()
        || !expected.iter().zip(actual).all(|(&x, &y)| {
            y == match x {
                "v" => var,
                "u" => upper,
                "s" => step,
                _ => x,
            }
        })
    {
        return None;
    }
    let scope = &w[start..i];
    let n = constant(scope, upper)?.checked_add(1)?;
    if constant(scope, step)? != 1 || n > 24 || first >= n {
        return None;
    }
    Some((var, first, n))
}

fn trips<'a>(p: &Program<'a>, start: usize, i: usize) -> Option<(&'a str, usize)> {
    let (var, first, end) = range(p, start, i)?;
    (first == 0).then_some((var, end))
}

fn column(w: Words, var: Option<&str>) -> Option<(usize, bool)> {
    match w {
        ["(", offset, "+", name, ")"] if Some(*name) == var => Some((offset.parse().ok()?, true)),
        [name] if Some(*name) == var => Some((0, true)),
        [literal] => Some((literal.parse().ok()?, false)),
        _ => None,
    }
}

fn render(e: &mut Evidence, c: &Cells, row: &Row) -> Option<()> {
    if row.is_empty() || row.len() > 24 {
        return None;
    }
    let mut mapped = vec![b'-'; c.values().map(|(_, n)| *n).sum()];
    let mut shape = String::new();
    for (i, (kind, cell)) in row.iter().enumerate() {
        shape.push(*kind);
        if let Some((name, index)) = cell {
            let (expected, n) = c.get(name)?;
            if expected != kind || index >= n {
                return None;
            }
            let offset = c.range(..name.clone()).map(|(_, (_, n))| *n).sum::<usize>();
            let dst = mapped.get_mut(offset + index)?;
            if *dst != b'-' {
                return None;
            }
            *dst = b'A' + i as u8;
        }
    }
    let mapping = String::from_utf8(mapped).ok()?;
    if e.shapes
        .insert(shape, mapping.clone())
        .is_some_and(|s| s != mapping)
    {
        return None;
    }
    (e.shapes.len() <= 256).then_some(())
}

fn layouts(
    prefix: Row,
    repeat: Row,
    count: usize,
    optional: &[Row],
    cells: &Cells,
    e: &mut Evidence,
) -> Option<()> {
    let mut rows = vec![prefix];
    for n in 0..count {
        let mut next = vec![];
        for mut r in rows {
            for (kind, binding) in &repeat {
                let b = match binding {
                    Some((name, offset)) => Some((name.clone(), offset.checked_add(n)?)),
                    None => None,
                };
                r.push((*kind, b));
            }
            for extra in optional {
                if next.len() > 256 || r.len() + extra.len() > 24 {
                    return None;
                }
                let mut complete = r.clone();
                complete.extend(extra.iter().cloned());
                next.push(complete);
            }
        }
        rows = next;
    }
    for r in rows {
        render(e, cells, &r)?;
    }
    Some(())
}
fn allowed(s: &str) -> bool {
    matches!(
        bare(s),
        "DialogLastCreated"
            | "DialogControlLastCreated"
            | "StringExternal"
            | "StringToText"
            | "Color"
            | "ColorWithAlpha"
            | "PlayerGroupAll"
            | "PlayerGroupSingle"
            | "PlayerGetColorIndex"
            | "libNtve_gf_ConvertPlayerColorToColor"
            | "DialogControlSetEnabled"
            | "DialogControlSetPosition"
            | "DialogControlSetSize"
            | "DialogControlFadeTransparency"
            | "Fade"
            | "libNtve_gf_SetDialogItemStyle"
            | "libNtve_gf_SetDialogItemColor"
            | "libNtve_gf_SetDialogItemTooltip"
            | "libNtve_gf_SetDialogItemCamera"
            | "libNtve_gf_SetDialogItemTeamColor"
            | "libNtve_gf_SetDialogItemUnitLink"
            | "libNtve_gf_SetDialogItemRotation"
            | "libNtve_gf_SetDialogItemRenderPriority"
            | "if"
            | "for"
    )
}
struct Scan<'a> {
    base: &'a str,
    member: &'a str,
    cells: &'a Cells,
    raw: bool,
    helpers: BTreeMap<String, Vec<Row>>,
    writes: BTreeSet<usize>,
}
impl Scan<'_> {
    fn builder(&mut self, p: &Program<'_>, e: &mut Evidence, i: usize, j: usize) -> Option<()> {
        let w = p.w;
        let scope = enter(p, i)?;
        let event = w.get(i + 2..j.checked_sub(3)?)? == ["EventPlayer", "(", ")"];
        if (!event && j != i + 6)
            || i < 3
            || w[i - 1] != ";"
            || !(scope..i - 2).any(|k| bare(w[k]) == "DialogCreate" && p.pairs[k + 1] == i - 2)
        {
            return None;
        }
        let axis = if event {
            event_seat(w.get(p.pairs[scope + 2] + 2..i)?)?
        } else if !self.raw && w[i + 2] == "uwEventPlayer" {
            worker_seat(p, scope, i).unwrap_or(w[i + 2])
        } else {
            w[i + 2]
        };
        e.edits
            .push((j + 4, "UMSW77_Open(DialogLastCreated());".into()));
        let mut trace = String::from("build:");
        if event || axis != w[i + 2] {
            trace.push_str(&format!("@{axis}:"));
        }
        let mut start = vec![];
        let mut body = vec![];
        let mut count = 0;
        let mut cursor = None;
        let mut extras = vec![vec![]];
        let mut model = None;
        let mut helper_name = None;
        let mut last = None;
        let mut loop_end = 0;
        let mut end = None;
        for at in j + 5..p.pairs[p.pairs[scope + 2] + 1] {
            let f = bare(w[at]);
            if f == "libNtve_gf_SetDialogItemRenderPriority"
                && (!matches!(w.get(at+1..at+13)?,["(","DialogControlLastCreated","(",")",",",n,",","PlayerGroupAll","(",")",")",";"] if n.parse::<u32>().is_ok())
                    || last.is_none())
            {
                return None;
            }
            if f == "DialogSetVisible" {
                let target = if w.get(at + 2..at + 6)? == ["DialogLastCreated", "(", ")", ","] {
                    "DialogLastCreated()".to_owned()
                } else {
                    let (name, b) = slot(p, at + 2, self.base)?;
                    if name != self.member || w[at + 4] != axis || b != at + 8 {
                        return None;
                    }
                    w[at + 2..b].concat()
                };
                end = Some((call_end(p, at)?, target));
                break;
            }
            if self.raw && f == "for" {
                if cursor.is_some() {
                    return None;
                }
                let (v, n) = trips(p, scope, at)?;
                cursor = Some(v);
                count = n;
                let b = p.pairs[at + 1] + 1;
                if w[b] != "{" {
                    return None;
                }
                loop_end = p.pairs[b];
            }
            if constructor(f) && w[at + 1] == "(" {
                if helper_name.is_some() || self.raw && cursor.is_some() && at >= loop_end {
                    return None;
                }
                let k = observe(e, p, at, "DialogLastCreated")?;
                if k == 'M' {
                    if model.is_some() {
                        return None;
                    }
                    model = Some(0);
                }
                trace.push(k);
                let r = if cursor.is_some() {
                    &mut body
                } else {
                    &mut start
                };
                r.push((k, None));
                last = Some(k);
            } else if w[at + 1] == "(" && identifier(w[at]) && !allowed(f) {
                let (_, b) = p.body(w[at])?;
                let a = p.pairs[at + 1];
                if w.get(a.checked_sub(3)?..a)? == ["DialogLastCreated", "(", ")"] {
                    if helper_name.is_some() || self.raw && (cursor.is_none() || at > loop_end) {
                        return None;
                    }
                    if !self.helpers.contains_key(f) {
                        self.helpers.insert(f.into(), helper(p, f, e)?);
                        e.helpers.insert(f.into());
                    }
                    helper_name = Some(f);
                    extras = self.helpers.get(f)?.clone();
                    trace.push_str(f);
                } else {
                    // Predicate calls may read profile data but cannot create
                    // controls, suspend the worker or change the last dialog.
                    if w.get(b + 1..p.pairs[b])?
                        .iter()
                        .any(|s| s.contains("Dialog") || matches!(*s, "Wait" | "TriggerExecute"))
                    {
                        return None;
                    }
                }
            }
            if matches!(
                f,
                "libNtve_gf_SetDialogItemCamera" | "libNtve_gf_SetDialogItemUnitLink"
            ) {
                if last != Some('M')
                    || w.get(at + 2..at + 5)? != ["DialogControlLastCreated", "(", ")"]
                {
                    return None;
                }
                *model.as_mut()? |= if f.ends_with("Camera") { 1 } else { 2 };
            }
            if self.raw
                && (matches!(
                    f,
                    "while" | "switch" | "break" | "continue" | "return" | "else"
                ) || cursor == Some(w[at]) && w[at + 1] == "="
                    || w[at] == axis && w[at + 1] == "=")
            {
                return None;
            }
            if let Some((name, b)) = slot(p, at, self.base) {
                if w.get(b) != Some(&"[") {
                    continue;
                }
                let path = format!("{}[i0].{name}[i1]", self.base);
                if !self.cells.contains_key(&path) || at + 6 != b || w[at + 2] != axis {
                    return None;
                }
                let after = p.pairs[b] + 1;
                if w.get(after..after + 5)? != ["=", "DialogControlLastCreated", "(", ")", ";"] {
                    return None;
                }
                let sub = &w[b + 1..after - 1];
                trace.push_str(&format!("{path}[{}]", sub.concat()));
                if self.raw {
                    let (n, dynamic) = column(sub, cursor)?;
                    if dynamic != cursor.is_some() {
                        return None;
                    }
                    let r = if dynamic { &mut body } else { &mut start };
                    let (k, cell) = r.last_mut()?;
                    if Some(*k) != last || cell.replace((path, n)).is_some() {
                        return None;
                    }
                }
                self.writes.insert(at);
            }
        }
        let (after, target) = end?;
        if model.is_some_and(|bits| bits != 3) {
            return None;
        }
        e.edits.push((after, format!("UMSW77_Close({target});")));
        e.patterns.push(trace);
        if self.raw {
            layouts(start, body, count, &extras, self.cells, e)?;
        }
        Some(())
    }
}

pub(super) fn analyze(p: &Program<'_>, window: &str, cells: &Cells, raw: bool) -> Option<Evidence> {
    let w = p.w;
    let (base, member) = window.split_once("[i0].")?;
    let mut scan = Scan {
        base,
        member,
        cells,
        raw,
        helpers: BTreeMap::new(),
        writes: BTreeSet::new(),
    };
    let mut e = Evidence::default();
    let mut pending = BTreeSet::new();
    let mut roots = 0;
    for i in 2..w.len() {
        let Some((name, j)) = slot(p, i, base) else {
            continue;
        };
        let tail = &w[j..];
        if name == member {
            if tail.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
                scan.builder(p, &mut e, i, j)?;
                roots += 1;
            } else if raw
                && !(tail.starts_with(&["=", "c_invalidDialogId", ";"])
                    || matches!(tail, ["==" | "!=", "c_invalidDialogId", ..])
                    || (w[i - 1] == "("
                        && matches!(w[i - 2], "DialogDestroy" | "DialogSetVisible")))
            {
                return None;
            }
            continue;
        }
        let path = format!("{base}[i0].{name}[i1]");
        let Some(&(k, n)) = cells.get(&path) else {
            continue;
        };
        if w[j] != "[" {
            return None;
        }
        let end = p.pairs[j];
        if w.get(end + 1..end + 6) == Some(&["=", "DialogControlLastCreated", "(", ")", ";"][..]) {
            pending.insert(i);
            continue;
        }
        if !raw || w[end + 1..].starts_with(&["=", "c_invalidDialogControlId", ";"]) {
            continue;
        }
        if w.get(i + 2..j - 3)? != ["EventPlayer", "(", ")"] || end != j + 2 {
            return None;
        }
        let cell: usize = w[j + 1].parse().ok()?;
        if cell >= n {
            return None;
        }
        if i >= 4 && w[i - 4..i] == ["EventDialogControl", "(", ")", "=="] && k == 'B' {
            let callback = w[enter(p, i)? + 1];
            let literal = format!("\"{callback}\"");
            let pos = single(positions(
                w,
                &["=", "TriggerCreate", "(", &literal, ")", ";"],
            ))?;
            let trigger = w[pos.checked_sub(1)?];
            p.listener(trigger, callback)?;
            e.listeners.insert((trigger.into(), callback.into(), cell));
        } else if w[i - 1] != "("
            || !matches!(
                (k, w[i - 2]),
                ('B', "DialogControlSetEnabled") | ('I', "libNtve_gf_SetDialogItemImage")
            )
        {
            return None;
        }
    }
    if roots < 2 || pending != scan.writes || raw && (e.listeners.is_empty() || e.shapes.len() < 2)
    {
        return None;
    }
    e.patterns.sort();
    Some(e)
}
