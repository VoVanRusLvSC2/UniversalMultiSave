use super::*;
type Sites = BTreeMap<String, Vec<usize>>;
pub(super) type Edits = Vec<(usize, String)>;

fn fields(p: &Program<'_>, family: &str, raw: bool) -> Option<Sites> {
    let w = p.w;
    let root = family.strip_suffix("[i0]").unwrap_or(family);
    let mut sites = Sites::new();
    let mut init = false;
    let mut decl = false;
    for i in positions(w, &[root]) {
        if i == 0 {
            return None;
        }
        if !decl
            && w.get(i + 1) == Some(&";")
            && (w[i - 1] == "int" || w[i - 1] == "]" && w[p.pairs[i - 1].checked_sub(1)?] == "int")
        {
            decl = true;
            continue;
        }
        let end = if root == family {
            i + 1
        } else if w.get(i + 1) == Some(&"[") {
            p.pairs[i + 1] + 1
        } else if raw {
            return None;
        } else {
            continue;
        };
        let tail = w.get(end..)?;
        if tail.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
            if root != family && (end != i + 4 || w[i + 2].parse::<usize>().is_err()) {
                return None;
            }
            sites.entry(w[i..end].concat()).or_default().push(i);
            continue;
        }
        if !raw {
            continue;
        }
        if !init
            && tail.starts_with(&["=", "c_invalidDialogControlId", ";"])
            && w[shapes::enter(p, i)? + 1] == "InitGlobals"
        {
            init = true;
            continue;
        }
        if w[..i].ends_with(&["EventDialogControl", "(", ")", "=="]) && root == family {
            continue;
        }
        if i < 2 || w[i - 1] != "(" {
            return None;
        }
        match w[i - 2] {
            "DialogControlDestroy" if tail.starts_with(&[")", ";"]) => (),
            "DialogControlSetVisible"
            | "DialogControlFadeTransparency"
            | "libNtve_gf_SetDialogItemRotation"
            | "libNtve_gf_SetDialogItemText"
            | "libNtve_gf_SetDialogItemStyle"
            | "libNtve_gf_SetDialogItemRenderPriority"
                if tail.first() == Some(&",") =>
            {
                ()
            }
            _ => return None,
        }
        call_end(p, i - 2)?;
    }
    (!raw || decl && init).then_some(sites)
}

fn classify(
    p: &Program<'_>,
    pages: &mut Pages,
    raw: bool,
    windows: &[suspended::Window],
    edges: &BTreeMap<String, String>,
    sizes: Option<&BTreeMap<String, usize>>,
) -> Option<()> {
    let mut targets = BTreeMap::<String, BTreeSet<String>>::new();
    let mut buttons = BTreeMap::new();
    for (&i, row) in &pages.rows {
        for (f, kind) in &row.items {
            if !targets
                .entry(indexed_path(f))
                .or_default()
                .insert(f.clone())
            {
                return None;
            }
            if *kind == 'B' {
                buttons.insert(f.clone(), pages.page(i));
            }
        }
    }
    if buttons.is_empty() || &buttons != edges {
        return None;
    }
    for (family, mut expected) in targets {
        let written = fields(p, &family, raw)?;
        let role = if edges.contains_key(&family) {
            if family.contains('[') || written.len() != 1 {
                return None;
            }
            'P'
        } else if let Some(cells) = windows.iter().find_map(|win| win.cells(&family)) {
            if !family.ends_with("[i0]") || cells.is_empty() || !cells.is_disjoint(&expected) {
                return None;
            }
            expected.extend(cells);
            'S'
        } else if family.ends_with("[i0]") {
            'A'
        } else {
            // The alternate writer may publish the same scalar from a
            // different window. Its session witness stays mandatory.
            let sites = written.get(&family)?;
            if sites.len() != 2 {
                return None;
            }
            for &i in sites {
                let ctor = p.pairs[i.checked_sub(2)?].checked_sub(1)?;
                if bare(p.w[ctor]) != "libNtve_gf_CreateDialogItemLabel"
                    || call_end(p, ctor)? + 1 != i
                {
                    return None;
                }
                sections::stock_args(p, ctor, 10)?;
            }
            'F'
        };
        if !written.keys().eq(expected.iter())
            || (role != 'F' && written.values().any(|v| v.len() != 1))
        {
            return None;
        }
        if let Some(available) = sizes.filter(|_| role != 'P') {
            let n = *available.get(&family)?;
            for f in expected {
                if let Some((_, cell)) = f.split_once('[') {
                    if cell.strip_suffix(']')?.parse::<usize>().ok()? >= n {
                        return None;
                    }
                } else if n != 0 {
                    return None;
                }
            }
        }
        pages.roles.insert(family, role);
    }
    Some(())
}

pub(super) fn inspect(
    p: &Program<'_>,
    name: &str,
    width: usize,
    raw: bool,
    windows: &[suspended::Window],
    edges: &BTreeMap<String, String>,
    sizes: Option<&BTreeMap<String, usize>>,
) -> Option<(Pages, Edits)> {
    let root = name.strip_suffix("[i0]")?;
    let w = p.w;
    let mut pages = Pages {
        window: name.into(),
        width,
        rows: BTreeMap::new(),
        roles: Roles::new(),
        alternates: BTreeMap::new(),
    };
    let mut starts = BTreeMap::new();
    let mut children = BTreeMap::<usize, Vec<_>>::new();
    let mut edits = vec![];
    let mut init = false;
    let mut declared = false;
    for i in positions(w, &[root]) {
        if i < 2 {
            return None;
        }
        if w.get(i + 1) != Some(&"[") {
            if !raw {
                continue;
            }
            if declared
                || w[i - 1] != "]"
                || w[p.pairs[i - 1].checked_sub(1)?] != "int"
                || w.get(i + 1) != Some(&";")
            {
                return None;
            }
            declared = true;
            continue;
        }
        let end = p.pairs[i + 1] + 1;
        let tail = w.get(end..)?;
        if tail.starts_with(&["=", "c_invalidDialogId", ";"])
            && !init
            && matches!(
                w[shapes::enter(p, i)? + 1],
                "InitGlobals" | "umsSourceInitGlobals"
            )
        {
            init = true;
            continue;
        }
        let assigning = tail.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]);
        let child = w[i - 1] == "(" && bare(w[i - 2]).starts_with("libNtve_gf_CreateDialogItem");
        if !assigning && !child {
            if raw
                && !(w[i - 1] == "("
                    && match w[i - 2] {
                        "DialogSetVisible" | "DialogSetImageVisible" => tail.first() == Some(&","),
                        "DialogDestroy" => tail.starts_with(&[")", ";"]),
                        _ => false,
                    })
            {
                return None;
            }
            continue;
        }
        let slot = w[i + 2].parse::<usize>().ok()?;
        if end != i + 4 || slot >= width || w[i..end].concat() != pages.page(slot) {
            return None;
        }
        let scope = shapes::enter(p, i)?;
        if assigning {
            let create = p.pairs[i - 2].checked_sub(1)?;
            let setup = format!("DialogSetImageVisible({},false);", pages.page(slot));
            let setup = tokens(&setup).ok()?;
            if w[create] != "DialogCreate"
                || call_end(p, create)? + 1 != i
                || w[create + 2..i].contains(&"(")
                || !matches!(w[create.checked_sub(1)?], "{" | "}" | ";")
                || !w[end + 5..].starts_with(&setup)
                || starts
                    .insert(slot, (scope, end + 5 + setup.len()))
                    .is_some()
            {
                return None;
            }
            edits.push((
                create,
                format!(
                    "UMSW106_Switch{}({slot},{});",
                    pages.key(),
                    pages.page(slot)
                ),
            ));
        } else {
            if tail.first() != Some(&",") || !matches!(w[i.checked_sub(3)?], "{" | "}" | ";") {
                return None;
            }
            let (kind, semi, field) = suspended::discover::published(p, i - 2, true)?;
            let next = semi + 7 + if field.contains('[') { 3 } else { 0 };
            children
                .entry(slot)
                .or_default()
                .push((scope, i - 2, kind, field, next));
        }
    }
    if raw && (!declared || !init) || starts.is_empty() || starts.len() != children.len() {
        return None;
    }
    let mut extension = None;
    for (slot, (scope, mut at)) in starts {
        let mut row = Row {
            prefix: 0,
            items: vec![],
        };
        let draws = children.remove(&slot)?;
        for primary in [true, false] {
            for (f, pos, kind, field, next) in &draws {
                if primary != (*f == scope) {
                    continue;
                }
                if primary {
                    if *pos != at {
                        return None;
                    }
                    row.prefix += 1;
                    at = *next;
                } else if *f != *extension.get_or_insert(*f) {
                    return None;
                }
                let site = row.items.len();
                edits.push((
                    *next,
                    format!(
                        "UMSW106_Add({},{field},{site},\"{kind}\");",
                        pages.page(slot)
                    ),
                ));
                row.items.push((field.clone(), *kind));
            }
        }
        if row.prefix == 0 || row.items.len() > 96 {
            return None;
        }
        pages.rows.insert(slot, row);
    }
    extension?;
    classify(p, &mut pages, raw, windows, edges, sizes)?;
    Some((pages, edits))
}
