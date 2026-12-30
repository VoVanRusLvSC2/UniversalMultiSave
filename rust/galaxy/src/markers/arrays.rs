//! A direct timed array can have many publishers and no suspended cursor.
//! Recovery establishes a single static recipe for all writes. Check the
//! original uses and match every publication again after worker extraction.
use super::{edits::Publication, key, owners::Inputs, Clock, Clocks, Creation};
use crate::{
    calls::Syntax,
    packed::{positions, tokens, Words},
    source::ScalarText,
    transfer::Names,
};
use std::collections::BTreeMap;

pub fn cell(field: &str) -> Option<(&str, usize)> {
    let (root, index) = field.strip_suffix(']')?.split_once('[')?;
    if !root.starts_with("gv_") || root.contains(['.', '[']) {
        return None;
    }
    Some((root, index.parse().ok()?))
}

fn dispatch(root: &str, width: usize, span: &str) -> String {
    let mut code = format!("void UMSA50_Set_{root}(int slot,int id) {{\n");
    for i in 0..width {
        let field = format!("{root}[{i}]");
        let stamp = key(&field);
        code += &format!(
            "    if (slot=={i}) {{ {field}=UMSM50_Publish{stamp}({field},id,{span}); return; }}\n"
        );
    }
    code += "    DataTableSetString(true,\"UMS.Block\",\"Invalid marker index\");\n}\n";
    code
}

fn cursor(w: Words) -> Option<String> {
    match w {
        [n] if n.parse::<usize>().is_ok() => Some(n.to_string()),
        ["UnitGetOwner", "(", "EventUnit", "(", ")", ")"]
        | ["UnitGetOwner", "(", "uwEventUnit", ")"] => Some("UnitGetOwner(uwEventUnit)".into()),
        ["EventPlayer", "(", ")"] | ["uwEventPlayer"] => Some("uwEventPlayer".into()),
        _ => None,
    }
}

// A LastCreated cursor must belong to exactly one straight-line publication.
// An alias through another array or a tooltip after a suspension would make
// the displaced handle observable outside this journal.
fn recipes(tree: &Syntax<'_>) -> Option<BTreeMap<String, (String, String)>> {
    let w = tree.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let mut recipes = BTreeMap::new();
    let mut pending = None;
    let mut published = false;
    for (i, &word) in w.iter().enumerate() {
        if w.get(i + 1) == Some(&"(")
            && w.get(tree.closes[i + 1] + 1) == Some(&"{")
            && matches!(
                word,
                "UnitGroupClear"
                    | "PingSetTooltip"
                    | "PingSetUnit"
                    | "PingLastCreated"
                    | "UnitLastCreated"
                    | "UnitGetOwner"
                    | "EventUnit"
                    | "EventPlayer"
                    | "PlayerName"
                    | "PlayerGetColorIndex"
                    | "TextWithColor"
                    | "StringExternal"
                    | "libNtve_gf_ConvertPlayerColorToColor"
                    | "PingDestroy"
                    | "GameGetMissionTime"
                    | "PingGetUnit"
                    | "PingGetPosition"
                    | "PingGetDuration"
                    | "PlayerGroupAll"
            )
        {
            return None;
        }
        if word == "libNtve_gf_CreatePingFacingAngle" {
            if pending.is_some() && !published {
                return None;
            }
            if w.get(i + 1..i + 6) != Some(&["(", "PlayerGroupAll", "(", ")", ","])
                || i == 0
                || !matches!(w[i - 1], "{" | "}" | ";")
            {
                return None;
            }
            let end = tree.closes[i + 1];
            let mut args = vec![];
            let mut j = i + 2;
            let mut start = j;
            while j < end {
                if w[j] == "," {
                    args.push(&w[start..j]);
                    start = j + 1;
                }
                j = tree.closes[j].max(j) + 1;
            }
            args.push(&w[start..end]);
            if args.len() != 6
                || args[1].len() != 1
                || args[4].len() != 1
                || w.get(end + 1) != Some(&";")
            {
                return None;
            }
            pending = Some((args[1][0].to_owned(), args[4][0].to_owned(), end));
            published = false;
        }
        if word != "PingLastCreated" {
            continue;
        }
        let (model, span, from) = pending.as_ref()?;
        if i <= *from || i < 3 {
            return None;
        }
        for j in *from + 1..i {
            if matches!(
                w[j],
                "return" | "break" | "continue" | "if" | "else" | "while" | "switch"
            ) || w[j + 1] == "("
                && tree.items[j].kind == crate::Kind::Name
                && !matches!(
                    w[j],
                    "for"
                        | "UnitGroupClear"
                        | "PingSetTooltip"
                        | "PingSetUnit"
                        | "PingLastCreated"
                        | "UnitLastCreated"
                        | "UnitGetOwner"
                        | "EventUnit"
                        | "EventPlayer"
                        | "PlayerName"
                        | "PlayerGetColorIndex"
                        | "TextWithColor"
                        | "StringExternal"
                        | "libNtve_gf_ConvertPlayerColorToColor"
                )
            {
                return None;
            }
        }
        if w[i - 1] == "(" && matches!(w[i - 2], "PingSetUnit" | "PingSetTooltip") {
            continue;
        }
        if published || w[i - 1] != "=" || w[i - 2] != "]" {
            return None;
        }
        let root = w[tree.closes[i - 2].checked_sub(1)?];
        let recipe = (model.to_owned(), span.to_owned());
        if recipes
            .insert(root.to_string(), recipe.clone())
            .is_some_and(|p| p != recipe)
        {
            return None;
        }
        published = true;
    }
    published.then_some(recipes)
}

fn original(tree: &Syntax<'_>, root: &str, width: usize) -> Option<Vec<String>> {
    let w = tree.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let mut writes = vec![];
    let mut declarations = 0;
    let mut init_end = 0;
    let mut releases = 0;
    for (i, &word) in w.iter().enumerate() {
        if word == "InitGlobals" && w.get(i + 1..i + 4) == Some(&["(", ")", "{"]) {
            init_end = tree.closes[i + 3];
        }
        if word == "PingLastCreated"
            && (i < 2
                || !(w[i - 1] == "=" && w[i - 2] == "]"
                    || w[i - 1] == "(" && matches!(w[i - 2], "PingSetUnit" | "PingSetTooltip")))
        {
            return None;
        }
        if matches!(word, "PingDestroyAll" | "PingSetDuration" | "PingCreate") {
            return None;
        }
        if word != root {
            continue;
        }
        if i >= 4
            && w[i - 4..i - 2] == ["int", "["]
            && w[i - 2].parse() == Ok(width)
            && w[i - 1] == "]"
            && w.get(i + 1) == Some(&";")
        {
            declarations += 1;
            continue;
        }
        if w.get(i + 1) != Some(&"[") {
            return None;
        }
        let end = tree.closes[i + 1] + 1;
        if i < init_end && w.get(end..end + 3) == Some(&["=", "c_invalidPingId", ";"]) {
            continue;
        }
        if i >= 2 && w[i - 2..i] == ["PingDestroy", "("] && w.get(end..end + 2) == Some(&[")", ";"])
        {
            releases += 1;
            continue;
        }
        if w.get(end..end + 5) != Some(&["=", "PingLastCreated", "(", ")", ";"]) {
            return None;
        }
        let index = cursor(&w[i + 2..end - 1])?;
        if index.parse::<usize>().is_ok_and(|n| n >= width) {
            return None;
        }
        writes.push(index);
    }
    writes.sort();
    (declarations == 1 && releases > 0 && !writes.is_empty()).then_some(writes)
}

fn publications(w: Words, root: &str) -> Option<Vec<String>> {
    let name = format!("UMSA50_Set_{root}");
    let mut calls = vec![];
    for (i, &word) in w.iter().enumerate() {
        if word != name || i > 0 && w[i - 1] == "void" {
            continue;
        }
        let rest = w.get(i + 2..)?;
        let n = rest.iter().take(7).position(|s| *s == ",")?;
        if w.get(i + 1) != Some(&"(")
            || rest.get(n..n + 6) != Some(&[",", "PingLastCreated", "(", ")", ")", ";"])
        {
            return None;
        }
        calls.push(cursor(&rest[..n])?);
    }
    calls.sort();
    (!calls.is_empty()).then_some(calls)
}

pub fn receipt(workers: &str, root: &str) -> Option<String> {
    let w = tokens(workers).ok()?;
    Some(crate::keys::fingerprint(&publications(&w, root)?.join(",")))
}

pub fn track(
    origin: &str,
    libraries: &[String],
    fields: &[Creation],
    patch: &mut Publication,
) -> Result<(), String> {
    let mut groups = BTreeMap::<&str, Vec<&Creation>>::new();
    for row in fields {
        if let Some((root, _)) = cell(&row.0) {
            groups.entry(root).or_default().push(row);
        }
    }
    if groups.is_empty()
        || origin.contains("UMSA50_")
        || origin.contains("UMSM50_")
        || origin.contains("UMSP50_")
        || libraries
            .iter()
            .any(|lib| lib.contains("Ping") || lib.contains("UMSA50_"))
    {
        return Ok(());
    }
    let tree = Syntax::parse(origin)?;
    let Some(recipes) = recipes(&tree) else {
        return Ok(());
    };
    let mut edits = vec![];
    let mut helpers = String::new();
    let mut candidates = vec![];
    for (root, cells) in groups {
        let width = cells.len();
        if width > 64
            || libraries.iter().any(|lib| lib.contains(root))
            || patch.units[0].contains(&format!("{root}["))
                && patch.units[0].contains("PingLastCreated")
        {
            continue;
        }
        let Some(expected) = original(&tree, root, width) else {
            continue;
        };
        let ctor = tokens(&cells[0].1)?;
        let Some(&model) = ctor.get(6) else {
            continue;
        };
        let Some(&span) = ctor.get(ctor.len().saturating_sub(3)) else {
            continue;
        };
        if !recipes
            .get(root)
            .is_some_and(|(m, s)| m == model && s == span)
            || !span.parse::<f64>().is_ok_and(|v| v > 0.0 && v < 524288.0)
            || !cells.iter().enumerate().all(|(i, (field, body))| {
                field == &format!("{root}[{i}]") && body == &super::factory(field, model, span)
            })
        {
            continue;
        }
        candidates.push((root, cells, expected, model.to_string(), span.to_string()));
    }
    if candidates.is_empty() {
        return Ok(());
    }
    candidates.sort_by_key(|(_, cells, _, _, _)| fields.iter().position(|v| v == cells[0]));
    let workers = &patch.units[1];
    let runtime = Syntax::parse(workers)?;
    let w = runtime.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let offsets = ScalarText::new(workers);
    for (root, cells, expected, model, span) in candidates {
        let mut writes = vec![];
        let mut pending = vec![];
        for (i, &word) in w.iter().enumerate() {
            if word != root || w.get(i + 1) != Some(&"[") {
                continue;
            }
            let end = runtime.closes[i + 1] + 1;
            if w.get(end..end + 5) != Some(&["=", "PingLastCreated", "(", ")", ";"]) {
                continue;
            }
            let Some(index) = cursor(&w[i + 2..end - 1]) else {
                pending.clear();
                break;
            };
            writes.push(index);
            let start = offsets.byte(runtime.items[i].start);
            let stop = offsets.byte(runtime.items[end + 4].end);
            let index = &workers[offsets.byte(runtime.items[i + 1].end)
                ..offsets.byte(runtime.items[end - 1].start)];
            pending.push((
                start,
                stop,
                format!("UMSA50_Set_{root}({index},PingLastCreated());"),
            ));
        }
        writes.sort();
        if expected != writes || pending.len() != expected.len() {
            continue;
        }
        edits.extend(pending);
        for (field, _) in &cells {
            let clock = Clock {
                id: patch.clocks.len() + 1,
                model: Some(model.clone()),
                span: span.clone(),
            };
            helpers += &clock.template("MarkerClock50", field)?;
            helpers += &clock.template("MarkerSeries50", field)?;
            patch.clocks.push((field.clone(), clock));
        }
        helpers += &dispatch(root, cells.len(), &span);
    }
    edits.sort();
    for (a, b, value) in edits.into_iter().rev() {
        patch.units[1].replace_range(a..b, &value);
    }
    patch.units[1].insert_str(0, &helpers);
    Ok(())
}

pub(super) fn verified(tree: &Syntax<'_>, root: &str, slots: &Names, ctx: &Inputs<'_>) -> bool {
    let Some(c) = ctx.clocks.get(&format!("{root}[0]")) else {
        return false;
    };
    if !recipes(tree).is_some_and(|r| {
        r.get(root)
            .is_some_and(|(m, s)| c.model.as_ref() == Some(m) && c.span == *s)
    }) {
        return false;
    }
    let Ok(w) = tokens(ctx.workers) else {
        return false;
    };
    c.model.is_some()
        && ctx.workers.contains(&dispatch(root, slots.len(), &c.span))
        && publications(&w, root).is_some_and(|p| original(tree, root, slots.len()) == Some(p))
        && slots.iter().all(|f| {
            let Some(clock) = ctx.clocks.get(f) else {
                return false;
            };
            clock.model == c.model
                && clock.span == c.span
                && ["MarkerClock50", "MarkerSeries50"]
                    .iter()
                    .all(|t| ctx.workers.contains(&clock.template(t, f).unwrap()))
                && [
                    "MarkerClockSave50",
                    "MarkerClockRestore50",
                    "MarkerSeriesIO50",
                    "MarkerSeriesCheck50",
                ]
                .iter()
                .all(|t| ctx.code.contains(&clock.template(t, f).unwrap()))
                && ctx
                    .code
                    .contains(&format!("\"Timed marker mismatch {}\"", key(f)))
                && ["true", "false"].iter().all(|arg| {
                    ctx.code
                        .contains(&format!("UMSM50_History{}({arg})", key(f)))
                })
        })
}

pub(super) fn verify(w: Words, clocks: &Clocks, rows: &[String]) -> Result<(), String> {
    let mut groups = BTreeMap::new();
    for field in clocks.keys() {
        if let Some((root, _)) = cell(field) {
            *groups.entry(root).or_insert(0usize) += 1;
        }
    }
    if rows
        .iter()
        .filter(|s| s.starts_with("MarkerArray50\t"))
        .count()
        != groups.len()
    {
        return Err("Missing marker array receipt".into());
    }
    for (root, width) in groups {
        let bad = || format!("Invalid timed marker array {root}");
        let c = clocks.get(&format!("{root}[0]")).ok_or_else(bad)?;
        let code = dispatch(root, width, &c.span);
        let sites = publications(w, root).ok_or_else(bad)?;
        let receipt = crate::keys::fingerprint(&sites.join(","));
        let row = format!("MarkerArray50\tPing\t{root}\t{receipt}");
        if !rows.contains(&row)
            || c.model.is_none()
            || !(0..width).all(|i| {
                clocks
                    .get(&format!("{root}[{i}]"))
                    .is_some_and(|k| k.span == c.span && k.model == c.model)
            })
            || positions(w, &tokens(&code)?).count() != 1
            || positions(w, &tokens(&format!("int[{width}] {root};"))?).count() != 1
        {
            return Err(bad());
        }
    }
    Ok(())
}
