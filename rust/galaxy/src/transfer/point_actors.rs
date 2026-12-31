//! Close a constant point actor's script lifetime independently of the
//! animation played by its asset. One and the same journal cell must own
//! creation, explicit destruction, repaint and the mapped handle.
use super::{
    handles::{once, Tree},
    lifecycle::Hooks,
};
use crate::{
    field_schema::{Schema, Value},
    keys::binding_key,
    packed::{positions, tokens, Words},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

#[cfg(test)]
mod tests;
const PARTIAL: &str = "Observed actor templates and destruction. Animation phase is estimated.";
const FULL:&str="Observed actor templates and destruction. Closed point actor references. Journal identity, absence, release and replayed handles checked.";
const ESTIMATE: &str =
    "Rendered animation phase and asset-internal lifetime have no native readback.";
const CAPTURE: &str = "if (!UMSF62_PointActors(0)) { return false; }";
const PREFLIGHT: &str = "if (!UMSF62_PointActors(1)) { return false; }";
const INSTALL: &str = r#"UMSX_Bind(18,TriggerCreate("UMSF62_Rebound"));"#;

#[derive(Debug, Default, PartialEq)]
struct Slot {
    owner: String,
    token: String,
    factory: String,
    released: bool,
}

type Cells = BTreeMap<String, Slot>;
type Groups = BTreeMap<String, Cells>;

fn simple_index(w: Words) -> bool {
    matches!(w,[n] if n.parse::<u32>().is_ok_and(|i|i<64 && i.to_string()==*n))
}
fn literal(v: &str) -> bool {
    v.len() == 18
        && v.starts_with('"')
        && v.ends_with('"')
        && v.as_bytes()[1..17].iter().all(u8::is_ascii_hexdigit)
}

fn proof(tree: &Tree, path: &str, skip: &[Range<usize>], repaint: Words) -> Option<Cells> {
    let w = tree.w;
    let uses = tree.uses(path, "actor", skip, simple_index)?;
    let mut cells = Cells::new();
    let mut consumed = 0;
    for &(i, j) in &uses {
        if i < 2 || i < consumed {
            continue;
        }
        let field = w[i..j].concat();
        let slot = cells.entry(field.clone()).or_default();
        let rest = &w[j..];
        if let ["=", "libNtve_gf_ActorLastCreated", "(", ")", ";", "UMSX_Observe", "(", owner, ",", token, ")", ";", ..] =
            rest
        {
            let [.., ";" | "{" | "}", "libNtve_gf_CreateActorAtPoint", "(", asset, ",", "PointFromId", "(", point, ")", ")", ";"] =
                &w[..i]
            else {
                return None;
            };
            if !literal(owner)
                || !literal(token)
                || !slot.token.is_empty()
                || !asset.starts_with('"')
                || asset.len() <= 2
                || point.parse::<i32>().is_err()
                || positions(w, &[token]).count() != 1 && !tree.packed
            {
                return None;
            }
            let command = w[i - 10..j + 5].join(" ");
            once(
                repaint,
                &format!("if(key=={token}){{{command} matched=true;}}"),
            )
            .ok()?;
            slot.token = token.to_string();
            slot.factory = command;
            if !slot.owner.is_empty() && slot.owner != *owner {
                return None;
            }
            slot.owner = owner.to_string();
        } else {
            // Skip the other two uses only when the guard, send, clear and
            // absence observation belong to exactly this one field.
            if w[i - 2..i] != ["if", "("] {
                return None;
            }
            let drop =
                format!(r#"if({field}!=null){{ActorSend({field},"Destroy");{field}=null;}}"#);
            let statement = tokens(&drop).ok()?;
            let k = i - 2 + statement.len();
            if !w[i - 2..].starts_with(&statement) {
                return None;
            }
            let ["UMSX_Observe", "(", owner, ",", "\"absent\"", ")", ";", ..] = &w[k..] else {
                return None;
            };
            if slot.released || !literal(owner) || (!slot.owner.is_empty() && slot.owner != *owner)
            {
                return None;
            }
            once(repaint, &drop).ok()?;
            slot.owner = owner.to_string();
            slot.released = true;
            consumed = k + 7;
        }
    }
    let mut owners = BTreeSet::new();
    for slot in cells.values() {
        if !slot.released
            || slot.token.is_empty()
            || !owners.insert(&slot.owner)
            || positions(w, &["UMSX_Observe", "(", slot.owner.as_str()]).count() != 2
        {
            return None;
        }
    }
    (!cells.is_empty()).then_some(cells)
}

fn receipt(path: &str, field: &str, slot: &Slot) -> String {
    format!(
        "PointActor62\tactor\t{path}\t{field}\t{}\t{}\t{}",
        slot.owner, slot.token, slot.factory
    )
}
fn module(groups: &Groups) -> String {
    let mut calls = Vec::new();
    for (field, slot) in groups.values().flat_map(|cells| cells.iter()) {
        let key = binding_key(field, "actor");
        calls.push(format!(
            r#"    if (!UMSF62_PointSlot(phase,"{key}Point62",{},{},{field})) {{ return false; }}"#,
            slot.owner, slot.token
        ));
    }
    galaxy!("PointActors62").replace("@checks", &calls.join("\n"))
}

pub fn plan<'a>(
    sources: impl Iterator<Item = &'a str>,
    repaint: &str,
    rows: &mut Vec<String>,
    schema: &mut Schema,
    checks: &mut Vec<String>,
    hooks: &mut Hooks,
) -> Result<Option<String>, String> {
    let pending = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let (p, reason) = r.strip_prefix("Partial\tactor\t")?.split_once('\t')?;
            (reason == PARTIAL).then_some((i, p.to_owned()))
        })
        .collect::<Vec<_>>();
    if pending.is_empty() {
        return Ok(None);
    }
    let mut flat = Vec::new();
    for source in sources {
        flat.extend(tokens(source.trim_start_matches('\u{feff}'))?);
    }
    let tree = Tree::new(&flat, false)?;
    let replay = tokens(repaint)?;
    let mut groups = Groups::new();
    for (i, path) in pending {
        let Some(cells) = proof(&tree, &path, &[], &replay) else {
            continue;
        };
        for (field, slot) in &cells {
            let row = receipt(&path, field, slot);
            schema.add("point-actor-62", &[Value::Text(row.clone())]);
            rows.push(row);
        }
        rows[i] = format!("Supported\tactor\t{path}\t{FULL}");
        rows.push(format!("EstimatedVisual\tactor\t{path}\t{ESTIMATE}"));
        groups.insert(path, cells);
    }
    if groups.is_empty() {
        return Ok(None);
    }
    checks.push(format!("    {PREFLIGHT}"));
    for (stage, call) in [("capture", CAPTURE), ("install", INSTALL)] {
        hooks.entry(stage.into()).or_default().push(call.into());
    }
    Ok(Some(module(&groups)))
}

fn body(tree: &Tree, name: &str) -> Result<Range<usize>, String> {
    let i = once(
        tree.w,
        &format!("bool {name}(bool testConds,bool runActions){{"),
    )?
    .end - 1;
    Ok(i..tree.pairs[i] + 1)
}

pub fn verify<'a>(
    words: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let fields = rows
        .iter()
        .filter_map(|r| {
            let (p, s) = r.strip_prefix("Supported\tactor\t")?.split_once('\t')?;
            (s == FULL).then_some(p)
        })
        .collect::<Vec<_>>();
    let records = rows
        .iter()
        .filter(|r| r.starts_with("PointActor62\t"))
        .collect::<Vec<_>>();
    if fields.is_empty() && records.is_empty() && !words.contains(&"UMSF62_PointActors") {
        return Ok(());
    }
    if fields.is_empty() {
        return Err("Unreported point actor replay".into());
    }
    let mut all = words.to_vec();
    for inc in includes {
        all.extend(tokens(inc.trim_start_matches('\u{feff}'))?);
    }
    let tree = Tree::new(&all, true)?;
    let replay = body(&tree, "UMSX_Repaint")?;
    let a = once(&all, "bool UMSF62_PointActors(int phase){")?;
    let transfer = a.start..tree.pairs[a.end - 1] + 1;
    let omit = [replay.clone(), transfer];
    let mut groups = Groups::new();
    let mut expected = BTreeSet::new();
    for path in fields {
        let cells = proof(&tree, path, &omit, &all[replay.clone()])
            .ok_or_else(|| format!("Unverified actor lifecycle {path}"))?;
        if !rows.contains(&format!("EstimatedVisual\tactor\t{path}\t{ESTIMATE}")) {
            return Err(format!("Missing animation limitation {path}"));
        }
        for (field, slot) in &cells {
            expected.insert(receipt(path, field, slot));
        }
        if groups.insert(path.to_owned(), cells).is_some() {
            return Err(format!("Repeated actor family {path}"));
        }
    }
    if expected.len() != records.len() || records.iter().any(|r| !expected.remove(*r)) {
        return Err("Changed point actor journal receipt".into());
    }
    let src = module(&groups);
    if once(&all, &src).is_err() {
        once(
            &all,
            &crate::presentation::rewrite(&src, crate::presentation::Pass::Table)?,
        )?;
    }
    for (phase, call) in [
        ("UMS_AutoCapture", CAPTURE),
        ("UMS_AutoCapture", "UMSX_SavePresentation();"),
        ("UMS_AutoCheckFields", PREFLIGHT),
    ] {
        let bounds = body(&tree, phase)?;
        let at = once(&all, call)?;
        if !bounds.contains(&at.start) {
            return Err(format!("Missing actor check in {phase}"));
        }
    }
    once(&all, INSTALL)?;
    once(&all, r#"UMSX_Bind(17,TriggerCreate("UMSX_Repaint"));"#)?;
    once(
        &all[replay],
        "n=UMSX_LoadPresentation(); while(i<n){key=UMSX_Read(i);matched=false;",
    )?;
    Ok(())
}
