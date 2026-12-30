//! Validate an ordered shared-region transaction from the shipped script.
//! The AST owns registration order. Handler allocation order comes from
//! InitMap, while the bank owns the full array extent, including holes.
use super::{
    journal,
    observation::{EVENT, WRAPPED},
    replay::{bindings, Batch},
    Callbacks,
};
use crate::{
    inventory::region_keys::address,
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
};
use std::collections::{BTreeMap, HashMap, HashSet};

type Ops = Vec<Vec<String>>;
#[derive(Default)]
struct Report {
    plans: BTreeMap<usize, (String, usize)>,
    observed: BTreeMap<usize, String>,
    recipes: HashMap<String, Vec<Ops>>,
    handlers: BTreeMap<usize, Callbacks>,
}

fn index(s: &str) -> Result<usize, String> {
    s.parse::<usize>()
        .ok()
        .filter(|n| n.to_string() == s)
        .ok_or_else(|| format!("Invalid region index {s}"))
}

impl Report {
    fn parse(rows: &[String]) -> Result<Self, String> {
        let mut report = Self::default();
        for row in rows {
            let kind = row.split('\t').next().unwrap_or_default();
            if !matches!(
                kind,
                "RegionOrder50" | "RegionReplay49" | "RegionHandler49" | "RegionBatch49"
            ) {
                continue;
            }
            let cells: Vec<_> = row.split('\t').collect();
            match cells.as_slice() {
                ["RegionOrder50", n, guard] => {
                    if report
                        .observed
                        .insert(index(n)?, guard.to_string())
                        .is_some()
                    {
                        return Err("Duplicate observed region batch".into());
                    }
                }
                ["RegionReplay49", n, guard, count] => {
                    if report
                        .plans
                        .insert(index(n)?, (guard.to_string(), index(count)?))
                        .is_some()
                    {
                        return Err("Duplicate region replay".into());
                    }
                }
                ["RegionHandler49", n, handler, callback] => {
                    let group = report.handlers.entry(index(n)?).or_default();
                    if group.iter().any(|(name, _)| name == handler) {
                        return Err("Duplicate region handler".into());
                    }
                    group.push((handler.to_string(), callback.to_string()));
                }
                ["RegionBatch49", _, _, body] => {
                    let ops: Ops = serde_json::from_str(body)
                        .map_err(|e| format!("Invalid region operations {e}"))?;
                    let mut guard = None;
                    for op in &ops {
                        let [tag, field, ..] = op.as_slice() else {
                            return Err("Incomplete region instruction".into());
                        };
                        if tag == "clear" && guard.replace(field.clone()).is_some() {
                            return Err("Multiple region guards".into());
                        }
                    }
                    let name = guard.ok_or("Missing region guard")?;
                    report.recipes.entry(name).or_default().push(ops);
                }
                _ => return Err(format!("Malformed region record {kind}")),
            }
        }
        Ok(report)
    }
    fn recipe(&self, guard: &str) -> Result<&Ops, String> {
        match self.recipes.get(guard).map(Vec::as_slice) {
            Some([one]) => Ok(one),
            _ => Err(format!("Incomplete shared region batch {guard}")),
        }
    }
}

// A loop claim is only meaningful for an active replay. Preserve statement
// order for creation, even when the map writes indices out of numeric order.
#[derive(Default)]
struct Family {
    used: HashSet<usize>,
    created: Vec<usize>,
}
fn families(ops: &Ops) -> Result<BTreeMap<&str, Family>, String> {
    let mut groups = BTreeMap::<_, Family>::new();
    for op in ops {
        let [tag, name, ..] = op.as_slice() else {
            return Err("Invalid region instruction".into());
        };
        if !matches!(tag.as_str(), "create" | "vacant") {
            continue;
        }
        let Some((base, tail)) = name.split_once('[') else {
            continue;
        };
        let slot = index(
            tail.strip_suffix(']')
                .ok_or("Malformed shared region cell")?,
        )?;
        let family = groups.entry(base).or_default();
        if slot >= 64 || !family.used.insert(slot) {
            return Err(format!("Invalid shared region cell {name}"));
        }
        if tag == "create" {
            family.created.push(slot)
        }
    }
    for (base, group) in &groups {
        if group.created.is_empty() || group.used.iter().any(|n| *n >= group.used.len()) {
            return Err(format!("Incomplete shared region array {base}"));
        }
    }
    Ok(groups)
}

pub fn expand(rows: &[String], claims: &[String]) -> Result<Vec<String>, String> {
    let mut result = vec![];
    let mut pending = BTreeMap::new();
    for path in claims {
        if let Some(base) = path.strip_suffix("[i0]") {
            if pending.insert(base, None).is_some() {
                return Err(format!("Duplicate shared region array {base}"));
            }
        } else {
            result.push(path.clone())
        }
    }
    if pending.is_empty() {
        return Ok(result);
    }
    let report = Report::parse(rows)?;
    for (guard, _) in report.plans.values() {
        for (base, family) in families(report.recipe(guard)?)? {
            if let Some(slot) = pending.get_mut(base) {
                if slot.replace(family.created).is_some() {
                    return Err(format!("Multiple region owners for {base}"));
                }
            }
        }
    }
    for (base, created) in pending {
        let slots = created.ok_or_else(|| format!("Incomplete shared region array {base}"))?;
        result.extend(slots.into_iter().map(|n| format!("{base}[{n}]")));
    }
    Ok(result)
}

const PHASES: [&str; 4] = [
    "UMS_AutoSave",
    "UMS_AutoCheckFields",
    "UMS_AutoPrepareFields",
    "UMS_AutoRestore",
];
const TABLES: [&str; 3] = [
    "UMSF47_FindPlaced",
    "UMSF47_RegionValue",
    "UMSF47_ValidRegion",
];
type Bodies<'a> = HashMap<&'a str, Words<'a>>;

fn bodies<'a>(words: Words<'a>, report: &Report) -> Result<Bodies<'a>, String> {
    let links = delimiters(words)?;
    let mut bodies = HashMap::new();
    let mut calls = HashMap::new();
    for (i, pair) in words.windows(2).enumerate() {
        let name = pair[0];
        let worker = name.strip_prefix("UMSB49_IO");
        if pair[1] != "("
            || (worker.is_none() && !PHASES.contains(&name) && !TABLES.contains(&name))
        {
            continue;
        }
        if let Some(id) = worker {
            if !report.plans.contains_key(&index(id)?) {
                return Err(format!("Undeclared region replay {name}"));
            }
        }
        let start = links[i + 1] + 1;
        if i == 0 || !matches!(words[i - 1], "void" | "bool" | "int" | "region") {
            if worker.is_some() {
                *calls.entry(name).or_insert(0usize) += 1;
            }
        } else if words.get(start) == Some(&"{")
            && bodies
                .insert(name, &words[start + 1..links[start]])
                .is_some()
        {
            return Err(format!("Duplicate region transfer function {name}"));
        }
    }
    if bodies.len() != PHASES.len() + TABLES.len() + report.plans.len()
        || calls.values().any(|n| *n != PHASES.len())
    {
        return Err("Missing or repeated region replay functions".into());
    }
    Ok(bodies)
}

fn keys(table: Words) -> Result<HashMap<String, i32>, String> {
    let mut out = HashMap::new();
    let mut codes = HashSet::new();
    for i in positions(table, &["area", "=="]) {
        let Some(count) = table[i + 2..].iter().position(|w| *w == ")") else {
            continue;
        };
        let j = i + 2 + count;
        if table.get(j + 1..j + 3) != Some(&["{", "return"]) {
            continue;
        }
        let key = table
            .get(j + 3)
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|n| *n >= 2)
            .ok_or("Malformed shared region identity")?;
        let path = table[i + 2..j].concat();
        if !codes.insert(key) || out.insert(path, key).is_some() {
            return Err("Duplicate shared region identity".into());
        }
    }
    Ok(out)
}

fn once(w: Words, pattern: &str) -> Result<bool, String> {
    let parsed = tokens(pattern)?;
    Ok(positions(w, &parsed).count() == 1)
}

fn verify_fields(b: &Bodies, ops: &Ops, keys: &HashMap<String, i32>) -> Result<(), String> {
    for (base, group) in families(ops)? {
        let field = format!("{base}[i0]");
        let key = binding_key(&field, "region");
        let size = group.used.len();
        let head = format!(r#"i0=0;while(i0<{size}){{k="{key}"+"_"+IntToString(i0);"#);
        for (phase, line) in [
            (PHASES[0], format!("UMS47_regionSave(k,{field});")),
            (PHASES[3], format!("{field}=UMS47_regionLoad(k,{field});")),
        ] {
            if !once(b[phase], &format!("{head}{line}i0+=1;}}"))? {
                return Err(format!("Incomplete shared region transfer {field}"));
            }
        }
    }
    for op in ops.iter().filter(|o| o[0] == "create") {
        let field = &op[1];
        let key = keys
            .get(field)
            .ok_or_else(|| format!("Missing shared region identity {field}"))?;
        let arm = format!("if(key=={key})");
        let addr = address(field);
        if !once(b[TABLES[1]], &arm)?
            || !once(b[TABLES[2]], &arm)?
            || !once(b[TABLES[1]], &format!("{arm}{{return {field};}}"))?
            || !once(
                b[TABLES[2]],
                &format!(r#"{arm}{{return UMS_LoadInt("{addr}")==key;}}"#),
            )?
        {
            return Err(format!("Incorrect shared region lookup {field}"));
        }
    }
    Ok(())
}

pub fn verify(words: Words, rows: &[String], packed: bool) -> Result<(), String> {
    let mut report = Report::parse(rows)?;
    if report.plans.keys().ne(report.handlers.keys())
        || report
            .observed
            .iter()
            .any(|(n, g)| report.plans.get(n).is_none_or(|(guard, _)| guard != g))
    {
        return Err("Inconsistent region plans and handlers".into());
    }
    let b = bodies(words, &report)?;
    let ids = keys(b[TABLES[0]])?;
    let mut owners = HashSet::new();
    for (&n, (guard, count)) in &report.plans {
        let handlers = report.handlers.remove(&n).unwrap();
        if handlers.len() != *count || handlers.iter().any(|(key, _)| !owners.insert(key.clone())) {
            return Err(format!("Inconsistent region handlers for {guard}"));
        }
        let ops = report.recipe(guard)?;
        verify_fields(&b, ops, &ids)?;
        let plan = Batch {
            guard: guard.clone(),
            ops: ops.clone(),
            handlers,
        };
        let rendered = plan.render(n, &ids, report.observed.contains_key(&n))?;
        let mut template = tokens(&rendered)?;
        if packed {
            for word in &mut template {
                *word = match *word {
                    EVENT => WRAPPED,
                    "TriggerDestroy" => "UMSX_TriggerDestroy",
                    _ => *word,
                };
            }
        }
        let start = template
            .iter()
            .position(|t| *t == "{")
            .ok_or("Missing region replay template")?;
        let name = format!("UMSB49_IO{n}");
        if b[name.as_str()] != &template[start + 1..template.len() - 1] {
            return Err(format!("Altered shared region replay {guard}"));
        }
        for (phase, owner) in PHASES.iter().enumerate() {
            let body = b[owner];
            if body.iter().filter(|t| **t == name).count() != 1
                || !once(body, &format!("{name}({phase})"))?
            {
                return Err(format!("Incorrect shared region phase {owner}"));
            }
        }
    }
    Ok(())
}

/// Reconstruct eligibility from the shipped manifests. An edited notice, a
/// missing observation, or a contested receiver must never pass publication.
fn delivery_claims(rows: &[String]) -> Result<(), String> {
    checked_delivery(rows, &[])
}

fn checked_delivery(rows: &[String], sources: &[String]) -> Result<(), String> {
    let report = Report::parse(rows)?;
    let mut plan = super::order::Plan::default();
    let mut names = HashMap::new();
    for (n, (guard, count)) in &report.plans {
        let handlers = report.handlers.get(n).ok_or("Missing regional owners")?;
        if handlers.len() != *count {
            return Err(format!("Incorrect owner count for {guard}"));
        }
        plan.batch(
            report.recipe(guard)?,
            handlers,
            report.observed.get(n) == Some(guard),
        )?;
        for (h, cb) in handlers {
            names.insert(h.as_str(), cb.clone());
        }
    }
    let mut claims = HashMap::new();
    for line in rows {
        let cells = line.split('\t').collect::<Vec<_>>();
        match cells.as_slice() {
            ["CircleEvents", h, raw] => {
                let circle: super::Circle = serde_json::from_str(raw)
                    .map_err(|_| format!("Invalid circle manifest {h}"))?;
                plan.circles(h, &circle);
                names.insert(*h, circle.1);
            }
            ["LocalListener50", _, h, cb, _, _] => {
                plan.local(h, cb);
                names.insert(*h, cb.to_string());
            }
            ["UnionListener50", area, h, cb, direction, _, _] => {
                plan.union(area, h, cb, direction);
                names.insert(*h, cb.to_string());
            }
            ["Supported", "trigger", h, detail]
                if detail.starts_with(super::order::PREFIX)
                    || detail.starts_with(super::order::FILTERED) =>
            {
                if claims.insert(*h, *detail).is_some() {
                    return Err(format!("Repeated regional delivery proof for {h}"));
                }
            }
            _ => {}
        }
    }
    let guards = if claims
        .values()
        .any(|detail| detail.starts_with(super::order::FILTERED))
    {
        super::unit_filters::Filters::inspect(
            names.iter().map(|(h, cb)| (cb.as_str(), *h)),
            sources.iter().map(String::as_str),
            false,
        )
    } else {
        Default::default()
    };
    let records = plan.finish_filtered(&guards);
    for (handler, claim) in claims {
        let verdict = names
            .get(handler)
            .and_then(|cb| records.get(handler)?.detail(cb));
        if !matches!(verdict,Some((true,text)) if text==claim) {
            return Err(format!("Unproven regional delivery for {handler}"));
        }
    }
    Ok(())
}

/// Validate the foreground and the rollback worker against the *same*
/// ordered manifest. Either one may live outside MapScript.galaxy.
pub fn verify_delivery<'a>(
    main: &str,
    includes: impl Iterator<Item = &'a str>,
    rows: &[String],
) -> Result<(), String> {
    if !rows.iter().any(|r| {
        r.starts_with("LocalListener50\t")
            || r.starts_with("UnionListener50\t")
            || r.starts_with("RegionOrder50\t")
            || r.starts_with("CircleEvents\t")
            || r.contains(super::order::PREFIX)
            || r.contains(super::order::FILTERED)
    }) {
        return Ok(());
    }
    let guarded = rows.iter().any(|r| r.contains(super::order::FILTERED));
    let sources = std::iter::once(main.to_owned())
        .chain(
            includes
                .filter(|s| guarded || s.contains(EVENT))
                .map(str::to_owned),
        )
        .collect::<Vec<_>>();
    if guarded {
        checked_delivery(rows, &sources)?;
    } else {
        delivery_claims(rows)?;
    }
    super::single::verify(&sources, rows)?;
    observers(&sources, rows)?;
    Ok(())
}

// The map can move a worker to an include. Count each physical component,
// and distinguish the real foreground from the generated rollback worker.
// Two copies of one must never substitute for the missing other one.
pub fn observers(sources: &[String], rows: &[String]) -> Result<usize, String> {
    if !rows.iter().any(|r| r.starts_with("RegionOrder50\t")) {
        return Ok(0);
    }
    let report = Report::parse(rows)?;
    let mut owners = HashMap::new();
    let mut plans = BTreeMap::new();
    for (&id, guard) in &report.observed {
        if report.plans.get(&id).is_none_or(|(g, _)| g != guard) {
            return Err(format!("Unexpected observed region batch {guard}"));
        }
        let entries = bindings(report.recipe(guard)?)?;
        if entries.is_empty() {
            return Err(format!("Empty observed region batch {guard}"));
        }
        let records = journal(id, &entries, &[])?.records;
        let mut calls = vec![];
        for ((handler, area, direction), line) in entries.into_iter().zip(records) {
            if owners.insert(handler.clone(), id).is_some_and(|n| n != id) {
                return Err("Shared event handler across region batches".into());
            }
            calls.push(format!(
                "{WRAPPED}({handler},null,{area},{direction});{line}"
            ));
        }
        plans.insert(id, calls);
    }
    let mut copies = HashSet::new();
    for source in sources.iter().filter(|s| s.contains(EVENT)) {
        let w = tokens(source)?;
        let links = delimiters(&w)?;
        let mut progress = HashMap::new();
        let mut replay = None;
        for (i, pair) in w.windows(2).enumerate() {
            if replay.is_some_and(|(_, end)| i >= end) {
                replay = None
            }
            if pair[1] != "(" {
                continue;
            }
            if let Some(n) = pair[0].strip_prefix("UMSB49_IO") {
                let start = links[i + 1] + 1;
                if w.get(start) == Some(&"{") {
                    replay = Some((index(n)?, links[start]))
                }
            }
            if !matches!(pair[0], EVENT | WRAPPED) {
                continue;
            }
            let Some(&id) = w.get(i + 2).and_then(|h| owners.get(*h)) else {
                continue;
            };
            let key = (id, replay.is_some());
            let step = progress.entry(key).or_insert(0usize);
            let pattern = tokens(&plans[&id][*step])?;
            if replay.is_some_and(|(n, _)| n != id) || !w[i..].starts_with(&pattern) {
                return Err(format!(
                    "Incorrect region observation order for {}",
                    report.observed[&id]
                ));
            }
            *step += 1;
            if *step == plans[&id].len() {
                *step = 0;
                if !copies.insert(key) {
                    return Err("Repeated region registration block".into());
                }
            }
        }
        if progress.values().any(|n| *n != 0) {
            return Err("Incomplete observed subscription block".into());
        }
    }
    if copies.len() != plans.len() * 2 {
        return Err("Missing foreground or replay region registration".into());
    }
    Ok(plans.values().map(Vec::len).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<String> {
        vec![
            "RegionReplay49\t1\tflag\t1".into(),
            "RegionOrder50\t1\tflag".into(),
            "RegionHandler49\t1\tgt\tCallback".into(),
            "RegionBatch49\tlib:1\tInit\t[[\"create\",\"a[1]\",\"circle\",\"1\",\"1\",\"1\"],[\"vacant\",\"a[2]\"],[\"create\",\"a[0]\",\"circle\",\"1\",\"1\",\"1\"],[\"bind\",\"a[1]\",\"gt\",\"true\"],[\"clear\",\"flag\"]]".into()
        ]
    }
    #[test]
    fn receiver_claim_requires_actual_order_journal_and_single_target() {
        let mut r = rows();
        let mut plan = super::super::order::Plan::default();
        let report = Report::parse(&r).unwrap();
        plan.batch(report.recipe("flag").unwrap(), &report.handlers[&1], true)
            .unwrap();
        let detail = plan.finish()["gt"].detail("Callback").unwrap().1;
        r.push(format!("Supported\ttrigger\tgt\t{detail}"));
        assert!(delivery_claims(&r).is_ok());
        let mut collision = r.clone();
        collision.push("UnionListener50\ta[1]\tother\tOnOther\ttrue\tbase\textra".into());
        assert!(delivery_claims(&collision).is_err());
        assert!(verify_delivery("", std::iter::empty(), &r).is_err());
        r.remove(1);
        assert!(delivery_claims(&r).is_err());
    }
    #[test]
    fn holes_and_duplicate_claims() {
        let mut rows = rows();
        let field = String::from("a[i0]");
        assert_eq!(
            expand(&rows, &[field.clone(), "b".into()]).unwrap(),
            ["b", "a[1]", "a[0]"]
        );
        assert!(expand(&rows, &[field.clone(), field.clone()]).is_err());
        let recipe = rows[3].clone();
        for bad in ["a[0]", "a[3]", "a[02]", "a[64]"] {
            rows[3] = recipe.replace("a[2]", bad);
            assert!(expand(&rows, std::slice::from_ref(&field)).is_err())
        }
    }
    #[test]
    fn cannot_substitute_a_duplicate_replay_for_foreground() {
        let r = rows();
        let record = journal(1, &[("gt".into(), "a[1]".into(), "true".into())], &[])
            .unwrap()
            .records
            .remove(0);
        let line = format!("{WRAPPED}(gt,null,a[1],true);{record}");
        let author = format!("void Init(){{{line}}}");
        let replay = format!("bool UMSB49_IO1(int phase){{{line}}}");
        assert_eq!(observers(&[author.clone(), replay.clone()], &r), Ok(1));
        for other in [&replay, &author] {
            assert!(observers(&[other.clone(), other.clone()], &r).is_err());
        }
        assert!(observers(&[author, replay.replace("IO1", "IO2")], &r).is_err());
    }
}
