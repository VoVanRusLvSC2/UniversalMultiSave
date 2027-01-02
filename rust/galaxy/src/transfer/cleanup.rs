//! Cleanup-only actor arrays have no observable identity once destroyed.
//! Check every use before clearing a slot, including reads in lifted workers.
//! A copied reference, identity test or dynamic index keeps the normal codec.
mod attachments;
mod choice;
mod masks;
mod points;
mod pool;
mod shared;
pub const MASK_POINT: u8 = 13;
pub const CHOICE: u8 = 12;
pub const POOL: u8 = 25;
pub const POOL_VERDICT: &str =
    "Model pool. Point or unit attachment, worker alias, journal and shared release checked.";
pub const CHOICE_VERDICT:&str="Conditional point actor. Invocation-local constructor, last-created identity, transforms and immediate release checked.";
pub const MASK_MODEL: u8 = 14;
pub const MASK_CODE: &str = galaxy!("AudienceState113");
pub const MASK_VERDICT: &str =
    "Audience actor. Factory, logical presence, release and mapped show/hide decisions checked.";
pub const MASK_ESTIMATE: &str =
    "Per-player signals replayed. Native rendering and animation phase have no readback.";
pub const POINT_HISTORY: u8 = 11;
pub const POINT_CODE: &str = galaxy!("PointHistory112");
pub const POINT_VERDICT:&str="Point actor array. Publication order, surviving generations, nulls, transforms and current binding checked.";
pub const POINT_ESTIMATE: &str =
    "Animation playback phase and asset-internal retirement have no native readback.";
/// A separate wire contract from an explicitly released kind-5 model.
pub const ATTACHED: u8 = 15;
pub const ATTACHED_CODE: &str = galaxy!("AttachedModels65");
pub const SHARED_CODE: &str = galaxy!("SharedActors63");
use super::{
    handles::{ident, once, Tree},
    pipeline::Field,
    Phase, Plan,
};
use crate::{
    frames::registrations::patch,
    packed::{tokens, Words},
};
use std::{collections::BTreeMap, ops::Range};

pub const TAG: &str = "CleanupActor58\tactor\t";
pub const CODE: &str = galaxy!("CleanupActors58");
const END: &str = "UMSV58_End";
const KILL: &str = "UMSV47_libNtve_gf_KillModel";
const END_MODEL: &str = "UMSV58_EndModel";
const SEND: &str = "UMSV47_ActorSend";
const LAST: &str = "libNtve_gf_ActorLastCreated";

fn index(w: Words) -> bool {
    match w {
        [s] => ident(s) || s.parse::<usize>().is_ok(),
        [base, ".", member] => ident(base) && ident(member),
        _ => false,
    }
}

// A unit owner may be used as an index only on the explicit-clear path.
// There we retain the original expressions and their evaluation count.
fn tracked_index(w: Words) -> bool {
    index(w)
        || w == ["EventPlayer", "(", ")"]
        || matches!(w, ["UnitGetOwner", "(", unit, ")"] if ident(unit))
}

fn static_transform(message: &str) -> bool {
    let Some(command) = message.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return false;
    };
    let Some((op, values)) = command.split_once(' ') else {
        return false;
    };
    match op {
        "SetTintColor" => {
            let mut rgb = values.split(',');
            (0..3).all(|_| rgb.next().is_some_and(|s| s.parse::<u8>().is_ok()))
                && rgb.next().is_none()
        }
        "SetHeight" => values.parse::<f64>().is_ok_and(f64::is_finite),
        "SetScale" => values
            .parse::<f64>()
            .is_ok_and(|v| v.is_finite() && v > 0.0),
        _ => false,
    }
}

fn transform(args: Words) -> bool {
    if let [msg] = args {
        return static_transform(msg);
    }
    let [name, "(", numbers @ .., ")"] = args else {
        return false;
    };
    let count = match *name {
        "libNtve_gf_SetHeight" => 1,
        "libNtve_gf_SetScale" => 4,
        "libNtve_gf_SetRotation" => 6,
        _ => return false,
    };
    let mut parts = numbers.split(|v| *v == ",");
    (0..count).all(|_| matches!(parts.next(), Some([n] | ["-", n]) if n.parse::<f64>().is_ok_and(f64::is_finite))) && parts.next().is_none()
}

// Walk backwards through immediate transforms of the same last-created
// actor. Do not follow a cursor over a branch, a helper, or a yield.
fn factory(tree: &Tree, mut pos: usize) -> Option<u8> {
    let w = tree.w;
    loop {
        if pos < 3 || w[pos - 2..pos] != [")", ";"] {
            return None;
        }
        let open = tree.pairs[pos - 2];
        if open < 2 || !matches!(w[open - 2], "{" | ";" | "}") {
            return None;
        }
        let args = &w[open + 1..pos - 2];
        match w[open - 1] {
            "UMSV47_libNtve_gf_PlayAnimation" => {
                let [LAST, "(", ")", ",", "c_animNameDefault", ",", props, ",", "c_animFlagPlayForever", ",", "c_animTimeDefault"] =
                    args
                else {
                    return None;
                };
                if !props.starts_with('"') || props.len() < 3 {
                    return None;
                }
                pos = open - 1;
            }
            SEND => {
                let [LAST, "(", ")", ",", message @ ..] = args else {
                    return None;
                };
                if !transform(message) {
                    return None;
                }
                pos = open - 1;
            }
            name => {
                if let [host, ",", link, ",", socket] = args {
                    if ident(host)
                        && [link, socket]
                            .iter()
                            .all(|v| v.starts_with('"') && v.len() > 2)
                    {
                        match name {
                            "UMSV47_libNtve_gf_AttachActorToUnit" => return Some(4),
                            "UMSV47_libNtve_gf_AttachModelToUnit" => return Some(5),
                            _ => {}
                        }
                    }
                }
                let [link, ",", point @ ..] = args else {
                    return None;
                };
                if !link.starts_with('"') || link.len() < 3 || point.is_empty() {
                    return None;
                }
                return match name {
                    "UMSV47_libNtve_gf_CreateActorAtPoint" => Some(1),
                    "UMSV47_libNtve_gf_CreateModelAtPoint" => Some(2),
                    _ => None,
                };
            }
        }
    }
}

struct Proof {
    publications: Vec<(Range<usize>, String)>,
    kind: u8,
    writes: usize,
    explicit: usize,
    // Token index of each callee and the side-effect-free lvalue to clear.
    releases: Vec<(usize, String)>,
    models: Vec<(usize, String)>,
    workers: Vec<shared::Worker>,
}
impl Proof {
    fn line(&self, path: &str, width: &str) -> String {
        let mut line = format!(
            "{TAG}{path}\t{width}\t{}\t{}\t{}",
            self.kind,
            shared::signature(self.writes, &self.workers),
            self.releases.len() + self.explicit
        );
        if !self.models.is_empty() {
            line.push_str(&format!("\tKillModel:{}", self.models.len()));
        }
        line
    }
}

fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    cleanup(tree, path, skip)
        .or_else(|| attachments::prove(tree, path, skip))
        .or_else(|| points::prove(tree, path, skip))
        .or_else(|| masks::prove(tree, path, skip))
        .or_else(|| choice::prove(tree, path, skip))
        .or_else(|| pool::prove(tree, path, skip))
}

fn cleanup(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    let w = tree.w;
    let mut uses = tree.uses(path, "actor", skip, tracked_index)?.into_iter();
    let mut workers = vec![];
    let mut kind = None;
    let mut writes = 0;
    let mut releases = vec![];
    let mut models = vec![];
    let mut explicit = 0;
    let mut needs_clear = false;
    while let Some((i, end)) = uses.next() {
        if w[i - 1] == "(" && matches!(w.get(end..end + 3), Some(["==" | "!=", "null", ")"])) {
            needs_clear = true;
            continue;
        }
        if w.get(end..end + 5) == Some(&["=", LAST, "(", ")", ";"]) {
            let k = if let Some(k) = factory(tree, i) {
                k
            } else {
                let worker = shared::worker(tree, i, end)?;
                if tree.packed {
                    for expected in &worker.finish_refs {
                        if uses.next()? != *expected {
                            return None;
                        }
                    }
                }
                workers.push(worker);
                2
            };
            if kind.replace(k).is_some_and(|prior| prior != k) {
                return None;
            }
            writes += 1;
            continue;
        }
        // Default-channel loops and their cancellation are journaled by ActorOwners.
        // Never replay one-shot animations, which may have already finished.
        if i >= 3
            && matches!(w[i - 3], "{" | "}" | ";")
            && w[i - 2..i] == ["UMSV47_libNtve_gf_PlayAnimation", "("]
        {
            if !matches!(w.get(end..end+10),Some([",","c_animNameDefault",",",props,",","c_animFlagPlayForever"|"c_animFlagNonLooping",",","c_animTimeDefault",")",";"]) if props.starts_with('"') && props.len()>2)
            {
                return None;
            }
            continue;
        }
        let direct = i >= 3
            && matches!(w[i - 3], "{" | "}" | ";")
            && matches!(&w[i - 2..i], [SEND | KILL, "("]);
        let (call, after) = if tree.packed && !direct {
            let (rhs, after) = uses.next()?;
            if !matches!(w[i - 1], "{" | "}" | ";")
                || rhs != end + 3
                || !matches!(&w[end..rhs], ["=", END | shared::DETACH | END_MODEL, "("])
                || w[i..end] != w[rhs..after]
            {
                return None;
            }
            (end + 1, after)
        } else {
            if !direct {
                return None;
            }
            (i - 2, end)
        };
        let close = tree.pairs[call + 1];
        if matches!(w[call], KILL | END_MODEL) {
            // A generated clear must be a complete statement on the same
            // stable lvalue. Do not duplicate computed indices or clear a
            // field whose nullness or identity is observed.
            if w[call] != if tree.packed { END_MODEL } else { KILL }
                || after != close
                || w.get(close + 1) != Some(&";")
                || w[i..end].contains(&"(")
            {
                return None;
            }
            models.push((call, w[i..end].concat()));
            continue;
        }
        if after >= close
            || w.get(close + 1) != Some(&";")
            || !matches!(
                &w[after..close],
                [",", "\"Destroy Immediate\"" | "\"Destroy\""]
                    | [",", "libNtve_gf_Destroy", "(", ")"]
            )
        {
            return None;
        }
        // Never introduce an earlier clear if the map observes nullness.
        // Consume an existing clear only for the identical, adjacent lvalue.
        if direct {
            let next = close + 2;
            let eq = next + end - i;
            if w.get(next..eq) == Some(&w[i..end]) && w.get(eq..eq + 3) == Some(&["=", "null", ";"])
            {
                if uses.next()? != (next, eq) {
                    return None;
                }
                explicit += 1;
                continue;
            }
            if tree.packed {
                return None;
            }
        }
        if w[i..end].contains(&"(") {
            return None;
        }
        releases.push((call, w[i..end].concat()));
    }
    if !models.is_empty()
        && (kind != Some(2)
            || !workers.is_empty()
            || needs_clear
            || !releases.is_empty()
            || explicit != 0)
    {
        return None;
    }
    if (releases.is_empty() && models.is_empty() && explicit == 0)
        || (needs_clear && !releases.is_empty())
    {
        return None;
    }
    if matches!(kind, Some(4 | 5)) && !releases.is_empty() {
        return None;
    }
    if !workers.is_empty() && (explicit > 0 || workers.len() != writes) {
        return None;
    }
    if tree.packed
        && releases.iter().any(|(i, _)| {
            w[*i]
                != if workers.is_empty() {
                    END
                } else {
                    shared::DETACH
                }
        })
    {
        return None;
    }
    Some(Proof {
        publications: vec![],
        workers,
        kind: kind?,
        writes,
        explicit,
        releases,
        models,
    })
}

pub fn lower(
    fields: &[Field],
    tracked: &[String],
    conditional: &[String],
    docs: &mut [&mut String],
) -> Result<BTreeMap<String, (u8, String)>, String> {
    let mut result = BTreeMap::new();
    if tracked.is_empty() && conditional.is_empty() {
        return Ok(result);
    }
    let mut edits = vec![vec![]; docs.len()];
    let mut owners = std::collections::BTreeSet::new();
    let mut changes = vec![];
    let mut w = vec![];
    let mut locations = vec![];
    for (doc, s) in docs.iter().enumerate() {
        for t in crate::tokens(s.as_str().trim_start_matches('\u{feff}')) {
            let t = t.map_err(|e| e.to_string())?;
            let bom = usize::from(s.starts_with('\u{feff}'));
            locations.push((doc, t.start + bom, t.end + bom));
            w.push(t.text);
        }
    }
    if !w.contains(&END) {
        return Ok(result);
    }
    let tree = Tree::new(&w, false)?;
    for f in fields.iter().filter(|f| f.kind == "actor") {
        let path = &f.path;
        let width = match f.axes.as_slice() {
            [] if !path.contains('[') => "-",
            [(axis, width)]
                if axis == "i0" && path.matches('[').count() == 1 && path.contains("[i0]") =>
            {
                width.as_str()
            }
            _ => continue,
        };
        let family = path.replace("[i0]", "[]");
        let evidence = if conditional.contains(&family) {
            choice::prove(&tree, path, &[])
        } else if tracked.contains(&family) {
            prove(&tree, path, &[])
        } else {
            None
        };
        let Some(p) = evidence else {
            continue;
        };
        if !path.ends_with("[i0]") && p.models.is_empty() && !matches!(p.kind, CHOICE | POOL) {
            continue;
        }
        result.insert(path.clone(), (p.kind, p.line(path, width)));
        changes.extend(p.publications);
        let end = if p.workers.is_empty() {
            END
        } else {
            shared::DETACH
        };
        for (i, lvalue) in p.releases {
            changes.push((i..i + 1, format!("{lvalue}={end}")));
        }
        for (i, lvalue) in p.models {
            changes.push((i..i + 1, format!("{lvalue}={END_MODEL}")));
        }
        for worker in p.workers {
            if !owners.insert(worker.owner) {
                return Err("Overlapping actor frame transfers".into());
            }
            changes.extend(worker.changes);
        }
    }
    changes.extend(shared::hooks(&tree, &owners)?);
    let mut observation = String::new();
    if result.values().any(|(kind, _)| *kind == POOL) {
        observation.push_str(pool::OBSERVE);
    }
    if result.values().any(|(kind, _)| *kind == CHOICE) {
        if w.contains(&choice::LOCAL) {
            return Err("Actor factory local collision".into());
        }
        observation.push_str(choice::OBSERVE);
    }
    if result.values().any(|(kind, _)| *kind == POINT_HISTORY) {
        observation.push_str(points::OBSERVE);
    }
    if result
        .values()
        .any(|(kind, _)| matches!(*kind, MASK_POINT | MASK_MODEL))
    {
        observation.push_str(masks::OBSERVE);
    }
    if !observation.is_empty() {
        let body = once(&w, galaxy!("ActorOwners"))?;
        let (doc, _, end) = locations[body.end - 1];
        edits[doc].push((end, end, format!("\n{observation}\n")));
    }
    for (r, code) in changes {
        let (doc, start, _) = locations[r.start];
        let (last, _, end) = locations[r.end - 1];
        if doc != last {
            return Err("Actor transfer crosses module boundary".into());
        }
        edits[doc].push((start, end, code));
    }
    for (src, edits) in docs.iter_mut().zip(edits) {
        if !edits.is_empty() {
            **src = patch(src, edits)?;
        }
    }
    Ok(result)
}

pub fn verify<'a>(
    words: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let proofs = rows
        .iter()
        .filter_map(|s| s.strip_prefix(TAG))
        .collect::<Vec<_>>();
    let mounted = words.iter().filter(|&&s| s == "UMSV65_Capture").count();
    let history = words.iter().filter(|&&s| s == "UMSV112_Capture").count();
    let masked = words.iter().filter(|&&s| s == "UMSV113_Capture").count();
    if proofs.is_empty()
        && mounted == 0
        && history == 0
        && !words.iter().any(|s| {
            s.starts_with("UMSV112_")
                || s.starts_with("UMSV113_")
                || s.starts_with("UMSV114_")
                || s.starts_with("UMSV115_")
        })
        && !words.contains(&"UMSV58_Capture")
        && !words.contains(&"UMSV63_Owner")
    {
        return Ok(());
    }
    if mounted > 0 {
        once(words, ATTACHED_CODE)?;
    }
    if proofs.is_empty()
        || words.iter().filter(|&&s| s == "UMSV58_Capture").count()
            + mounted.saturating_sub(1)
            + history.saturating_sub(1)
            + masked.saturating_sub(1)
            != proofs.len()
                + 1
                + usize::from(words.contains(&"UMSV63_Owner"))
                + usize::from(masked > 0)
    {
        return Err("Missing or orphaned effect capture".into());
    }
    once(words, CODE)?;
    once(words, galaxy!("ActorState"))?;
    let mut all = words.to_vec();
    for file in includes {
        all.extend(tokens(file.trim_start_matches('\u{feff}'))?)
    }
    once(&all, galaxy!("ActorOwners"))?;
    if masked > 0 {
        once(&all, masks::OBSERVE)?;
        once(words, MASK_CODE)?;
    } else if all.iter().any(|s| s.starts_with("UMSV113_")) {
        return Err("Missing actor audience proof".into());
    }
    if history > 0 {
        once(&all, points::OBSERVE)?;
        once(words, POINT_CODE)?;
    } else if all.iter().any(|s| s.starts_with("UMSV112_")) {
        return Err("Missing point actor generation proof".into());
    }
    let tree = Tree::new(&all, true)?;
    let mut plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut owners = std::collections::BTreeSet::new();
    let mut shared_releases = 0;
    let mut releases = 0;
    let mut models = 0;
    let mut publications = 0;
    let mut point_sites = 0;
    let mut point_fields = 0;
    let mut audience_fields = 0;
    let mut audience_edits = 0;
    let mut choice_writes = 0;
    let mut choice_calls = 0;
    let mut pool_calls = 0;
    let mut finishes = 0;
    for proof in proofs {
        let cols = proof.split('\t').collect::<Vec<_>>();
        let &[path, width, kind, _, _, ..] = cols.as_slice() else {
            return Err("Invalid effect proof".into());
        };
        let axes = match width {
            "-" if !path.contains('[') => vec![],
            n if n.parse::<usize>().is_ok_and(|v| v > 0)
                && path.matches('[').count() == 1
                && path.contains("[i0]") =>
            {
                vec![("i0".into(), width.into())]
            }
            _ => return Err(format!("Invalid effect axis {path}")),
        };
        let k = kind.parse::<u8>().map_err(|e| e.to_string())?;
        if !matches!(
            k,
            1 | 2 | 4 | 5 | ATTACHED | POINT_HISTORY | MASK_POINT | MASK_MODEL | CHOICE | POOL
        ) || !plan.visual_paths.insert(path.replace("[i0]", "[]"))
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tactor\t{path}\t")))
        {
            return Err(format!("Conflicting effect proof {path}"));
        }
        plan.cleanup_actors.insert(path.into(), k);
        let mut skip = vec![];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan.row(path, "actor", axes.clone(), phase)?;
            let stmt = plan.statement(&row)?;
            let mut lines = row.begin();
            lines.extend(row.finish(&stmt.code)?);
            skip.push(once(words, &lines.join("\n"))?);
            if row.save() {
                once(words, &stmt.checks.join("\n"))?;
            }
        }
        let p = prove(&tree, path, &skip)
            .ok_or_else(|| format!("Untracked use of cleanup effect {path}"))?;
        if p.line(path, width) != format!("{TAG}{proof}")
            || (!path.ends_with("[i0]") && p.models.is_empty() && !matches!(k, CHOICE | POOL))
        {
            return Err(format!("Changed cleanup lifetime {path}"));
        }
        models += p.models.len();
        if k == POINT_HISTORY {
            if !rows.contains(&format!("Supported\tactor\t{path}\t{POINT_VERDICT}"))
                || !rows.contains(&format!("EstimatedVisual\tactor\t{path}\t{POINT_ESTIMATE}"))
            {
                return Err(format!("Missing point actor audit {path}"));
            }
            point_sites += p.publications.len();
            point_fields += 1;
        } else if matches!(k, MASK_POINT | MASK_MODEL) {
            if !rows.contains(&format!("Supported\tactor\t{path}\t{MASK_VERDICT}"))
                || !rows.contains(&format!("EstimatedVisual\tactor\t{path}\t{MASK_ESTIMATE}"))
            {
                return Err(format!("Missing actor audience audit {path}"));
            }
            audience_fields += 1;
            audience_edits += p.publications.len();
        } else if k == CHOICE {
            if !rows.contains(&format!("Supported\tactor\t{path}\t{CHOICE_VERDICT}"))
                || !rows.contains(&format!("EstimatedVisual\tactor\t{path}\t{POINT_ESTIMATE}"))
            {
                return Err(format!("Missing conditional actor audit {path}"));
            }
            choice_writes += p.writes;
            choice_calls += p.publications.len() - p.writes;
        } else if k == POOL {
            if !rows.contains(&format!("Supported\tactor\t{path}\t{POOL_VERDICT}"))
                || !rows.contains(&format!("EstimatedVisual\tactor\t{path}\t{POINT_ESTIMATE}"))
            {
                return Err(format!("Missing shared model pool audit {path}"));
            }
            pool_calls += p.publications.len();
        } else {
            publications += p.publications.len();
        }
        if p.workers.is_empty() {
            releases += p.releases.len();
        } else {
            shared_releases += p.releases.len();
            if k != POOL {
                finishes += p.workers.len();
            }
            for worker in p.workers {
                if !owners.insert(worker.owner) {
                    return Err("Duplicate worker actor receipt".into());
                }
            }
        }
    }
    shared::hooks(&tree, &owners)?;
    if pool_calls > 0 {
        once(&all, pool::OBSERVE)?;
    }
    if all.iter().filter(|s| s.starts_with("UMSV115_")).count()
        != pool_calls + 2 * usize::from(pool_calls > 0)
    {
        return Err("Unreported model pool operation".into());
    }
    if choice_writes > 0 {
        once(&all, choice::OBSERVE)?;
        if all.iter().filter(|&&s| s == choice::LOCAL).count() != choice_calls * 2
            || all.iter().filter(|&&s| s == choice::CHOOSE).count() != choice_writes + 1
            || all.iter().filter(|s| s.starts_with("UMSV114_")).count() != choice_calls + 2
        {
            return Err("Unreported conditional actor invocation".into());
        }
    } else if all.iter().any(|s| s.starts_with("UMSV114_")) {
        return Err("Missing conditional actor proof".into());
    }
    if masked != audience_fields + usize::from(audience_fields > 0)
        || (masked > 0
            && masks::calls(&all)
                != audience_edits
                    + masks::calls(&tokens(masks::OBSERVE)?)
                    + masks::calls(&tokens(MASK_CODE)?))
    {
        return Err("Unreported audience operation".into());
    }
    if history != point_fields + usize::from(point_fields > 0)
        || all.iter().filter(|&&s| s == points::PUBLISH).count()
            != point_sites + usize::from(point_fields > 0)
    {
        return Err("Unreported point actor generation".into());
    }
    if all.iter().filter(|&&s| s == attachments::PUBLISH).count() != publications + 1 {
        return Err("Unreported model attachment".into());
    }
    if !owners.is_empty() {
        releases += 2;
        if all.iter().filter(|&&s| s == "UMSV63_Finish").count() != 2 + finishes {
            return Err("Unreported shared model finish".into());
        }
        if all.iter().filter(|&&s| s == shared::DETACH).count() != shared_releases + 2 {
            return Err("Unreported shared model release".into());
        }
    }
    if all.iter().filter(|&&s| s == END).count() != releases + 1 {
        return Err("Unreported effect release".into());
    }
    if all.iter().filter(|&&s| s == END_MODEL).count() != models + 1 {
        return Err("Unreported model cleanup".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PATH: &str = "scene.pool[i0]";
    const BODY: &str = r#"
        void publish(int i) {
            UMSV47_libNtve_gf_CreateModelAtPoint("Orb",p);
            UMSV47_ActorSend(libNtve_gf_ActorLastCreated(),libNtve_gf_SetHeight(-10.0));
            scene.pool[scene.count]=libNtve_gf_ActorLastCreated();
        }
        void finish(int i) {UMSV47_ActorSend(scene.pool[i],"Destroy Immediate");}
    "#;
    #[test]
    fn journaled_rotation_and_animation_only() {
        let src = BODY.replace(
            "libNtve_gf_SetHeight(-10.0)",
            "libNtve_gf_SetRotation(-1.0,0,0,0,0,1.0)",
        ) + r#"void play(int i){UMSV47_libNtve_gf_PlayAnimation(scene.pool[i],c_animNameDefault,"Work",c_animFlagPlayForever,c_animTimeDefault);}"#;
        assert!(lower_test(&src).is_some());
        assert!(lower_test(&src.replace("PlayForever", "NonLooping")).is_some());
        for bad in [
            src.replace("0,0,0,0", "0,0"),
            src.replace("-1.0", "get()"),
            src.replace("c_animNameDefault", "channel"),
            src.replace("c_animTimeDefault", "3.0"),
        ] {
            assert!(lower_test(&bad).is_none());
        }
    }

    #[test]
    fn published_model_requires_a_closed_worker_and_constant_slot() {
        let src = r#"
            bool UMSW_Run64(){
                actor beam;
                uwSlot=UMSW_Claim(64);
                if (uwSlot>0){
                    beam=uwDataactor1[uwSlot];
                    if (uwDataactor1Saved[uwSlot] && p!=null) {
                        libNtve_gf_CreateModelAtPoint(asset,p);
                        beam=libNtve_gf_ActorLastCreated();
                        uwDataactor1[uwSlot]=beam;
                    }
                }
                if (uwPc==0){
                    UMSV47_libNtve_gf_CreateModelAtPoint(asset,p);
                    beam=libNtve_gf_ActorLastCreated();
                    scene.pool[2]=libNtve_gf_ActorLastCreated();
                    UMSV47_ActorSend(beam,libNtve_gf_SetRotation(0,0,-1,0,0,-1));
                    UMSV47_ActorSend(beam,"SetHeight 4.8");
                    UMSV47_ActorSend(beam,libNtve_gf_SetScale(4.0,1.5,0.1,0.0));
                    uwDataactor1[uwSlot]=beam;
                }
                UMSV47_ActorSend(beam,libNtve_gf_Destroy());
                return true;
            }
            void clear(int i){UMSV47_ActorSend(scene.pool[i],"Destroy");}
        "#;
        let script = format!("State scene;{src}");
        let proof = |src: &str, packed| {
            let w = tokens(src).unwrap();
            prove(&Tree::new(&w, packed).unwrap(), PATH, &[])
        };
        let p = proof(&script, false).unwrap();
        assert_eq!(p.workers[0].owner, 64);
        let mut words = tokens(&script)
            .unwrap()
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        let (i, value) = &p.releases[0];
        words[*i] = format!("{value}=UMSV63_Detach");
        for (r, code) in p.workers[0].changes.iter().rev() {
            words.splice(r.clone(), [code.clone()]);
        }
        let packed = words.join(" ");
        assert_eq!(
            p.line(PATH, "9"),
            proof(&packed, true).unwrap().line(PATH, "9")
        );
        assert!(proof(&packed.replace("UMSV63_Detach", "UMSV58_End"), true).is_none());
        for bad in [
            script.replace("pool[2]", "pool[j]"),
            script.replace("return true", "copy(beam);return true"),
            script.replace("Claim(64)", "Claim(65)"),
            script.replace("4.8", "dynamic"),
            script.replace("pool[2]", "alias=beam;scene.pool[2]"),
        ] {
            assert!(proof(&bad, false).is_none());
        }
    }

    fn lower_test(code: &str) -> Option<String> {
        let field = Field {
            kind: "actor".into(),
            path: PATH.into(),
            axes: vec![("i0".into(), "9".into())],
        };
        let mut module = "State scene;\n".to_string() + galaxy!("ActorOwners");
        let mut worker = format!("// Привет 🪐\n{code}");
        let all = lower(
            &[field],
            &["scene.pool[]".into()],
            &[],
            &mut [&mut module, &mut worker],
        )
        .unwrap();
        let (kind, line) = all.get(PATH)?;
        assert_eq!(
            *kind,
            if worker.contains(attachments::PUBLISH) {
                ATTACHED
            } else if code.contains("AttachModelToUnit") {
                5
            } else {
                2
            }
        );
        let packed = format!("{module}\n{worker}");
        let words = tokens(&packed).unwrap();
        let tree = Tree::new(&words, true).unwrap();
        assert_eq!(&prove(&tree, PATH, &[]).unwrap().line(PATH, "9"), line);
        Some(worker)
    }
    #[test]
    fn packed_attachment_requires_exact_history_and_assignment_key() {
        let src = r#"void setup(int n){
            UMSV47_libNtve_gf_AttachModelToUnit(host,"Orb","Origin");
            scene.pool[n]=libNtve_gf_ActorLastCreated();
            UMSV47_ActorSend(scene.pool[n],libNtve_gf_SetScale(2,2,1,0));
        }"#;
        let setup = lower_test(src).unwrap();
        let mut packed = format!(
            "State scene;\n{}\n{setup}\n{}\n{CODE}\n{ATTACHED_CODE}\n",
            galaxy!("ActorOwners"),
            galaxy!("ActorState")
        );
        let mut plan = Plan {
            expanded: true,
            ..Default::default()
        };
        plan.visual_paths.insert("scene.pool[]".into());
        plan.cleanup_actors.insert(PATH.into(), ATTACHED);
        let proof = {
            let w = tokens(&packed).unwrap();
            prove(&Tree::new(&w, true).unwrap(), PATH, &[])
                .unwrap()
                .line(PATH, "9")
        };
        let rows = [proof, format!("Supported\tactor\t{PATH}\tAttached")];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan
                .row(PATH, "actor", vec![("i0".into(), "9".into())], phase)
                .unwrap();
            let stmt = plan.statement(&row).unwrap();
            let mut lines = row.begin();
            lines.extend(row.finish(&stmt.code).unwrap());
            lines.extend(stmt.checks);
            packed.push_str(&format!("void transfer(){{ {} }}", lines.join("\n")));
        }
        let check = |s: &str| verify(&tokens(s).unwrap(), &rows, std::iter::empty());
        check(&packed).unwrap();
        for bad in [
            packed.replace(
                "IntToString(n),libNtve_gf_ActorLastCreated()",
                "IntToString(0),libNtve_gf_ActorLastCreated()",
            ),
            packed.replace("UMSV65_Load(k)", "UMSV47_Load(k)"),
            packed.replace("UMSV65_Closed(k)", "true"),
            packed.replace("prior=0;", "prior=5;"),
            format!("{packed} void use(){{Sink(scene.pool[0]);}}"),
        ] {
            assert!(check(&bad).is_err());
        }
    }

    #[test]
    fn attachments_require_immediate_same_cell_transforms() {
        let body = r#"void setup(int n){
            UMSV47_libNtve_gf_AttachModelToUnit(UnitLastCreated(),"Orb","Origin");
            scene.pool[n]=libNtve_gf_ActorLastCreated();
            UMSV47_ActorSend(scene.pool[n],libNtve_gf_ModelSwap("Ice",1));
            UMSV47_ActorSend(scene.pool[n],libNtve_gf_SetScale(2,2,1,0));
            UMSV47_ActorSend(scene.pool[n],libNtve_gf_SetTintColor(Color(10,20,30),1.0,0.0));
        }"#;
        let packed = lower_test(body).unwrap();
        assert!(packed.contains("IntToString(n),libNtve_gf_ActorLastCreated()"));
        for bad in [
            body.replace("UnitLastCreated()", "Choose()"),
            body.replace("scene.pool[n]=", "Wait(1,c_timeGame);scene.pool[n]="),
            body.replace("Send(scene.pool[n]", "Send(scene.pool[m]"),
            body.replace("SetScale(2,2,1,0)", "SetScale(2,2,1,1)"),
            body.replace("[n]", "[Next()]"),
            body.replace("ModelSwap", "PlayAnimation"),
            format!("{body} void escape(){{Copy(scene.pool[0]);}}"),
            format!("{body} void check(){{if(scene.pool[0]!=null){{}}}}"),
            format!("{body} void copy(){{other=scene;}}"),
        ] {
            assert!(lower_test(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn guarded_destruction_preserves_explicit_clear_and_checks_every_use() {
        let template = r#"
          void publish(int i) {
            UMSV47_libNtve_gf_CreateModelAtPoint("Orb",p);
            UMSV47_ActorSend(libNtve_gf_ActorLastCreated(),"SetTintColor 255,255,0");
            scene.pool[scene.count]=libNtve_gf_ActorLastCreated();
          }
          void finish(int i) {
            if ((scene.pool[i]!=null)) {
                UMSV47_ActorSend(scene.pool[i],"Destroy Immediate");
                scene.pool[i]=null;
            }
          }"#;
        assert!(lower_test(template).unwrap().ends_with(template));
        let attached = template.replace("CreateModelAtPoint(\"Orb\",p)", "AttachModelToUnit(u,\"Glow\",\"Origin\")")
            .replace("SetTintColor 255,255,0","SetScale 0.3")
            .replace("scene.pool[scene.count]", "UMSV47_libNtve_gf_PlayAnimation(libNtve_gf_ActorLastCreated(),c_animNameDefault,\"Stand\",c_animFlagPlayForever,c_animTimeDefault);scene.pool[UnitGetOwner(u)]")
            .replace("pool[i]", "pool[UnitGetOwner(u)]");
        assert!(lower_test(&attached).unwrap().ends_with(&attached));
        for bad in [
            template.replace("pool[i]=null", "pool[j]=null"),
            template.replace("scene.pool[i]=null;", ""),
            template.replace(
                "scene.pool[i]=null",
                "Wait(1,c_timeGame);scene.pool[i]=null",
            ),
            template.replace("255,255,0", "256,0,1"),
            template.replace("!=null", "==other"),
            attached.replace("c_animFlagPlayForever", "c_animFlagNonLooping"),
            attached.replace("UnitGetOwner", "NextIndex"),
            attached.replace("AttachModelToUnit(u,", "AttachModelToUnit(Choose(),"),
        ] {
            assert!(lower_test(&bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn model_cleanup_is_proved_on_scalar_and_indexed_records() {
        for (root, path, slot) in [
            ("State scene;", "scene.tip", "scene.tip"),
            ("State[9] scene;", "scene[i0].tip", "scene[i].tip"),
        ] {
            let field = Field {
                kind: "actor".into(),
                path: path.into(),
                axes: if path.contains('[') {
                    vec![("i0".into(), "9".into())]
                } else {
                    vec![]
                },
            };
            let tracked = path.replace("[i0]", "[]");
            let code = format!(
                r#"void make(int i){{
                UMSV47_libNtve_gf_CreateModelAtPoint("Briefing",UnitGetPosition(First()));
                {slot}=libNtve_gf_ActorLastCreated();
            }}
            void finish(int i){{{KILL}({slot});{KILL}({slot});}}"#
            );
            let check = |src: &str| {
                let mut module = format!("{root}\n{}", galaxy!("ActorOwners"));
                let mut body = src.to_owned();
                let result = lower(
                    std::slice::from_ref(&field),
                    std::slice::from_ref(&tracked),
                    &[],
                    &mut [&mut module, &mut body],
                )
                .unwrap();
                if result.is_empty() {
                    assert_eq!(body, src);
                    return false;
                }
                let packed = format!("{module}\n{body}");
                let words = tokens(&packed).unwrap();
                let proof = prove(&Tree::new(&words, true).unwrap(), path, &[]).unwrap();
                assert_eq!(proof.models.len(), 2);
                assert_eq!(
                    body.matches(&format!("{slot}={END_MODEL}({slot});"))
                        .count(),
                    2
                );
                let broken = packed.replacen(
                    &format!("{slot}={END_MODEL}"),
                    &format!("other={END_MODEL}"),
                    1,
                );
                let words = tokens(&broken).unwrap();
                assert!(prove(&Tree::new(&words, true).unwrap(), path, &[]).is_none());
                true
            };
            assert!(check(&code));
            for bad in [
                code.replace("CreateModelAtPoint", "CreateActorAtPoint"),
                code.replace("finish(int i){", &format!("finish(int i){{other={slot};")),
                code.replace(
                    "finish(int i){",
                    &format!("finish(int i){{if(({slot}!=null)){{return;}}"),
                ),
                code.replace("finish(int i){", "finish(int i){other=scene;"),
                code.replace("finish(int i){", &format!("finish(int i){{Pass({slot});")),
                code.replace(&format!("{KILL}({slot})"), &format!("{KILL}({slot},1)")),
            ] {
                assert!(!check(&bad), "{bad}");
            }
            if slot.contains('[') {
                assert!(!check(&code.replace("[i]", "[Next()]")));
            }
        }
    }

    #[test]
    fn release_is_exact_and_preserves_opaque_uses() {
        let code = lower_test(BODY).unwrap();
        assert!(code.contains("scene.pool[i]=UMSV58_End(scene.pool[i],"));
        for bad in [
            BODY.replace("pool[i]", "pool[Next()]"),
            BODY.replace("Destroy Immediate", "SetScale 2"),
            BODY.replace("UMSV47_ActorSend(scene", "ActorSend(scene"),
            BODY.replace(
                "scene.pool[scene.count]",
                "Wait(1,c_timeGame);scene.pool[scene.count]",
            ),
            BODY.replace(
                "scene.pool[scene.count]",
                "x=libNtve_gf_ActorLastCreated();scene.pool[scene.count]",
            ),
            BODY.replace(
                "void finish",
                "bool alive(){ return scene.pool[0]!=null; } void finish",
            ),
            BODY.replace("void finish", "void copy(){other=scene;} void finish"),
            BODY.replace(
                "void finish",
                "void use(){User(scene.pool[1]);} void finish",
            ),
        ] {
            assert!(lower_test(&bad).is_none(), "{bad}");
        }
        let tampered = code.replace("pool[i]=UMSV58", "pool[j]=UMSV58");
        let source = format!("State scene;{tampered}");
        let words = tokens(&source).unwrap();
        assert!(prove(&Tree::new(&words, true).unwrap(), PATH, &[]).is_none());
    }
}
