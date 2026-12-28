//! Stable first-fit allocation by suspension point. Ordering is part of the
//! generated UMS12 schema, so no hash table is used for output ordering.
use super::{sections, slots::storage_type};
use crate::liveness::{after_wait, locals::Pair, Live};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

pub type Counts = Vec<(String, usize)>;
pub type Lines = BTreeMap<usize, usize>;
pub type Active = BTreeMap<usize, Vec<Pair>>;

fn slot_kind(slot: &str) -> Option<&str> {
    let s = slot.strip_prefix("uwData")?;
    let kind = s.trim_end_matches(|c: char| c.is_ascii_digit());
    (!kind.is_empty() && kind.len() < s.len() && kind.bytes().all(|b| b.is_ascii_lowercase()))
        .then_some(kind)
}

pub struct Allocation {
    pub fields: Vec<Pair>,
    pub counts: Counts,
    pub active: Active,
}

fn initial(kind: &str) -> &'static str {
    match kind {
        "int" | "byte" | "player" => "0",
        "bool" => "false",
        "fixed" => "0.0",
        _ => "null",
    }
}

fn permanent(var: &str) -> bool {
    var.contains('[')
        || [
            "uwOverlay48",
            "uwBound47End",
            "uwPanel47",
            "uwBorrowed47_",
            "uwRect47",
        ]
        .iter()
        .any(|prefix| var.starts_with(prefix))
}

pub fn share(
    fields: &[Pair],
    counts: &Counts,
    actions: &str,
    lines: &Lines,
    count: usize,
    required: &Live,
) -> Option<Allocation> {
    if count != lines.len()
        || count.saturating_mul(fields.len()) < 512
        || counts.iter().any(|(t, _)| {
            !matches!(
                t.as_str(),
                "int"
                    | "bool"
                    | "fixed"
                    | "text"
                    | "string"
                    | "unit"
                    | "point"
                    | "unitgroup"
                    | "player"
                    | "playergroup"
                    | "byte"
                    | "trigger"
            )
        })
    {
        return None;
    }
    let live = after_wait(actions).ok()?;
    // A missing CFG node makes sharing unsafe. Keep the original layout.
    let mut uses: HashMap<&str, Vec<usize>> = HashMap::new();
    for (&pc, line) in lines {
        for name in live
            .get(line)?
            .iter()
            .chain(required.get(&pc).into_iter().flatten())
        {
            let ids = uses.entry(name).or_default();
            if ids.last() != Some(&pc) {
                ids.push(pc)
            }
        }
    }
    let every = lines.keys().copied().collect::<Vec<_>>();
    let mut plan = Allocation {
        fields: vec![],
        counts: vec![],
        active: lines.keys().map(|&pc| (pc, vec![])).collect(),
    };
    let mut pools: HashMap<&str, Vec<HashSet<usize>>> = HashMap::new();
    for (var, slot) in fields {
        let kind = slot_kind(slot)?;
        let points = if permanent(var) {
            &every
        } else if let Some(p) = uses.get(var.as_str()) {
            p
        } else {
            continue;
        };
        let group = pools.entry(kind).or_default();
        let j = group
            .iter()
            .position(|used| points.iter().all(|pc| !used.contains(pc)))
            .unwrap_or(group.len());
        if group.is_empty() {
            plan.counts.push((kind.to_owned(), 0))
        }
        if j == group.len() {
            group.push(HashSet::new())
        }
        group[j].extend(points);
        let pair = (var.clone(), format!("uwData{kind}{}", j + 1));
        for pc in points {
            plan.active.get_mut(pc)?.push(pair.clone())
        }
        plan.fields.push(pair);
    }
    for (kind, width) in &mut plan.counts {
        *width = pools[kind.as_str()].len()
    }
    // Clear dead references, including when a frame is reused by another
    // worker. A stale handle must never participate in preflight validation.
    for values in plan.active.values_mut() {
        let used = values
            .iter()
            .map(|(_, slot)| slot.clone())
            .collect::<HashSet<_>>();
        for (kind, width) in &plan.counts {
            for i in 1..=*width {
                let slot = format!("uwData{kind}{i}");
                if !used.contains(&slot) {
                    values.push((initial(kind).to_owned(), slot))
                }
            }
        }
    }
    Some(plan)
}

pub fn aliases(source: &str, fields: &[Pair]) -> Vec<Pair> {
    let mut prefix = "umsLiveCell47_".to_owned();
    while source.contains(&prefix) {
        prefix.push('_')
    }
    fields
        .iter()
        .filter(|(var, slot)| var.contains('[') && slot_kind(slot) == Some("unit"))
        .enumerate()
        .map(|(i, (var, _))| (var.clone(), format!("{prefix}{i}")))
        .collect()
}

/// Recovery only splits arrays with exact, constant subscripts at all sites.
/// A use that escapes the array, including a resume-only use, pins the root.
pub fn refine(
    analysis: &str,
    roots: &[String],
    cells: &[Pair],
    lines: &Lines,
    live: &mut Live,
    required: &Live,
) {
    let Ok(reads) = after_wait(analysis) else {
        return;
    };
    for (pc, names) in live {
        let Some(row) = lines.get(pc).and_then(|line| reads.get(line)) else {
            continue;
        };
        let extra = |key: &str| required.get(pc).is_some_and(|s| s.contains(key));
        for root in roots {
            if extra(root) || row.contains(root) || !names.remove(root) {
                continue;
            }
            for (var, alias) in cells {
                if var.split_once('[').is_some_and(|(base, _)| base == root)
                    && (row.contains(alias) || extra(var))
                {
                    names.insert(var.clone());
                }
            }
        }
    }
}

static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameStores")));
#[derive(Default)]
pub struct Stores {
    pub helpers: Vec<String>,
    batches: Vec<(String, Vec<String>)>,
}
impl Stores {
    pub fn new(owner: u32, counts: &Counts, steps: usize) -> Self {
        let mut result = Self::default();
        if steps < 24 || steps.saturating_mul(counts.iter().map(|(_, n)| n).sum()) < 400 {
            return result;
        }
        let slots = counts
            .iter()
            .flat_map(|(kind, n)| {
                (1..=*n).map(move |i| (format!("uwData{kind}{i}"), storage_type(kind)))
            })
            .collect::<Vec<_>>();
        for (i, batch) in slots.chunks(12).enumerate() {
            let name = format!("UMSW_Store{owner}_{i}");
            let params = batch
                .iter()
                .enumerate()
                .map(|(j, (_, ty))| format!("{ty} a{j}"))
                .collect::<Vec<_>>()
                .join(", ");
            result.helpers.push(
                PARTS["header"]
                    .replace("$name", &name)
                    .replace("$params", &params),
            );
            for (j, (slot, _)) in batch.iter().enumerate() {
                result.helpers.push(
                    PARTS["body"]
                        .replace("$slot", slot)
                        .replace("$j", &j.to_string()),
                );
            }
            result.helpers.push(PARTS["end"].to_owned());
            result
                .batches
                .push((name, batch.iter().map(|(slot, _)| slot.clone()).collect()));
        }
        result
    }
    pub fn writes(&self, values: Vec<Pair>) -> Result<Vec<String>, String> {
        if self.batches.is_empty() {
            return Ok(values
                .iter()
                .map(|(slot, value)| {
                    PARTS["single"]
                        .replace("$slot", slot)
                        .replace("$value", value)
                })
                .collect());
        }
        let map = values.into_iter().collect::<HashMap<_, _>>();
        self.batches
            .iter()
            .map(|(name, batch)| {
                let args = batch
                    .iter()
                    .map(|slot| {
                        map.get(slot)
                            .map(String::as_str)
                            .ok_or_else(|| format!("missing frame assignment for {slot}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(PARTS["call"]
                    .replace("$name", name)
                    .replace("$args", &args.join(",")))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disjoint_ranges_clear_slots_and_preserve_required_reads() {
        let fields = vec![
            ("a".into(), "uwDataunit1".into()),
            ("b".into(), "uwDataunit2".into()),
        ];
        let counts = vec![("unit".into(), 2)];
        let lines = (1..=256).map(|i| (i, i)).collect();
        let src = "Wait(1,0);\n".repeat(256);
        let mut extra = Live::from([
            (1, HashSet::from(["b".into()])),
            (2, HashSet::from(["a".into()])),
        ]);
        let layout = share(&fields, &counts, &src, &lines, 256, &extra).unwrap();
        assert_eq!(layout.counts[0].1, 1);
        assert_eq!(layout.active[&3][0].0, "null");
        extra.get_mut(&1).unwrap().insert("a".into());
        assert_eq!(
            share(&fields, &counts, &src, &lines, 256, &extra)
                .unwrap()
                .counts,
            counts
        );
        assert!(share(&fields, &counts, "", &lines, 256, &extra).is_none());
    }
    #[test]
    fn same_types_in_storage_and_batch_functions() {
        let stores = Stores::new(
            1,
            &vec![("motion".into(), 1), ("localcircle".into(), 1)],
            256,
        );
        assert_eq!(
            stores.helpers[0],
            "void UMSW_Store1_0(int i, int a0, region a1) {"
        );
        assert!(stores.writes(vec![]).is_err());
    }
}
