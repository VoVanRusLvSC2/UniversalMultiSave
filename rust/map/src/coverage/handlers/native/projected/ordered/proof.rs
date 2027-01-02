//! Match immutable recipes in the original Recovery tree, prior to worker
//! lowering. A conditional child, a yield in the recipe or a second writer
//! must never silently become an anonymous item.
use super::{declaration, BTreeMap, Layout, Member, Syntax, Value};
use ums_galaxy::{transfer::Names, Token};
mod boundary;
mod choice;
mod grid;
mod rows;
mod seats;
pub(super) use grid::Helper;
pub(super) use rows::direct;

pub(super) fn kind(method: &str) -> Option<&'static str> {
    match method {
        "libNtve_gf_CreateDialogItemLabel" => Some("Label"),
        "libNtve_gf_CreateDialogItemButton" => Some("Button"),
        "libNtve_gf_CreateDialogItemImage" => Some("Image"),
        _ => None,
    }
}
fn words(t: &[Token<'_>]) -> String {
    t.iter().map(|t| t.text).collect()
}
fn at(t: &[Token<'_>], pos: &Value) -> Option<usize> {
    t.binary_search_by_key(&(pos.as_u64()? as usize), |x| x.start)
        .ok()
}
fn single<'a>(w: &'a Value, k: &str, path: &str) -> Option<&'a Value> {
    let mut group = w[k].as_array()?.iter().filter(|r| r[0] == path);
    let r = group.next()?;
    group.next().is_none().then_some(r)
}

fn once(
    tokens: &[Token<'_>],
    function: &[Token<'_>],
    triggers: &Value,
    handler: &str,
) -> Option<()> {
    let mut fixed = triggers["fixed"]
        .as_array()?
        .iter()
        .filter(|f| f[1] == handler);
    let handle = fixed.next()?[0].as_str()?;
    let prefix = format!(
        "Supported\ttrigger\t{handle}\tSingle startup binding {handler}, no subscriptions."
    );
    if fixed.next().is_some()
        || !triggers["report"]
            .as_array()?
            .iter()
            .any(|r| r.as_str().is_some_and(|s| s.starts_with(&prefix)))
    {
        return None;
    }
    let mut executions = 0;
    let callback = format!("\"{handler}\"");
    if tokens.iter().filter(|t| t.text == callback).count() != 1 {
        return None;
    }
    for (i, t) in tokens.iter().enumerate() {
        if t.text == handler && (i == 0 || tokens[i - 1].text != "bool") {
            return None;
        }
        if t.text != handle {
            continue;
        }
        if i > 0 && tokens[i - 1].text == "trigger" && tokens.get(i + 1)?.text == ";" {
            continue;
        }
        if words(tokens.get(i + 1..i + 7)?) == format!("=TriggerCreate(\"{handler}\");") {
            continue;
        }
        if i < 2
            || words(&tokens[i - 2..i]) != "TriggerExecute("
            || words(tokens.get(i + 1..i + 7)?) != ",true,true);"
        {
            return None;
        }
        executions += 1;
    }
    let guard = function.iter().position(|t| t.text == "if")?;
    let form = function.get(3)?.text;
    let run = function.get(6)?.text;
    let expected=format!("if({form}){{if(!((TriggerGetExecCount(TriggerGetCurrent())==0))){{returnfalse;}}}}if(!{run}){{returntrue;}}");
    (executions > 0 && words(&function[guard..]).starts_with(&expected)).then_some(())
}

fn bound(all: &[Token<'_>], local: &[Token<'_>], index: &str, upper: usize) -> Option<()> {
    let body = words(local);
    let mut matching = 0;
    for pair in local.windows(6).filter(|x| {
        x[0].text == "const" && x[1].text == "int" && x[3].text == "=" && x[5].text == ";"
    }) {
        let last = pair[2].text;
        let limit = pair[4].text;
        if limit.parse::<usize>().ok() != Some(upper)
            && all
                .windows(6)
                .filter(|x| {
                    x[0].text == "const"
                        && x[1].text == "int"
                        && x[2].text == limit
                        && x[3].text == "="
                        && x[4].text.parse::<usize>().ok() == Some(upper)
                        && x[5].text == ";"
                })
                .count()
                != 1
        {
            continue;
        }
        for step in local.windows(6).filter(|x| {
            x[0].text == "const"
                && x[1].text == "int"
                && x[3].text == "="
                && x[4].text == "1"
                && x[5].text == ";"
        }) {
            let inc = step[2].text;
            let pattern=format!("{index}=1;for(;(({inc}>=0&&{index}<={last})||({inc}<0&&{index}>={last}));{index}+={inc}){{");
            if body.ends_with(&pattern) {
                matching += 1;
            }
        }
    }
    (matching == 1).then_some(())
}

fn writes_counter(t: &[Token<'_>], axis: &str) -> bool {
    if t.windows(3).any(|p| {
        p[0].text == axis
            && matches!(
                (p[1].text, p[2].text),
                ("+" | "-" | "*" | "/" | "%" | "&" | "|" | "^", "=") | ("+", "+") | ("-", "-")
            )
    }) {
        return true;
    }
    t.windows(2).any(|p| {
        p[0].text == axis
            && matches!(
                p[1].text,
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "++" | "--" | "&=" | "|=" | "^="
            )
            || p[1].text == axis && matches!(p[0].text, "++" | "--")
    })
}

// Require a direct child of the function's outer count-up loop. Check the
// whole iteration, including siblings on either side of the publication.
fn outer_loop(
    syntax: &Syntax<'_>,
    begin: usize,
    pos: usize,
    axis: &str,
    width: usize,
) -> Option<()> {
    let t = &syntax.items;
    let mut scopes = (begin..pos)
        .rev()
        .filter(|&i| t[i].text == "{" && syntax.closing_token(i).is_some_and(|j| j > pos));
    let open = scopes.next()?;
    scopes.next()?;
    if scopes.next().is_some() {
        return None;
    }
    let body = t.get(open + 1..syntax.closing_token(open)?)?;
    if body.iter().any(|v| {
        matches!(
            v.text,
            "break" | "continue" | "return" | "Wait" | "TriggerExecute"
        )
    }) || writes_counter(body, axis)
    {
        return None;
    }
    bound(t, &t[begin..=open], axis, width.checked_sub(1)?)
}

// A helper may draw only anonymous stock items. Here we prove the outer
// row lifetime. The grid pass must still match every creator in the helper
// against the lowered and packed bodies before it can take ownership.
pub(super) fn anonymous_rows(
    syntax: &Syntax<'_>,
    tree: &Value,
    triggers: &Value,
    path: &str,
    width: usize,
    imports: &Names,
) -> Option<()> {
    let (root, field) = path.strip_suffix("[i0]")?.split_once('.')?;
    if field.contains(['[', '.']) || root.contains('[') || imports.contains(root) {
        return None;
    }
    let w = &tree["widgets"];
    let family = declaration(path);
    let summary = single(w, "windowEffects", &family)?;
    let [helper] = summary[4].as_array()?.as_slice() else {
        return None;
    };
    if summary[1] != 1
        || imports.contains(helper.as_str()?)
        || summary[2]
            .as_array()?
            .iter()
            .any(|op| op != "DialogSetVisible")
        || !summary[3].as_array()?.is_empty()
        || ["destroyed", "invalidWrites"].iter().any(|k| {
            w[*k]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == &family))
        })
        || ["widgetRetirements", "unprovenGetters"].iter().any(|k| {
            w[*k]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v[0] == family))
        })
    {
        return None;
    }
    let t = &syntax.items;
    let publication = single(w, "assignmentAxes", &family)?;
    let [cell] = publication[1].as_array()?.as_slice() else {
        return None;
    };
    let axis = cell.as_str()?;
    let pos = at(t, &publication[2])?;
    let function = tree["functions"].as_array()?.iter().find(|f| {
        f[0].as_u64().is_some_and(|x| x < t[pos].start as u64)
            && f[1].as_u64().is_some_and(|x| x > t[pos].start as u64)
    })?;
    let begin = at(t, &function[0])?;
    let finish = t.partition_point(|v| v.start < function[1].as_u64().unwrap_or(0) as usize);
    once(t, t.get(begin..finish)?, triggers, function[2].as_str()?)?;
    outer_loop(syntax, begin, pos, axis, width)
}

pub(super) fn recover(
    syntax: &Syntax<'_>,
    tree: &Value,
    triggers: &Value,
    path: &str,
    width: usize,
    mut expected: BTreeMap<String, (String, usize)>,
    imports: &Names,
) -> Option<Layout> {
    let t = &syntax.items;
    let w = &tree["widgets"];
    let family = declaration(path);
    let summary = single(w, "windowEffects", &family)?;
    let grid = expected.keys().any(|name| name.contains("[i1]"));
    if summary[1] != 1
        || (!grid && !summary[4].as_array()?.is_empty())
        || !summary[2].as_array()?.iter().all(|v| {
            matches!(
                v.as_str(),
                Some("DialogSetVisible" | "DialogIsVisible" | "DialogSetPosition")
            )
        })
        || ["destroyed", "invalidWrites"].iter().any(|k| {
            w[*k]
                .as_array()
                .is_some_and(|a| a.iter().any(|r| r == &family))
        })
        || ["widgetRetirements", "unprovenGetters"].iter().any(|k| {
            w[*k]
                .as_array()
                .is_some_and(|a| a.iter().any(|r| r[0] == family))
        })
        || imports.contains(path.split(['.', '[']).next()?)
    {
        return None;
    }
    if expected.values().any(|(_, size)| *size == 1) {
        return rows::recover(syntax, tree, path, &expected, imports);
    }
    if !grid && width >= 17 {
        if let Some(layout) = seats::recover(syntax, tree, path, width, &expected, imports) {
            return Some(layout);
        }
    }
    if summary[2]
        .as_array()?
        .iter()
        .any(|v| v == "DialogSetPosition")
    {
        return None;
    }
    let publication = single(w, "assignmentAxes", &family)?;
    let getter = at(t, &publication[2])?;
    let axis = if path.ends_with("[i0]") {
        let [v] = publication[1].as_array()?.as_slice() else {
            return None;
        };
        Some(v.as_str()?.to_owned())
    } else if publication[1].is_null() {
        None
    } else {
        return None;
    };
    let owner = single(w, "widgetOwners", &family)?;
    let origin = owner[2]
        .as_str()?
        .strip_prefix('#')?
        .parse::<usize>()
        .ok()?;
    let calls = tree["calls"].as_array()?;
    let base = calls.iter().find(|r| r[0] == origin)?;
    if owner[1] != "Dialog" || base[3] != "DialogCreate" || base[4] != 6 {
        return None;
    }
    let start = at(t, &base[0])?;
    let function = &tree["functions"][base[2].as_u64()? as usize];
    let begin = at(t, &function[0])?;
    let upper = function[1].as_u64()? as usize;
    let finish = t.partition_point(|v| v.start < upper);
    let body = t.get(begin..finish)?;
    once(t, body, triggers, function[2].as_str()?)?;
    let rhs = t.partition_point(|v| v.start < (base[1].as_u64().unwrap_or(0) as usize));
    let target = path.replace("[i0]", &format!("[{}]", axis.as_deref().unwrap_or("")));
    if words(t.get(rhs..getter + 4)?) != format!(";{target}=DialogLastCreated();") {
        return None;
    }
    if grid {
        return grid::recover(
            syntax,
            tree,
            path,
            width,
            expected,
            imports,
            grid::Site {
                axis: axis?,
                begin,
                start,
                getter,
                finish,
                consumers: summary[4].as_array()?,
            },
        );
    }
    let prefix = t.get(begin..start)?;
    if let Some(counter) = &axis {
        if width < 2 {
            return None;
        }
        if bound(t, prefix, counter, width - 1).is_none() {
            if !t
                .get(getter + 4..finish)?
                .iter()
                .take_while(|v| v.text != "DialogCreate")
                .any(|v| v.text == "DialogControlCreate")
            {
                return None;
            }
            let prev = prefix.iter().rposition(|v| v.text == "DialogCreate")? + begin;
            bound(t, t.get(begin..prev)?, counter, width - 1)?;
            choice::prior(t, tree, prev, start, counter, imports)?;
        }
    }
    let depth = prefix.iter().fold(0i32, |d, x| {
        d + match x.text {
            "{" => 1,
            "}" => -1,
            _ => 0,
        }
    });
    if depth != 1 + i32::from(axis.is_some()) {
        return None;
    }
    let end = calls
        .iter()
        .filter(|r| r[3] == "DialogCreate" && r[2] == base[2])
        .filter_map(|r| at(t, &r[0]))
        .filter(|&p| p > getter)
        .min()?;
    let tail = t.get(getter + 4..end)?;
    if tail.iter().any(|t| t.text == "DialogControlCreate") {
        return choice::recover(
            t,
            tree,
            path,
            width,
            axis.as_deref()?,
            getter + 4,
            end,
            origin,
            expected,
            imports,
        );
    }
    let end = if axis.is_none() && tail.iter().any(|v| v.text == "while") {
        boundary::before_players(syntax, tree, imports, getter + 4, end)?
    } else {
        end
    };
    let tail = t.get(getter + 4..end)?;
    if tail.iter().any(|x| {
        matches!(
            x.text,
            "if" | "switch" | "return" | "break" | "continue" | "while" | "do" | "?"
        )
    }) {
        return None;
    }
    let mut repeat = None;
    let mut repeated_at = end;
    let mut children: Vec<Member> = vec![];
    let mut assignments = BTreeMap::new();
    for (p, member) in &expected {
        let dest = single(w, "assignmentAxes", &declaration(p))?;
        let [counter] = dest[1].as_array()?.as_slice() else {
            return None;
        };
        let index = counter.as_str()?;
        if let Some(axis) = &axis {
            if axis != index || member.1 != width {
                return None;
            }
        } else {
            let limit = member.1 - 1;
            if repeat
                .as_ref()
                .is_some_and(|prev| prev != &(index.to_owned(), limit))
            {
                return None;
            }
            repeat = Some((index.to_owned(), limit));
        }
        let pos = at(t, &dest[2])?;
        if pos < getter + 4 || pos >= end || assignments.insert(pos, p.clone()).is_some() {
            return None;
        }
    }
    if let Some((counter, limit)) = &repeat {
        if tail.iter().filter(|t| t.text == "for").count() != 1 || tail.last()?.text != "}" {
            return None;
        }
        repeated_at = tail.iter().position(|t| t.text == "{")? + getter + 5;
        bound(t, t.get(begin..repeated_at)?, counter, *limit)?;
        if tail.iter().filter(|t| t.text == counter).any(|x| {
            let i = t.binary_search_by_key(&x.start, |t| t.start).unwrap();
            i >= repeated_at
                && t.get(i + 1)
                    .is_some_and(|v| matches!(v.text, "=" | "+" | "-"))
        }) {
            return None;
        }
    } else if tail.iter().any(|t| matches!(t.text, "for" | "{" | "}")) {
        return None;
    }
    if let Some(axis) = &axis {
        if writes_counter(tail, axis) {
            return None;
        }
    }
    for call in calls.iter().filter(|r| {
        r[2] == base[2]
            && r[0]
                .as_u64()
                .is_some_and(|p| p as usize > t[getter].start && (p as usize) < t[end].start)
    }) {
        let name = call[3].as_str()?;
        let i = at(t, &call[0])?;
        if imports.contains(name) || tree["functions"].as_array()?.iter().any(|f| f[2] == name) {
            return None;
        }
        if let Some(native) = kind(name) {
            if words(t.get(i + 1..i + 6)?) != "(DialogLastCreated(),"
                || !matches!(t[i - 1].text, ";" | "{")
            {
                return None;
            }
            children.push(Member {
                kind: native,
                path: None,
                repeated: i >= repeated_at,
                alternate: false,
            });
        } else if name == "DialogLastCreated" {
            kind(t.get(i.checked_sub(2)?)?.text)?;
        } else if name == "DialogControlLastCreated" {
            let last = children.last_mut()?;
            if t[i - 1].text == "=" {
                let child = assignments.remove(&i)?;
                let (ty, _) = expected.remove(&child)?;
                if ty != format!("c_triggerControlType{}", last.kind)
                    || last.path.is_some()
                    || last.repeated != repeat.is_some()
                {
                    return None;
                }
                last.path = Some(child);
            } else if t[i - 1].text != "(" || t.get(i + 3)?.text != "," {
                return None;
            }
        } else if !matches!(
            name,
            "Color"
                | "ColorWithAlpha"
                | "StringToText"
                | "StringExternal"
                | "PlayerGroupAll"
                | "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImageType"
                | "libNtve_gf_SetDialogItemStyle"
                | "DialogControlSetVisible"
                | "DialogControlFadeTransparency"
        ) {
            return None;
        }
    }
    if !expected.is_empty()
        || !assignments.is_empty()
        || children.is_empty()
        || children.len() * repeat.as_ref().map_or(1, |r| r.1) > 128
        || !children.iter().any(|m| m.path.is_none())
    {
        return None;
    }
    Some(Layout {
        owner: path.to_owned(),
        width,
        axis,
        repeat,
        children,
        markers: vec![],
        helper: None,
        seats: None,
        rows: None,
        in_script: false,
    })
}
