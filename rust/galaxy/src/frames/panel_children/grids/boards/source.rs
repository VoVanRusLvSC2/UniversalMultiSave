use super::super::super::variants::call_end;
use super::*;

pub(super) type Markers = Vec<(usize, String)>;
type Draw = (char, Option<(String, String)>);
pub(super) fn match_at(w: Words, i: usize, code: &str) -> Option<usize> {
    let needle = tokens(code).ok()?;
    w.get(i..)?.starts_with(&needle).then_some(i + needle.len())
}

pub(super) fn expressions(words: Words) -> Option<()> {
    for p in words.windows(2) {
        if p[1] == "("
            && identifier(p[0])
            && !matches!(
                bare(p[0]),
                "PlayerGroupAll"
                    | "PlayerGroupSingle"
                    | "PlayerGroupActive"
                    | "PlayerGroupCount"
                    | "PlayerGroupHasPlayer"
                    | "DialogControlLastCreated"
                    | "Color"
                    | "ColorWithAlpha"
                    | "PlayerName"
                    | "PlayerGetColorIndex"
                    | "StringExternal"
                    | "StringToText"
                    | "libNtve_gf_ConvertPlayerColorToColor"
                    | "IntToText"
                    | "FixedToText"
            )
        {
            return None;
        }
        if matches!(p, ["+", "+"] | ["-", "-"]) || matches!(p[0], ";" | "{" | "}") {
            return None;
        }
    }
    Some(())
}

// A block is a flat list of stock allocations, journalled setters and
// arithmetic assignments for offsets. Never replay that arithmetic.
pub(super) fn sequence(
    p: &Program<'_>,
    mut i: usize,
    end: usize,
    owner: &str,
    axis: &str,
    edits: &mut Markers,
) -> Option<Vec<Draw>> {
    let w = p.w;
    let mut draws: Vec<Draw> = vec![];
    let mut latest = false;
    while i < end {
        let op = bare(w[i]);
        let kind = match op {
            "libNtve_gf_CreateDialogItemImage" => Some(('I', 12)),
            "libNtve_gf_CreateDialogItemLabel" => Some(('L', 10)),
            _ => None,
        };
        if let Some((symbol, n)) = kind {
            let stop = call_end(p, i)?;
            sections::stock_args(p, i, n)?;
            if w.get(i + 2..i + 4)? != [owner, ","] {
                return None;
            }
            expressions(w.get(i + 4..stop)?)?;
            edits.push((
                stop + 1,
                format!("UMSW101_Add({owner},DialogControlLastCreated(),\"{symbol}\");"),
            ));
            draws.push((symbol, None));
            latest = true;
            i = stop + 1;
        } else if matches!(
            op,
            "libNtve_gf_SetDialogItemStyle"
                | "libNtve_gf_SetDialogItemColor"
                | "DialogControlSetVisible"
                | "DialogControlFadeTransparency"
                | "Fade"
        ) {
            if !latest
                || !w
                    .get(i + 1..)?
                    .starts_with(&["(", "DialogControlLastCreated", "(", ")", ","])
            {
                return None;
            }
            let stop = call_end(p, i)?;
            expressions(w.get(i + 6..stop)?)?;
            i = stop + 1;
        } else if identifier(w[i])
            && w.get(i + 1) == Some(&"[")
            && w.get(i + 3..i + 9)? == ["]", "=", "DialogControlLastCreated", "(", ")", ";"]
        {
            if !latest || draws.last()?.1.is_some() {
                return None;
            }
            draws.last_mut()?.1 = Some((format!("{}[i0]", w[i]), w[i + 2].into()));
            i += 9;
        } else {
            if !identifier(w[i]) || w[i] == axis || w[i] == owner {
                return None;
            }
            let eq = if *w.get(i + 1)? == "[" { i + 4 } else { i + 1 };
            let stop = i + w.get(i..end)?.iter().position(|&s| s == ";")?;
            if *w.get(eq)? != "="
                || eq + 1 >= stop
                || w.get(i..stop)?.iter().any(|t| {
                    *t == owner
                        || matches!(
                            *t,
                            "DialogLastCreated"
                                | "DialogControlLastCreated"
                                | "{"
                                | "}"
                                | "?"
                                | ","
                        )
                        || t.starts_with("UMSW")
                        || t.starts_with("UMSF")
                })
            {
                return None;
            }
            let plain = &w[eq + 1..stop];
            if plain.windows(2).any(|p| p[1] == "(" && identifier(p[0])) || plain.contains(&"=") {
                return None;
            }
            expressions(plain)?;
            latest = false;
            i = stop + 1;
        }
    }
    (i == end).then_some(draws)
}

fn inspect(
    p: &Program<'_>,
    start: usize,
    owner: &str,
    guard: Words,
    edits: &mut Markers,
) -> Option<(String, usize, Layout)> {
    let w = p.w;
    let create = p.pairs.get(start.checked_sub(2)?)?.checked_sub(1)?;
    if bare(*w.get(create)?) != "DialogCreate" || call_end(p, create)? + 1 != start {
        return None;
    }
    expressions(w.get(create + 2..start - 2)?)?;
    if !w[..create].ends_with(guard) {
        return None;
    }
    let alias = *w.get(start + 6)?;
    if !identifier(alias) {
        return None;
    }
    let slot = w.get(start + 8)?.parse::<usize>().ok()?;
    let open = match_at(
        w,
        start + 6,
        &format!("{alias}[{slot}]=DialogLastCreated();"),
    )?;
    let first = match_at(w, open, &format!("DialogSetImageVisible({owner},false);"))?;
    let f = shapes::enter(p, start)?;
    let end = p.pairs[p.pairs[f + 2] + 1];
    let begin = first + w.get(first..end)?.iter().position(|&s| s == "while")?;
    let init = begin.checked_sub(11)?;
    let group = w[init];
    let x = w[init + 6];
    if !identifier(x) || !identifier(group) || x == group {
        return None;
    }
    let top=match_at(w,init,&format!("{group}=PlayerGroupActive();{x}=-1;while(true){{{x}=PlayerGroupNextPlayer({group},{x});if({x}<0){{break;}}"))?;
    let last = p.pairs[begin + 4];
    if w.get(last + 1..end)? != ["return", "true", ";"] {
        return None;
    }
    let prefix = sequence(p, first, init, owner, x, edits)?;
    edits.push((top, format!("UMSW101_Row({owner},{x});")));
    let rows = if w.get(top) == Some(&"if") {
        if w.get(top + 1) != Some(&"(") {
            return None;
        }
        let a = p.pairs[top + 1] + 1;
        expressions(w.get(top + 2..a - 1)?)?;
        let b = p.pairs[a];
        if w.get(a) != Some(&"{")
            || w.get(b + 1..b + 3)? != ["else", "{"]
            || p.pairs[b + 2] + 1 != last
        {
            return None;
        }
        let left = sequence(p, a + 1, b, owner, x, edits)?;
        let right = sequence(p, b + 3, last - 1, owner, x, edits)?;
        if left != right {
            return None;
        }
        left
    } else {
        sequence(p, top, last, owner, x, edits)?
    };
    if prefix.is_empty() || rows.is_empty() {
        return None;
    }
    let mut layout = Layout {
        prefix: prefix.iter().map(|d| d.0).collect(),
        row: rows.iter().map(|d| d.0).collect(),
        fixed: BTreeMap::new(),
        indexed: BTreeMap::new(),
    };
    for (site, (_, value)) in prefix.into_iter().enumerate() {
        if let Some((field, index)) = value {
            if layout
                .fixed
                .insert((field, index.parse().ok()?), site)
                .is_some()
            {
                return None;
            }
        }
    }
    for (site, (_, value)) in rows.into_iter().enumerate() {
        if let Some((field, index)) = value {
            if index != x
                || layout.fixed.keys().any(|(f, _)| *f == field)
                || layout.indexed.insert(field, site).is_some()
            {
                return None;
            }
        }
    }
    if layout.indexed.is_empty() {
        return None;
    }
    edits.push((
        start + 6,
        format!(
            "UMSW101_Start({owner},{alias}[{slot}],\"{}\");",
            layout.mode()
        ),
    ));
    edits.push((last + 1, format!("UMSW101_End({owner});")));
    Some((format!("{alias}[i0]"), slot, layout))
}

// A stale handle from the previous table cannot affect an event, be read
// as an integer, or become the parent of another control.
pub(super) fn access(
    p: &Program<'_>,
    b: &Board,
    sites: &[(usize, usize)],
    guard_len: usize,
    borrowed: &Callbacks,
) -> Option<()> {
    let w = p.w;
    let in_factory = |i: usize| sites.iter().any(|&(first, last)| first <= i && i < last);
    for f in b.fields().chain(std::iter::once(b.alias.as_str())) {
        let nested = f.ends_with("[i1]");
        let root = f.split('[').next()?;
        let alias = f == b.alias;
        let owner = f == b.owner;
        let mut init = false;
        let mut declared = false;
        for i in positions(w, &[root]) {
            if !declared
                && w.get(i + 1) == Some(&";")
                && (owner && w.get(i.checked_sub(1)?) == Some(&"int")
                    || !owner
                        && w.get(i.checked_sub(if nested { 7 } else { 4 })?) == Some(&"int")
                        && w[i - 3] == "["
                        && w[i - 1] == "]")
            {
                declared = true;
                continue;
            }
            let end = if owner {
                i + 1
            } else {
                if w.get(i + 1) != Some(&"[") {
                    return None;
                }
                let first = p.pairs[i + 1] + 1;
                if nested {
                    if w.get(first) != Some(&"[") {
                        return None;
                    }
                    p.pairs[first] + 1
                } else {
                    first
                }
            };
            let sentinel = if owner || alias {
                "c_invalidDialogId"
            } else {
                "c_invalidDialogControlId"
            };
            if !init
                && w.get(end..end + 3) == Some(&["=", sentinel, ";"])
                && matches!(
                    w[shapes::enter(p, i)? + 1],
                    "InitGlobals" | "umsSourceInitGlobals"
                )
            {
                init = true;
                continue;
            }
            if owner {
                if sites.iter().any(|&(first, _)| first == i) {
                    continue;
                }
                if b.panel.is_some()
                    && w.get(end) == Some(&",")
                    && (w[..i].ends_with(&["DialogSetSize", "("])
                        || in_factory(i) && w[..i].ends_with(&["DialogControlCreate", "("]))
                {
                    continue;
                }
                if in_factory(i)
                    && w.get(i.checked_sub(1)?) == Some(&"(")
                    && w.get(end) == Some(&",")
                    && matches!(
                        w[i.checked_sub(2)?],
                        "DialogSetImageVisible"
                            | "libNtve_gf_CreateDialogItemImage"
                            | "libNtve_gf_CreateDialogItemLabel"
                    )
                {
                    continue;
                }
                // A destroy outside a proven replacement would invalidate
                // the menu alias even though no new window was published.
                if sites.iter().any(|&(first, _)| {
                    let create = p.pairs[first - 2] - 1;
                    (create - guard_len..create).contains(&i)
                }) {
                    continue;
                }
                return None;
            }
            if in_factory(i) {
                if b.panel.is_some()
                    && !alias
                    && w.get(end) == Some(&",")
                    && (w[..i].ends_with(&["DialogControlCreateInPanelFromTemplate", "("])
                        || w[..i].ends_with(&[","])
                            && w[..i]
                                .iter()
                                .rev()
                                .take_while(|&&s| s != ";")
                                .any(|&s| s == "DialogControlSetPositionRelative"))
                {
                    continue;
                }
                if w.get(end..end + 5)?
                    != [
                        "=",
                        if alias {
                            "DialogLastCreated"
                        } else {
                            "DialogControlLastCreated"
                        },
                        "(",
                        ")",
                        ";",
                    ]
                {
                    return None;
                }
                continue;
            }
            if alias {
                if *w.get(end)? == "=" {
                    if end != i + 4
                        || w[i + 2].parse::<usize>().ok()? == b.slot
                        || w.get(end..end + 5)? != ["=", "DialogLastCreated", "(", ")", ";"]
                    {
                        return None;
                    }
                } else {
                    let prev = w.get(i.checked_sub(1)?)?;
                    let allowed = match *w.get(end)? {
                        "," => {
                            // Another menu slot can be the parent of its
                            // own artwork. A variable index could target
                            // our board and invalidate its draw sequence.
                            *prev == "("
                                && match w[i.checked_sub(2)?] {
                                    "DialogSetVisible" | "DialogSetImageVisible" => true,
                                    "libNtve_gf_CreateDialogItemImage"
                                    | "libNtve_gf_CreateDialogItemLabel" => {
                                        end == i + 4 && w[i + 2].parse::<usize>().ok()? != b.slot
                                    }
                                    _ => false,
                                }
                        }
                        "!=" => w.get(end + 1) == Some(&"c_invalidDialogId"),
                        ")" => {
                            *prev == "=="
                                && w[..i].ends_with(&[
                                    "DialogControlGetDialog",
                                    "(",
                                    "EventDialogControl",
                                    "(",
                                    ")",
                                    ")",
                                    "==",
                                ])
                        }
                        _ => false,
                    };
                    if !allowed {
                        return None;
                    }
                }
                continue;
            }
            if b.panel.is_some()
                && w.get(i.checked_sub(1)?) == Some(&"(")
                && w.get(end) == Some(&",")
            {
                let op = w[i.checked_sub(2)?];
                if op == "libNtve_gf_DialogItemImage" {
                    continue;
                }
                if matches!(
                    op,
                    "libNtve_gf_SetDialogItemImage" | "libNtve_gf_SetDialogItemTooltip"
                ) || borrowed.contains(&(f.into(), format!("auto_{op}_TriggerFunc")))
                {
                    call_end(p, i - 2)?;
                    continue;
                }
            }
            if w.get(i.checked_sub(1)?) != Some(&"(")
                || w.get(end) != Some(&",")
                || !matches!(
                    w[i - 2],
                    "DialogControlSetPosition"
                        | "DialogControlSetVisible"
                        | "libNtve_gf_SetDialogItemText"
                        | "libNtve_gf_SetDialogItemColor"
                )
            {
                return None;
            }
            call_end(p, i - 2)?;
        }
        if !declared || !init {
            return None;
        }
    }
    Some(())
}

pub(super) fn analyze(
    p: &Program<'_>,
    owner: &str,
    raw: bool,
    aliases: &Slots,
    controls: &Slots,
) -> Option<(Board, Markers)> {
    let mut edits = vec![];
    let mut layouts = BTreeMap::new();
    let mut sites = vec![];
    let mut mirror = None;
    let mut columns = BTreeSet::new();
    let retire = if raw {
        "DialogDestroy"
    } else {
        "UMSL47_HideDialog"
    };
    let pattern = format!("if(({owner}!=c_invalidDialogId)){{{retire}({owner});}}");
    let guard = tokens(&pattern).ok()?;
    for start in positions(p.w, &[owner, "=", "DialogLastCreated", "(", ")", ";"]) {
        let (alias, slot, layout) = inspect(p, start, owner, &guard, &mut edits)?;
        if slot >= *aliases.get(&alias)?
            || mirror.as_ref().is_some_and(|v| v != &(alias.clone(), slot))
        {
            return None;
        }
        mirror = Some((alias, slot));
        columns.extend(layout.fields().map(str::to_string));
        let end = edits.last()?.0;
        sites.push((start, end));
        if layouts
            .insert(layout.mode(), layout.clone())
            .is_some_and(|old| old != layout)
        {
            return None;
        }
    }
    let (alias, slot) = mirror?;
    let width = *controls.get(columns.first()?)?;
    if !(2..=17).contains(&width)
        || columns.iter().any(|f| controls.get(f) != Some(&width))
        || layouts.values().any(|l| {
            l.fixed.keys().any(|(_, i)| *i >= width)
                || l.prefix.len() + l.row.len() * (width - 1) > 24
        })
    {
        return None;
    }
    let b = Board {
        panel: None,
        owner: owner.into(),
        alias,
        slot,
        width,
        layouts,
        columns,
    };
    if raw {
        access(p, &b, &sites, guard.len(), &BTreeSet::new())?;
    }
    Some((b, edits))
}
