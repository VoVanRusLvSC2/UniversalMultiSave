//! Verify staged images using complete Galaxy token sequences. A different
//! worker, another array index or an expression in a string is never evidence.
use super::{
    calls::{endpoints, lex, locate},
    workers::{count, rows_of, Bodies},
    CHECK, PREP, RESET, SAVE,
};
use crate::{keys::binding_key, packed::positions, transfer::art};
use std::collections::{BTreeMap, HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;
type Words<'a> = &'a [&'a str];
type Cell<'a> = [&'a str; 6];

fn number(s: &str) -> Result<usize> {
    s.parse::<usize>()
        .ok()
        .filter(|n| n.to_string() == s)
        .ok_or_else(|| format!("Invalid image cell number {s}"))
}

fn once(words: Words, code: &str, message: &str) -> Result<usize> {
    if count(words, code)? != 1 {
        return Err(message.into());
    }
    locate(words, code)?.ok_or_else(|| message.into())
}

fn helpers(words: Words, expected: bool) -> Result<()> {
    let matches = positions(words, &["bool", "UMSF50_CellOwned"]).collect::<Vec<_>>();
    if matches.len() != usize::from(expected) {
        return Err("Image cell inventory mismatch".into());
    }
    if let Some(&start) = matches.first() {
        let template = lex(galaxy!("ImageCell50"))?;
        let routed: Vec<_> = template
            .iter()
            .map(|&word| {
                if word == "DialogControlCreate" {
                    "UMSX_DialogControlCreate"
                } else {
                    word
                }
            })
            .collect();
        if !words[start..].starts_with(&template) && !words[start..].starts_with(&routed) {
            return Err("Modified image cell lifecycle".into());
        }
    }
    Ok(())
}

pub fn verify(words: Words, rows: &[String], packed: bool) -> Result<()> {
    let cells = rows_of::<6>(rows, "ImageCell50")?;
    helpers(words, !cells.is_empty())?;
    let arrays = rows_of::<4>(rows, "ImageArray50")?;
    let orders = rows_of::<4>(rows, "ImageOrder50")?;
    if cells.is_empty() {
        if !arrays.is_empty() || !orders.is_empty() {
            return Err("Missing staged image inventory".into());
        }
        return Ok(());
    }
    let index = Bodies::new(words, &endpoints(words)?);
    let checks = index.get(CHECK)?;
    let prepare = index.get(PREP)?;
    let end = ["UMSX_EndLayout", "(", ")", ";"];
    let at = positions(prepare, &end)
        .next()
        .ok_or("Missing layout completion")?;
    let post = &prepare[at + end.len()..];
    let mut families = BTreeMap::<&str, art::Cells>::new();
    let mut seen = HashSet::new();
    for &[kind, path, cell, parent, owner, step] in &cells {
        let slot = number(cell)?;
        if kind != "Control"
            || !path.ends_with("[i0]")
            || parent.is_empty()
            || number(owner)? == 0
            || number(step)? == 0
            || !seen.insert((path, slot))
        {
            return Err(format!("Invalid image cell route {path}"));
        }
        let limit = if packed {
            Some(resume(&index, path, slot, parent, owner, step)?)
        } else {
            None
        };
        let key = format!("{}_{cell}", binding_key(path, kind));
        let window = binding_key(parent, "Dialog");
        let actual = path.replace("[i0]", &format!("[{cell}]"));
        let error = format!("Unchecked image cell {actual}");
        once(
            checks,
            &format!("if(!UMSF50_CellRecord(\"{key}\",\"{window}\")){{return false;}}"),
            &error,
        )?;
        once(
            post,
            &format!("if(!UMSF50_CellCheck(\"{key}\",{actual},{parent})){{return false;}}"),
            &error,
        )?;
        if let Some(limit) = limit {
            if arrays.iter().any(|r| r[1] == path && r[2] != limit) {
                return Err(format!("Mismatched image index limit {path}"));
            }
        }
        families
            .entry(path)
            .or_default()
            .push((slot, parent.into()));
    }
    let supported: HashSet<_> = rows
        .iter()
        .filter_map(|row| row.strip_prefix("Supported\tControl\t")?.split('\t').next())
        .collect();
    let mut closed = HashMap::new();
    for [role, path, size, empty] in arrays {
        let family = families.get(path).ok_or("Unknown staged image family")?;
        let size = number(size)?;
        let mut hosts = HashSet::new();
        if role != "Control"
            || !supported.contains(path)
            || !matches!(empty, "0" | "c_invalidDialogControlId")
            || closed.insert(path, (size, empty)).is_some()
            || family.iter().any(|(slot, parent)| {
                *slot >= size
                    || !hosts.insert(parent)
                    || !orders.iter().any(|r| {
                        let mut members = r[3].split(',');
                        r[1] == parent
                            && members.clone().any(|m| m == path)
                            && members.all(|m| supported.contains(m))
                    })
            })
        {
            return Err(format!("Incomplete staged image family {path}"));
        }
    }
    for (path, mut family) in families {
        family.sort_unstable();
        let defaults = closed.get(path).copied();
        if defaults.is_none() && supported.contains(path) {
            return Err(format!("Missing staged image family {path}"));
        }
        dispatch(&index, path, &family, defaults, post)?;
    }
    order(&index, rows, &cells, &orders)
}

fn cursor<'a>(body: Words<'a>) -> Result<&'a str> {
    // Bodies includes the opening brace. The first local is the field key.
    body.get(2)
        .copied()
        .ok_or_else(|| "Missing image key variable".into())
}

fn dispatch(
    index: &Bodies,
    path: &str,
    family: &art::Cells,
    defaults: Option<(usize, &str)>,
    post: Words,
) -> Result<()> {
    let key = binding_key(path, "Control");
    for (phase, line) in [SAVE, RESET]
        .into_iter()
        .zip(galaxy!("ImageCellAction50").lines())
    {
        let body = index.get(phase)?;
        let variable = cursor(body)?;
        let mut prefix = format!("{variable}=\"{key}\"+\"_\"+IntToString(i0);");
        if let Some((size, empty)) = defaults {
            let begin = format!("i0=0;while(i0<{size}){{");
            prefix = begin.clone() + &prefix;
            if phase == SAVE {
                prefix.push_str(&art::idle(family, path, path, empty, true));
                let idle = art::idle(family, path, path, empty, false);
                once(
                    post,
                    &(begin + &idle + "i0+=1;}"),
                    &format!("Unchecked idle image slots {path}"),
                )?;
            }
        }
        for (slot, parent) in family.iter().rev() {
            let code = line
                .replace("@cell", &slot.to_string())
                .replace("@image", path)
                .replace("@window", parent);
            for word in lex(&code)? {
                prefix.push(' ');
                prefix.push_str(if word == "k" { variable } else { word });
            }
        }
        let save = phase == SAVE;
        prefix.push_str(&format!(
            "if({path}>0){{UMSX_Control({variable},{path},{save});}}"
        ));
        if defaults.is_some() {
            prefix.push_str("i0+=1;}");
        }
        once(
            body,
            &prefix,
            &format!("Missing image cell dispatch for {path} in {phase}"),
        )?;
    }
    Ok(())
}

fn order(index: &Bodies, rows: &[String], cells: &[Cell], orders: &[[&str; 4]]) -> Result<()> {
    let mut staged = HashMap::new();
    for [_, name, parent, _, owner, step, _] in rows_of(rows, "StagedChild49")? {
        if staged
            .insert((parent, owner, name), number(step)?)
            .is_some()
        {
            return Err(format!("Duplicate staged child {name}"));
        }
    }
    let body = index.get(RESET)?;
    let variable = cursor(body)?;
    let checks = index.get(CHECK)?;
    let mut gates = 0;
    let mut seen = HashSet::new();
    for &[kind, parent, owner, group] in orders {
        let mut matching = cells.iter().filter(|r| r[3] == parent && r[4] == owner);
        let Some(&[_, path, cell, _, _, step]) = matching.next() else {
            return Err(format!("Missing image order owner {parent}"));
        };
        if matching.next().is_some() || kind != "Dialog" || !seen.insert(parent) {
            return Err(format!("Invalid image order owner {parent}"));
        }
        let mut expected: HashSet<_> = staged
            .keys()
            .filter_map(|&(p, w, n)| (p == parent && w == owner).then_some(n))
            .collect();
        if expected.is_empty() || !expected.insert(path) {
            return Err(format!("Incomplete image order {parent}"));
        }
        let mut previous = None;
        let mut last_pc = 0;
        let mut last_pos = None;
        for member in group.split(',') {
            if !expected.remove(member) {
                return Err(format!("Unexpected image order member {member}"));
            }
            let pc = if member == path {
                number(step)?
            } else {
                staged[&(parent, owner, member)]
            };
            let mut key = binding_key(member, "Control");
            let error = format!("Incorrect image restoration order {member}");
            let pos = once(body, &format!("{variable}=\"{key}\""), &error)?;
            if pc <= last_pc || last_pos.is_some_and(|p| pos <= p) {
                return Err(error);
            }
            if member == path {
                key.push('_');
                key.push_str(cell);
            }
            if let Some(prior) = previous {
                let gate = format!("if(!UMSF50_CellOrder(\"{prior}\",\"{key}\")){{return false;}}");
                once(
                    checks,
                    &gate,
                    &format!("Missing image order check {member}"),
                )?;
                gates += 1;
            }
            previous = Some(key);
            last_pc = pc;
            last_pos = Some(pos);
        }
        if !expected.is_empty() {
            return Err(format!("Incomplete image order {parent}"));
        }
    }
    if count(checks, "UMSF50_CellOrder(")? != gates {
        return Err("Unreported image order check".into());
    }
    Ok(())
}

fn resume<'a>(
    index: &Bodies<'a>,
    path: &str,
    cell: usize,
    parent: &str,
    owner: &str,
    step: &str,
) -> Result<&'a str> {
    let stage = index.get(&format!("UMSW_StageUI{owner}"))?;
    let guard = ["if", "(", "step", "==", step, ")", "{", "if", "("];
    let mut starts = positions(stage, &guard);
    let at = starts
        .next()
        .filter(|_| starts.next().is_none())
        .ok_or_else(|| format!("Missing staged image constructor {path}"))?
        + guard.len();
    let body = &stage[at..];
    let slot = *body.first().ok_or("Missing staged image slot")?;
    let suffix = slot
        .strip_prefix("uwDataint")
        .ok_or("Invalid image index variable")?;
    number(suffix)?;
    let bounds = [
        slot, "[", "i", "]", "<", "0", "||", slot, "[", "i", "]", ">=",
    ];
    let limit = *body
        .strip_prefix(bounds.as_slice())
        .and_then(|s| s.first())
        .ok_or_else(|| format!("Missing image bounds {path}"))?;
    if number(limit)? <= cell {
        return Err(format!("Invalid image index guard {path}"));
    }
    let mut valid = false;
    for prefix in ["", "UMSX_"] {
        let expected=format!("{slot}[i]<0||{slot}[i]>={limit}||{slot}[i]!={cell}||{parent}<=0){{return false;}}uwHandoffChild[i]=true;uwHandoff[i]={prefix}DialogControlCreate({parent},c_triggerControlTypeImage);return uwHandoff[i]>0;}}");
        valid |= body.starts_with(&lex(&expected)?);
    }
    if !valid {
        return Err(format!("Wrong staged image constructor {path}"));
    }
    let gate = galaxy!("CheckHandoffIndex")
        .replace("@owner", owner)
        .replace("@step", step)
        .replace("@slot", &format!("int{suffix}"))
        .replace("@limit", limit)
        .replace("@expected", &cell.to_string());
    once(
        index.get("UMSW_Validate")?,
        &gate,
        &format!("Missing saved image index validation {path}"),
    )?;
    let worker = index.get(&format!("UMSW_Run{owner}"))?;
    let error = format!("Missing image handoff {path}");
    let park = once(worker, &format!("uwSlot=UMSW_Park({owner},{step},"), &error)?;
    let phase = ["if", "(", "uwPc", "==", step, ")", "{"];
    let before = &worker[..park];
    let begin = positions(before, &phase).last().ok_or(&error)? + phase.len();
    if !before[begin..].starts_with(&lex("uwHandoffNew=uwHandoff[uwSlot];")?) {
        return Err(error);
    }
    let tail = &worker[park..];
    let sleep = locate(tail, "UMSW_Sleep(")?.ok_or(&error)?;
    let capture = &tail[..sleep];
    let start = once(capture, &format!("{slot}[uwSlot]="), &error)? + 5;
    let local = *capture.get(start).ok_or(&error)?;
    if capture.get(start + 1) != Some(&";")
        || !local.starts_with(|c: char| c == '_' || c.is_alphabetic())
        || !local.chars().all(|c| c == '_' || c.is_alphanumeric())
    {
        return Err(error);
    }
    once(capture, "uwHandoff[uwSlot]=uwHandoffNew;", &error)?;
    let after = &tail[sleep..];
    let after = &after[..locate(after, "uwSlot=UMSW_Park(")?.unwrap_or(after.len())];
    let target = path.replace("[i0]", &format!("[{local}]"));
    let error = format!("Broken resumed image destination {path}");
    once(
        after,
        &format!("{target}=uwHandoffNew;uwHandoffResume=false;"),
        &error,
    )?;
    once(
        after,
        &format!("{target}=DialogControlLastCreated();"),
        &error,
    )?;
    Ok(limit)
}
