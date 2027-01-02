//! A menu may replace individual buttons with labels, clear references,
//! or leave cells pointing into older windows. Observe the actual branch.
//! The tag names a destination, independently of control type and ordinal.
use super::super::variants::call_end;
use super::{shapes::Evidence, *};
pub(super) const TAGS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

fn destination(
    p: &Program<'_>,
    at: usize,
    kind: char,
    cells: &mut Cells,
) -> Option<Option<String>> {
    let w = p.w;
    let mut i = at;
    if kind == 'G' {
        for setter in [
            "DialogControlSetSize",
            "DialogControlSetPosition",
            "libNtve_gf_SetDialogItemMinimumValue",
            "libNtve_gf_SetDialogItemMaximumValue",
            "libNtve_gf_SetDialogItemCurrentValue",
        ] {
            if bare(*w.get(i)?) != setter
                || w.get(i + 1..i + 6)? != ["(", "DialogControlLastCreated", "(", ")", ","]
            {
                return None;
            }
            i = call_end(p, i)? + 1;
        }
    }
    let array = w.get(i + 1) == Some(&"[");
    let end = if array { p.pairs[i + 1] + 1 } else { i + 1 };
    if !w
        .get(end..)?
        .starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
    {
        return (kind != 'G').then_some(None);
    }
    let name = w[i];
    if !identifier(name) {
        return None;
    }
    let (path, index, width) = if array {
        if end != i + 4 {
            return None;
        }
        let idx = w[i + 2].parse::<usize>().ok()?;
        let decl = single(
            positions(w, &["]", name, ";"]).filter(|&j| j >= 3 && w[j - 3..j - 1] == ["int", "["]),
        )?;
        (
            format!("{name}[i0]"),
            idx,
            w[decl - 1].parse::<usize>().ok()?,
        )
    } else {
        single(positions(w, &["int", name, ";"]))?;
        (name.to_owned(), 0, 1)
    };
    if index >= width || width > 48 {
        return None;
    }
    let entry = cells.entry(path).or_insert((kind, width));
    entry.0 = entry.0.min(kind);
    Some(Some(w[i..end].concat()))
}

pub(super) fn fields(cells: &Cells) -> impl Iterator<Item = (String, char)> + '_ {
    cells
        .iter()
        .flat_map(|(name, (_, n))| (0..*n).map(move |i| name.replace("[i0]", &format!("[{i}]"))))
        .zip(TAGS.iter().map(|&s| s as char))
}

// A released builder may leave its original fallback definition in the
// linked script. Only ignore a private, unreferenced generated function
// with the key of the actual dialog it publishes. Preserve token offsets.
fn unused(p: &Program<'_>) -> BTreeSet<usize> {
    let w = p.w;
    let mut skipped = BTreeSet::new();
    for (i, &name) in w.iter().enumerate() {
        if !name.starts_with("UMSX_UIA")
            || i == 0
            || w[i - 1] != "void"
            || !w[i + 1..].starts_with(&["(", ")", "{"])
            || w.iter()
                .filter(|&&s| s == name || s.trim_matches('"') == name)
                .count()
                != 1
        {
            continue;
        }
        let body = i + 4..p.pairs[i + 3];
        if body.clone().any(|j| {
            w[j + 1..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
                && name == format!("UMSX_UI{}", crate::keys::binding_key(w[j], "Dialog"))
        }) {
            skipped.extend(body);
        }
    }
    skipped
}
fn uses(
    p: &Program<'_>,
    path: &str,
    sites: &BTreeSet<usize>,
    raw: bool,
    skipped: &BTreeSet<usize>,
) -> Option<usize> {
    let w = p.w;
    let root = path.trim_end_matches("[i0]");
    let mut hidden = 0;
    for i in positions(w, &[root]) {
        if skipped.contains(&i) {
            continue;
        }
        let j = if root != path && w.get(i + 1) == Some(&"[") {
            p.pairs[i + 1] + 1
        } else {
            i + 1
        };
        let tail = w.get(j..)?;
        if tail.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            if !sites.contains(&i)
                && !(!raw && w[shapes::enter(p, i)? + 1].starts_with("UMSX_Child"))
            {
                return None;
            }
            continue;
        }
        let op = if i >= 2 && w[i - 1] == "(" {
            bare(w[i - 2])
        } else {
            ""
        };
        if matches!(op, "DialogControlDestroy" | "UMSL47_HideDialogControl") {
            // Generated prepare removes a missing Child slot only after
            // unregistering the key and forgetting this exact allocation.
            if !raw
                && op == "DialogControlDestroy"
                && path == root
                && w[..i].ends_with(&[
                    "UMS_RegisterControl",
                    "(",
                    "k",
                    ",",
                    "0",
                    ")",
                    ";",
                    "UMSL47_ForgetControl",
                    "(",
                    root,
                    ")",
                    ";",
                    "DialogControlDestroy",
                    "(",
                ])
                && tail.starts_with(&[")", ";", root, "=", "c_invalidDialogControlId", ";"])
                && matches!(
                    w[shapes::enter(p, i)? + 1],
                    "UMS_AutoPrepareFields" | "UMS_AutoPrepare"
                )
            {
                continue;
            }
            if (op == "DialogControlDestroy") != raw || !tail.starts_with(&[")", ";"]) {
                return None;
            }
            hidden += 1;
            continue;
        }
        if !raw {
            continue;
        }
        if i > 0 && matches!(w[i - 1], "int" | "]") && tail.starts_with(&[";"]) {
            continue;
        }
        if (j > i + 1) != (root != path) {
            return None;
        }
        if tail.starts_with(&["=", "c_invalidDialogControlId", ";"])
            || tail.starts_with(&["!", "=", "c_invalidDialogControlId"])
            || tail.starts_with(&["!=", "c_invalidDialogControlId"])
            || i >= 4
                && (w[..i].ends_with(&["EventDialogControl", "(", ")", "=="])
                    || w[..i].ends_with(&["EventDialogControl", "(", ")", "=", "="]))
        {
            continue;
        }
        if tail.starts_with(&[","])
            && matches!(
                op,
                "libNtve_gf_SetDialogItemDesaturated"
                    | "DialogControlSetVisible"
                    | "DialogControlSetEnabled"
                    | "libNtve_gf_SetDialogItemText"
                    | "DialogControlGetWidth"
                    | "libNtve_gf_SetDialogItemCurrentValue"
                    | "libNtve_gf_DialogItemValue"
            )
        {
            continue;
        }
        if i >= 1
            && w[i - 1] == ","
            && tail.starts_with(&[","])
            && w[..i]
                .iter()
                .rev()
                .take_while(|&&s| s != ";")
                .any(|&s| bare(s) == "DialogControlSetPositionRelative")
        {
            continue;
        }
        return None;
    }
    Some(hidden)
}

pub(super) fn analyze(
    p: &Program<'_>,
    owner: &str,
    raw: bool,
    packed: bool,
) -> Option<(Cells, Evidence)> {
    let w = p.w;
    let leader = owner;
    let skipped = if packed { unused(p) } else { BTreeSet::new() };
    let mut group = BTreeSet::from([leader]);
    let mut visited = BTreeSet::new();
    let mut n = 0;
    let mut retired = 0;
    let mut cells = Cells::new();
    let mut items = vec![];
    let mut sites = BTreeSet::new();
    let mut roots = BTreeSet::new();
    let mut e = Evidence::default();
    while let Some(&owner) = group.difference(&visited).next() {
        if !identifier(owner) || single(positions(w, &["int", owner, ";"])).is_none() {
            return None;
        }
        let heads = positions(w, &[owner, "=", "DialogLastCreated", "(", ")", ";"])
            .filter(|i| !skipped.contains(i))
            .collect::<Vec<_>>();
        if heads.is_empty() || owner == leader && heads.len() < 2 {
            return None;
        }
        n += heads.len();
        retired += retained(w, owner, raw, packed)?;
        visited.insert(owner);
        let key = crate::keys::binding_key(owner, "Dialog");
        for &i in &heads {
            let start = p.pairs[i.checked_sub(2)?].checked_sub(1)?;
            if start == 0
                || !matches!(w[start - 1], ";" | "{" | "}")
                || bare(w[start]) != "DialogCreate"
                || w[i - 1] != ";"
                || w[start + 2..i].contains(&"(")
            {
                return None;
            }
            let scope = shapes::enter(p, i)?;
            let end = p.pairs[p.pairs[scope + 2] + 1];
            e.edits
                .push((i + 5, format!("UMSW95_Push(\"{key}\",{owner});")));
            let mut count = 0;
            let mut cursor = true;
            for at in i + 6..end {
                let f = bare(w[at]);
                if f == "DialogCreate" {
                    break;
                }
                if matches!(f, "Wait" | "UMSW_Park" | "TriggerExecute") {
                    cursor = false;
                }
                if !f.starts_with("libNtve_gf_CreateDialogItem") && f != "DialogControlCreate" {
                    continue;
                }
                if w.get(at + 2) == Some(&owner) {
                    roots.insert(at + 2);
                } else if w[at + 2..].starts_with(&["DialogLastCreated", "(", ")", ","]) {
                    if !cursor {
                        return None;
                    }
                } else {
                    continue;
                }
                if !matches!(w[at - 1], ";" | "{" | "}") {
                    return None;
                }
                let last = call_end(p, at)?;
                let (kind, arity) = match f {
                    "libNtve_gf_CreateDialogItemLabel" => ('L', 10),
                    "libNtve_gf_CreateDialogItemImage" => ('I', 12),
                    "libNtve_gf_CreateDialogItemButton" => ('B', 9),
                    "DialogControlCreate" if w[last - 2] == "c_triggerControlTypeProgressBar" => {
                        ('G', 2)
                    }
                    _ => return None,
                };
                sections::checked_args(p, at, arity, true)?;
                if w[at + 2..last].windows(2).any(|s| {
                    s[1] == "("
                        && identifier(s[0])
                        && !matches!(
                            bare(s[0]),
                            "DialogLastCreated"
                                | "Color"
                                | "ColorWithAlpha"
                                | "StringExternal"
                                | "StringToText"
                        )
                }) {
                    return None;
                }
                let field = destination(p, last + 1, kind, &mut cells)?;
                if let Some(ref path) = field {
                    let mut next = last + 1;
                    if kind == 'G' {
                        for _ in 0..5 {
                            next = call_end(p, next)? + 1;
                        }
                    }
                    if path == owner {
                        return None;
                    }
                    sites.insert(next);
                }
                items.push((last, kind, field, owner));
                count += 1;
            }
            if count == 0 || count > 96 {
                return None;
            }
        }
        if raw {
            for i in positions(w, &[owner]) {
                if roots.contains(&i)
                    || heads.contains(&i)
                    || i > 0 && w[i - 1] == "int" && w.get(i + 1) == Some(&";")
                {
                    continue;
                }
                if w[i + 1..].starts_with(&["=", "c_invalidDialogId", ";"])
                    && matches!(
                        w[shapes::enter(p, i)? + 1],
                        "InitGlobals" | "umsSourceInitGlobals"
                    )
                {
                    continue;
                }
                if i >= 2
                    && w[i - 1] == "("
                    && (w[i - 2] == "DialogDestroy" && w[i + 1..].starts_with(&[")", ";"])
                        || matches!(
                            w[i - 2],
                            "DialogSetTitle" | "DialogSetVisible" | "DialogSetImageVisible"
                        ) && w.get(i + 1) == Some(&","))
                {
                    continue;
                }
                return None;
            }
        }
        // A scalar may migrate to a different menu. Always require the other
        // constructor to publish its entire surface, including unnamed items.
        for field in cells.keys().filter(|s| !s.contains('[')) {
            for i in positions(w, &[field, "=", "DialogControlLastCreated", "(", ")", ";"]) {
                if sites.contains(&i) || skipped.contains(&i) {
                    continue;
                }
                let scope = shapes::enter(p, i)?;
                if !raw && w[scope + 1].starts_with("UMSX_Child") {
                    continue;
                }
                let j = (scope + 1..i)
                    .rev()
                    .find(|&j| w[j..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"]))?;
                if visited.contains(w[j - 1]) {
                    return None;
                }
                group.insert(w[j - 1]);
            }
        }
    }
    if cells.values().map(|x| x.1).sum::<usize>() > TAGS.len()
        || !cells.keys().any(|k| k.contains('['))
    {
        return None;
    }
    let tags = fields(&cells).collect::<BTreeMap<_, _>>();
    let mut symbols = BTreeMap::<char, BTreeSet<char>>::new();
    for (last, kind, field, owner) in &items {
        let tag = match field {
            Some(f) => *tags.get(f)?,
            None => '-',
        };
        symbols.entry(*kind).or_default().insert(tag);
        e.edits.push((
            *last,
            format!("UMSW95_Item({owner},DialogControlLastCreated(),\"{kind}\",\"{tag}\");"),
        ));
    }
    if !symbols.contains_key(&'B') {
        return None;
    }
    let mut hides = 0;
    for name in cells.keys() {
        hides += uses(p, name, &sites, raw, &skipped)?;
    }
    if packed && hides > 0 {
        // The final linker redirects visibility into the per-seat journal.
        let hidden = galaxy!("RetainDialogControl")
            .replace("DialogControlSetVisible(", "UMSX_DialogControlSetVisible(");
        check::once(w, &hidden).ok()?;
    }
    e.shapes = symbols
        .into_iter()
        .map(|(c, v)| (c.to_string(), v.into_iter().collect()))
        .collect();
    e.patterns
        .push(format!("menu:{}:{}:{}:{hides}", n, items.len(), retired));
    e.patterns.extend(
        group
            .into_iter()
            .filter(|s| *s != leader)
            .map(|s| format!("peer:{s}")),
    );
    Some((cells, e))
}
