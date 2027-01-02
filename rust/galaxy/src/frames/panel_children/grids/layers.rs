//! Repeated scalar windows. Later callbacks may add a complete extension
//! after a wait. The latest assigned child can belong to an earlier draw.
use super::super::variants::call_end;
use super::{shapes::Evidence, *};
pub(super) const FORWARD: &str = concat!(
    "void UMSW95_Push(string key,int id);\n",
    "void UMSW95_Item(int id,int child,string kind,string tag);\n",
    "void UMSW95_Add(int id,int child,string kind);\n"
);
pub(super) const OBSERVE: &str = galaxy!("LayerPublish95");

type Item = (char, Option<String>);
struct Draw {
    item: Item,
    next: usize,
}

fn access(p: &Program<'_>, name: &str, owner: bool, sites: &BTreeSet<usize>) -> Option<()> {
    let w = p.w;
    let sentinel = if owner {
        "c_invalidDialogId"
    } else {
        "c_invalidDialogControlId"
    };
    let mut declared = false;
    let mut init = false;
    for i in positions(w, &[name]) {
        if sites.contains(&i) {
            continue;
        }
        let before = w.get(i.checked_sub(1)?)?;
        if *before == "int" && w.get(i + 1) == Some(&";") && !declared {
            declared = true;
            continue;
        }
        if w[i + 1..].starts_with(&["=", sentinel, ";"]) && !init {
            let scope = shapes::enter(p, i)?;
            if !matches!(w[scope + 1], "InitGlobals" | "umsSourceInitGlobals") {
                return None;
            }
            init = true;
            continue;
        }
        let op = bare(w.get(i.checked_sub(2)?)?);
        if owner && op == "DialogDestroy" && *before == "(" && w.get(i + 1..i + 3)? == [")", ";"] {
            call_end(p, i - 2)?;
            continue;
        }
        if *before != "("
            || w.get(i + 1) != Some(&",")
            || !matches!(
                (owner, op),
                (
                    true,
                    "DialogSetImageVisible" | "DialogSetVisible" | "DialogSetPosition"
                ) | (
                    false,
                    "DialogControlFadeTransparency"
                        | "libNtve_gf_SetDialogItemRotation"
                        | "libNtve_gf_SetDialogItemText"
                        | "libNtve_gf_SetDialogItemStyle"
                )
            )
        {
            return None;
        }
        call_end(p, i - 2)?;
    }
    (declared && init).then_some(())
}

fn draw(p: &Program<'_>, at: usize, owner: &str) -> Option<Draw> {
    let w = p.w;
    let end = call_end(p, at)?;
    let f = bare(w[at]);
    if !matches!(w[at.checked_sub(1)?], ";" | "{" | "}") {
        return None;
    }
    let kind = match f {
        "libNtve_gf_CreateDialogItemLabel" => {
            sections::stock_args(p, at, 10)?;
            'L'
        }
        "libNtve_gf_CreateDialogItemImage" => {
            sections::stock_args(p, at, 12)?;
            'I'
        }
        "DialogControlCreate"
            if w.get(at + 2..end)? == [owner, ",", "c_triggerControlTypeEditBox", ")"] =>
        {
            'E'
        }
        _ => return None,
    };
    if w[at + 2..end].windows(2).any(|s| {
        s[1] == "("
            && identifier(s[0])
            && !matches!(
                bare(s[0]),
                "StringToText" | "StringExternal" | "Color" | "ColorWithAlpha"
            )
    }) {
        return None;
    }
    let mut next = end + 1;
    let mut binding = None;
    if w.get(next + 1..next + 6) == Some(&["=", "DialogControlLastCreated", "(", ")", ";"][..]) {
        if !identifier(w[next]) {
            return None;
        }
        binding = Some(w[next].to_owned());
        next += 6;
    }
    let mut edit = 0;
    while let Some(&op) = w.get(next) {
        match bare(op) {
            "DialogControlFadeTransparency" | "Fade" | "libNtve_gf_SetDialogItemStyle" => (),
            "DialogControlSetPosition" => edit |= 1,
            "DialogControlSetSize" => edit |= 2,
            "libNtve_gf_SetDialogItemEditorValue" => edit |= 4,
            _ => break,
        }
        if w.get(next + 2..next + 6)? != ["DialogControlLastCreated", "(", ")", ","]
            && !(binding.as_deref() == w.get(next + 2).copied() && w.get(next + 3) == Some(&","))
        {
            return None;
        }
        let stop = call_end(p, next)?;
        if w[next + 2..stop].windows(2).any(|s| {
            s[1] == "("
                && identifier(s[0])
                && !matches!(s[0], "DialogControlLastCreated" | "PlayerGroupAll")
        }) {
            return None;
        }
        next = stop + 1;
    }
    if kind == 'E' && (edit != 7 || binding.is_some()) {
        return None;
    }
    Some(Draw {
        item: (kind, binding),
        next,
    })
}

fn consume(draws: &mut BTreeMap<usize, Draw>, mut at: usize) -> Option<Vec<Item>> {
    let mut seq = vec![];
    while let Some(d) = draws.remove(&at) {
        seq.push(d.item);
        at = d.next;
    }
    (!seq.is_empty() && seq.len() <= 24).then_some(seq)
}

pub(super) fn analyze(
    p: &Program<'_>,
    owner: &str,
    raw: bool,
    packed: bool,
) -> Option<(Cells, Evidence)> {
    let w = p.w;
    let key = crate::keys::binding_key(owner, "Dialog");
    let mut sites = BTreeSet::new();
    let mut starts = vec![];
    let mut draws = BTreeMap::new();
    let mut writes = BTreeMap::<String, BTreeSet<usize>>::new();
    let mut cells = Cells::new();
    let mut e = Evidence::default();
    for i in positions(w, &[owner]) {
        let tail = w.get(i + 1..)?;
        if tail.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
            let start = (1..i.checked_sub(2)?)
                .rev()
                .take_while(|&k| !matches!(w[k], ";" | "{" | "}"))
                .find(|&k| bare(w[k]) == "DialogCreate" && p.pairs[k + 1] == i - 2)?;
            if w[i - 1] != ";"
                || !matches!(w[start - 1], "{" | "}" | ";")
                || w[start + 2..i].contains(&"(")
            {
                return None;
            }
            if raw
                && w[i + 6..]
                    .iter()
                    .take_while(|&&s| {
                        !matches!(s, "Wait" | "DialogCreate" | "return" | "TriggerExecute")
                    })
                    .any(|&s| s == "DialogLastCreated")
            {
                return None;
            }
            let skip = w[i + 6..].starts_with(&[
                "DialogSetImageVisible",
                "(",
                owner,
                ",",
                "false",
                ")",
                ";",
            ]);
            starts.push(if skip { i + 13 } else { i + 6 });
            sites.insert(i);
            e.edits
                .push((i + 5, format!("UMSW95_Push(\"{key}\",{owner});")));
            continue;
        }
        if i < 2 || w[i - 1] != "(" || !tail.starts_with(&[","]) {
            continue;
        }
        let at = i - 2;
        if !bare(w[at]).starts_with("libNtve_gf_CreateDialogItem")
            && bare(w[at]) != "DialogControlCreate"
        {
            continue;
        }
        let d = draw(p, at, owner)?;
        let end = call_end(p, at)?;
        sites.insert(i);
        let (kind, field) = &d.item;
        if let Some(name) = field {
            if name == owner
                || cells
                    .insert(name.clone(), (*kind, 1))
                    .is_some_and(|(k, _)| k != *kind)
            {
                return None;
            }
            writes.entry(name.clone()).or_default().insert(end + 1);
        }
        e.edits.push((
            end,
            format!("UMSW95_Add({owner},DialogControlLastCreated(),\"{kind}\");"),
        ));
        draws.insert(at, d);
    }
    if starts.len() < 2 || cells.is_empty() {
        return None;
    }
    if raw {
        access(p, owner, true, &sites)?;
    }
    for (name, expected) in &writes {
        if raw {
            access(p, name, false, expected)?;
        }
        if positions(w, &[name, "=", "DialogControlLastCreated", "(", ")", ";"])
            .collect::<BTreeSet<_>>()
            != *expected
        {
            return None;
        }
    }
    let mut prefix = vec![];
    for at in starts {
        let seq = consume(&mut draws, at)?;
        if !prefix.is_empty() && seq != prefix {
            return None;
        }
        prefix = seq;
    }
    let mut extension = vec![];
    while let Some((&at, _)) = draws.first_key_value() {
        let seq = consume(&mut draws, at)?;
        if !extension.is_empty() && seq != extension {
            return None;
        }
        extension = seq;
    }
    let mut outputs = BTreeSet::new();
    if prefix
        .iter()
        .chain(&extension)
        .filter_map(|s| s.1.as_ref())
        .any(|n| !outputs.insert(n))
    {
        return None;
    }
    e.patterns.push(format!(
        "layers:{}:{}:{}",
        sites.len(),
        prefix.len(),
        extension.len()
    ));
    let hides = retained(w, owner, raw, packed)?;
    if hides > 0 {
        e.patterns.push(format!("hidden:{hides}"));
    }
    let mut row = prefix;
    while row.len() <= 24 {
        let shape = row.iter().map(|s| s.0).collect::<String>();
        let mapping = cells
            .keys()
            .map(|name| {
                row.iter()
                    .rposition(|(_, field)| field.as_ref() == Some(name))
                    .map_or('-', |n| (b'A' + n as u8) as char)
            })
            .collect::<String>();
        e.shapes.insert(shape, mapping);
        if extension.is_empty() {
            break;
        }
        row.extend_from_slice(&extension);
    }
    (extension.is_empty() || e.shapes.len() > 1).then_some((cells, e))
}

pub fn history(grids: &BTreeMap<String, Grid>) -> Option<String> {
    let mut dispatch = String::from("string UMSF95_Layout(string key,string shape) {\n");
    let mut heads = String::new();
    let mut clear = String::new();
    let mut links = String::new();
    let mut groups = String::new();
    let mut allowed = String::new();
    for (name, g) in grids {
        if *name != g.window || !g.layered() {
            continue;
        }
        let leader = crate::keys::binding_key(name, "Dialog");
        for owner in std::iter::once(name.as_str()).chain(g.peers()) {
            let key = crate::keys::binding_key(owner, "Dialog");
            let quoted = format!("\"{key}\"");
            dispatch.push_str(&format!(
                "    if (key=={quoted}) {{ return {}(shape); }}\n",
                g.name()
            ));
            heads.push_str(&format!(
                "if (!UMSF95_Head({quoted},phase,n)) {{ return false; }}\n    "
            ));
            clear.push_str(&format!(
                "DataTableValueRemove(true,\"UMS.layers95.{key}\");\n    "
            ));
            if g.menu() {
                groups.push_str(&format!(
                    "    if (key=={quoted}) {{ return \"{leader}\"; }}\n"
                ));
            }
            let binds = std::iter::once((owner, format!("UMSF95_Current({quoted})"))).chain(
                g.cells
                    .keys()
                    .filter(|_| !g.menu())
                    .enumerate()
                    .map(|(i, f)| (f.as_str(), format!("UMSF95_Child({quoted},{i})"))),
            );
            for (f, value) in binds {
                links.push_str(&format!("if (phase==3) {{ {f}={value}; }}\n    else if (phase!=1 && {f}!={value}) {{ return UMSF75_Error({quoted},phase,\"layer binding {f}\"); }}\n    "));
            }
        }
        if g.menu() {
            let tests = g
                .shapes
                .iter()
                .map(|(kind, tags)| {
                    format!("(kind==\"{kind}\" && StringFind(\"{tags}\",tag,true)>0)")
                })
                .collect::<Vec<_>>()
                .join(" || ");
            allowed.push_str(&format!(
                "    if (group==\"{leader}\") {{ return {tests}; }}\n"
            ));
            for (field, tag) in menus::fields(&g.cells) {
                links.push_str(&format!("if (phase==3) {{ {field}=UMSF121_Value(\"{leader}\",\"{tag}\",n); }}\n    else if (!UMSF121_Ref(\"{leader}\",\"{tag}\",{field},phase,n)) {{ return false; }}\n    "));
            }
        }
    }
    if heads.is_empty() {
        return None;
    }
    dispatch.push_str("    return \"\";\n}");
    let mut history = galaxy!("LayerHistory95").to_string();
    if !groups.is_empty() {
        let dispatch=format!("string UMSF121_Group(string key) {{\n{groups}    return \"\";\n}}\n\nbool UMSF121_Allowed(string group,string kind,string tag) {{\n{allowed}    return false;\n}}");
        history=history.replace("// @menuHelpers",&galaxy!("MenuSlots121").replace("// @groups",&dispatch))
            .replace("// @menuIO","if (!UMSF121_Record(key,i,id,shape,phase)) { return false; }")
            .replace("// @menuStage",r#"if (UMSF121_Group(key)!="") { DataTableSetString(true,UMSW75_Panel(id)+"tags121",UMS_LoadString("MenuTags121_"+IntToString(i))); }"#);
    }
    Some(
        history
            .replace("// @layout", &dispatch)
            .replace("// @heads", heads.trim_end())
            .replace("// @clear", clear.trim_end())
            .replace("// @links", links.trim_end()),
    )
}
