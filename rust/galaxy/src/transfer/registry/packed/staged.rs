//! Match each child to the same worker allocation, park and publication.
//! In particular an equivalent constructor from a different PC is not proof.
use super::{
    calls::{endpoints, has, lex, locate},
    workers::{count, Bodies},
};
use crate::{
    keys::binding_key,
    transfer::{Names, Routes},
};
use std::collections::{HashMap, HashSet};

type Check<T> = Result<T, String>;
const IMAGE: &str = "DialogControlCreate";
const LABEL: &str = "libNtve_gf_CreateDialogItemLabel";
const BUTTON: &str = "libNtve_gf_CreateDialogItemButton";

fn native(maker: &str) -> Check<&'static str> {
    match maker {
        IMAGE => Ok("c_triggerControlTypeImage"),
        LABEL => Ok("c_triggerControlTypeLabel"),
        BUTTON => Ok("c_triggerControlTypeButton"),
        _ => Err(format!("Unknown staged child constructor {maker}")),
    }
}
pub type Factory = (String, String, String);
pub type Parents = HashSet<Factory>;
pub type Edge = (String, String, String, String);
pub type Candidate = (usize, String, String, String, Vec<String>);
pub type Route = (String, String, String, String, String);
pub type Selected = (usize, String, Route);

/// Recovery provides construction sites and the compiler provides frame
/// edges. An edge occurring twice has no unique execution to bind to.
pub fn select(
    facts: Vec<Candidate>,
    edges: Vec<Edge>,
    parents: &Routes,
    triggers: &Routes,
    mut occupied: Names,
) -> Vec<Selected> {
    let mut by_child = HashMap::new();
    for (field, owner, trigger, step) in edges {
        by_child
            .entry(field)
            .and_modify(|v| *v = None)
            .or_insert(Some((owner, trigger, step)));
    }
    let mut result = Vec::new();
    for (i, callback, parent, child, makers) in facts {
        let [maker] = makers.as_slice() else { continue };
        let Ok(kind) = native(maker) else { continue };
        let Some(Some((owner, trigger, step))) = by_child.get(&child) else {
            continue;
        };
        if parents.get(&child) != Some(&parent)
            || triggers.get(trigger) != Some(&callback)
            || !occupied.insert(child)
        {
            continue;
        }
        result.push((
            i,
            kind.into(),
            (
                parent,
                trigger.clone(),
                owner.clone(),
                step.clone(),
                maker.clone(),
            ),
        ))
    }
    result
}

#[derive(Default)]
struct Positions {
    prior: Routes,
    placed: Routes,
    defaults: Routes,
}
fn collect<'a, const N: usize>(rows: &'a [String], tag: &str) -> Check<Vec<[&'a str; N]>> {
    rows.iter()
        .filter_map(|row| row.strip_prefix(tag)?.strip_prefix("\t"))
        .map(|s| {
            s.split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| format!("Invalid {tag} row"))
        })
        .collect()
}
type Record<'a> = [&'a str; 7];
impl Positions {
    fn parse(rows: &[String], plans: &[Record]) -> Check<Self> {
        let mut positions = Self::default();
        for (tag, table) in [
            ("PriorPosition49", &mut positions.prior),
            ("StagedPosition49", &mut positions.placed),
        ] {
            for [kind, child, x, y, z] in collect(rows, tag)? {
                if kind != "Control" || table.insert(child.into(), format!("{x},{y},{z}")).is_some()
                {
                    return Err(format!("Invalid {tag} for {child}"));
                }
            }
        }
        for [kind, child, parent] in collect(rows, "StagedDefault49")? {
            if kind != "Control"
                || positions
                    .defaults
                    .insert(child.into(), parent.into())
                    .is_some()
            {
                return Err(format!("Invalid staged default for {child}"));
            }
        }
        let images: HashMap<_, _> = plans
            .iter()
            .filter(|r| r[6] == IMAGE)
            .map(|r| (r[1], r[2]))
            .collect();
        if positions
            .prior
            .keys()
            .any(|k| !positions.defaults.contains_key(k))
            || positions
                .defaults
                .iter()
                .any(|(child, owner)| images.get(child.as_str()) != Some(&owner.as_str()))
            || positions
                .placed
                .keys()
                .any(|k| !images.contains_key(k.as_str()) || positions.defaults.contains_key(k))
            || positions.defaults.len() + positions.placed.len() != images.len()
        {
            return Err("Missing or duplicate staged coordinates".into());
        }
        Ok(positions)
    }

    fn publication(&self, path: &str) -> String {
        let position = |target: &str, coords: &str| {
            format!("UMSX_DialogControlSetPosition({target},PlayerGroupAll(),{coords});")
        };
        let (resumed, direct) = if let Some(coords) = self.prior.get(path) {
            (position(path, coords), position(path, coords))
        } else if let Some(coords) = self.placed.get(path) {
            (
                position("uwHandoffNew", coords),
                position("DialogControlLastCreated()", coords),
            )
        } else {
            (String::new(), String::new())
        };
        format!("if(uwHandoffResume){{{resumed}{path}=uwHandoffNew;uwHandoffResume=false;}}else{{{direct}{path}=DialogControlLastCreated();}}")
    }
}

fn inheritance(words: &[&str], rows: &[String], plans: &[Record]) -> Check<()> {
    let resets = collect::<3>(rows, "StagedInheritance49")?;
    if words.iter().filter(|w| **w == "UMSF49_ResetLabel").count()
        != resets.len() + usize::from(!resets.is_empty())
    {
        return Err("Unmatched staged inheritance bindings".into());
    }
    if resets.is_empty() {
        return Ok(());
    }
    if count(words, galaxy!("StagedInheritance49"))? != 1 {
        return Err("Missing or altered staged inheritance recovery".into());
    }
    let mut seen = HashSet::new();
    for [kind, child, parent] in resets {
        let k = binding_key(child, "Control");
        let call = format!(r#"k="{k}";{child}=UMSF49_ResetLabel(k,{child},{parent});"#);
        if kind!="Control" || !seen.insert(child) || count(words,&call)?!=1
            || !plans.iter().any(|r|r[1]==child && r[2]==parent && r[6]==LABEL)
            || !rows.contains(&format!("DialogLifetime\tDialog\t{parent}\tPrivate constructor, 1 children, explicit absence")){
            return Err(format!("Invalid inherited label recovery {child}"))
        }
    }
    Ok(())
}

fn arguments<'a>(chunk: &'a [&'a str]) -> Option<(&'a [&'a str], &'a [&'a str])> {
    let end = chunk.iter().position(|w| *w == ";")?;
    if end < 2 || chunk[end - 1] != ")" {
        return None;
    }
    Some((&chunk[..end - 1], &chunk[end + 1..]))
}
fn restored(args: &[&str], stores: &[&str], original: &[&str]) -> bool {
    let mut slots = HashMap::new();
    for w in stores.windows(7) {
        if w[0].starts_with("uwData")
            && w[1..5] == ["[", "uwSlot", "]", "="]
            && w[6] == ";"
            && slots.insert(w[0], w[5]).is_some()
        {
            return false;
        }
    }
    let mut expanded = Vec::new();
    let mut pos = 0;
    while pos < args.len() {
        if let Some(&v) = slots.get(args[pos]) {
            if args[pos + 1..].starts_with(&["[", "i", "]"]) {
                expanded.push(v);
                pos += 4;
                continue;
            }
        }
        expanded.push(args[pos]);
        pos += 1;
    }
    expanded == original
}
fn ordered(mut words: &[&str], checks: &[String]) -> Check<bool> {
    for check in checks {
        let Some(at) = locate(words, check)? else {
            return Ok(false);
        };
        words = &words[at + lex(check)?.len()..];
    }
    Ok(true)
}
fn verify_one(index: &Bodies, plan: Record, pos: &Positions) -> Check<()> {
    let [_, path, parent, trigger, owner, step, maker] = plan;
    let worker = index.get(&format!("UMSW_Run{owner}"))?;
    let stage = index.get(&format!("UMSW_StageUI{owner}"))?;
    let guard = format!("if(step=={step}){{");
    if count(stage, &guard)? != 1 {
        return Err(format!("Missing or duplicate replay step for {path}"));
    }
    let Some(offset) = locate(stage, &guard)? else {
        return Err(format!("Missing replay step for {path}"));
    };
    let open = offset + lex(&guard)?.len() - 1;
    let end = endpoints(&stage[1..])?[open - 1] + 1;
    let replay = &stage[open + 1..end];
    let create = format!("UMSX_{maker}({parent},");
    let start = format!("uwHandoffChild[i]=true;uwHandoff[i]={create}");
    let Some(at) = locate(replay, &start)? else {
        return Err(format!("Missing staged constructor for {path}"));
    };
    let Some((saved, after)) = arguments(&replay[at + lex(&start)?.len()..]) else {
        return Err(format!("Missing staged arguments for {path}"));
    };
    if count(replay, &create)? != 1
        || !has(after, "return uwHandoff[i]>0;")?
        || (maker == IMAGE && saved != ["c_triggerControlTypeImage"])
    {
        return Err(format!("Wrong replay constructor for {path}"));
    }
    let park = format!("uwSlot=UMSW_Park({owner},{step},uwDelay,{trigger});");
    let checks = [
        format!("if(uwPc=={step}){{uwHandoffNew=uwHandoff[uwSlot];uwHandoff[uwSlot]=0;"),
        "uwHandoffResume=true;".to_owned(),
        park.clone(),
        "uwHandoff[uwSlot]=uwHandoffNew;uwHandoffChild[uwSlot]=true;".into(),
        pos.publication(path),
    ];
    let prefix = format!("uwHandoffNew={create}");
    let needle = lex(&prefix)?;
    let mut valid = 0;
    for (i, w) in worker.windows(needle.len()).enumerate() {
        if w != needle {
            continue;
        }
        let tail = &worker[i + needle.len()..];
        let end = tail
            .windows(3)
            .position(|w| w[..2] == ["uwHandoffNew", "="] && w[2].starts_with("UMSX_"))
            .unwrap_or(tail.len());
        let Some((original, after)) = arguments(&tail[..end]) else {
            continue;
        };
        let after = after.strip_prefix(&["}"]).unwrap_or(after);
        if !after.starts_with(&["if", "(", "uwPc", "==", step, ")"]) || !ordered(after, &checks)? {
            continue;
        }
        let stored = &after[locate(after, &park)?.ok_or("Missing staged park")?..];
        let stop = stored
            .iter()
            .position(|w| matches!(*w, "UMSW_Sleep" | "uwHandoffResume"))
            .unwrap_or(stored.len());
        if restored(saved, &stored[..stop], original) {
            valid += 1;
        }
    }
    if valid != 1 {
        return Err(format!("Unverified handoff for {path}"));
    }
    Ok(())
}

pub fn verify(words: &[&str], rows: &[String], built: &Parents) -> Check<()> {
    let declared: HashSet<_> = rows
        .iter()
        .filter_map(|row| {
            row.strip_prefix("Supported\tControl\t")
                .filter(|s| s.contains(" Staged worker verified."))?
                .split('\t')
                .next()
        })
        .collect();
    let plans = collect::<7>(rows, "StagedChild49")?;
    if declared.len() != plans.len() || declared != plans.iter().map(|r| r[1]).collect() {
        return Err("Missing or duplicate staged child evidence".into());
    }
    let positions = Positions::parse(rows, &plans)?;
    inheritance(words, rows, &plans)?;
    if plans.is_empty() {
        return Ok(());
    }
    let boolean: HashSet<_> = words
        .windows(3)
        .filter_map(|w| (w[0] == "bool" && w[2] == "(").then_some(w[1]))
        .collect();
    let ends = endpoints(words)?;
    let index = Bodies::new(words, &ends);
    let mut seen = HashSet::new();
    for plan in plans {
        let [role, path, parent, _, owner, step, maker] = plan;
        if !boolean.contains(format!("UMSW_Run{owner}").as_str())
            || !boolean.contains(format!("UMSW_StageUI{owner}").as_str())
            || role != "Control"
            || !built.contains(&(path.into(), parent.into(), native(maker)?.into()))
            || !seen.insert((owner, step))
            || owner.parse::<usize>().is_err()
            || step.parse::<usize>().is_err()
        {
            return Err(format!("Invalid staged control {path}"));
        }
        verify_one(&index, plan, &positions)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spill_requires_a_unique_value() {
        let args = lex("uwDataint1[i],42").unwrap();
        let original = lex("width,42").unwrap();
        for (src, ok) in [
            ("uwDataint1[uwSlot]=width;", true),
            ("uwDataint1[uwSlot]=height;", false),
            ("uwDataint1[uwSlot]=width;uwDataint1[uwSlot]=width;", false),
            ("uwDataint1[other]=width;", false),
        ] {
            assert_eq!(restored(&args, &lex(src).unwrap(), &original), ok)
        }
    }
}
