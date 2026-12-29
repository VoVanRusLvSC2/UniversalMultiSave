//! Evidence for one array with heterogeneous controls. A write to a dynamic
//! index affects every interval, but baseline values stay local to their site.
use super::{
    cells::{self, Interval, Site},
    profiles,
    projection::Effects,
    registry::layout::declaration,
    Names,
};
use crate::clicks::indexed_path;
use std::collections::{BTreeMap, HashMap, HashSet};

pub type Triple = (String, String, String);
pub type Record = (String, String, String, String, String, String);
type Clicks = BTreeMap<Triple, usize>;

#[derive(Default)]
pub struct Evidence {
    pub sites: Vec<Site>,
    pub initial: HashMap<usize, Vec<(String, Names, Names)>>,
    pub writes: Vec<Triple>,
    pub clicks: Vec<Triple>,
}

fn covered(native: &str, maker: &str, baseline: &Names, writes: &Names) -> bool {
    let Some(kind) = native.strip_prefix("c_triggerControlType") else {
        return false;
    };
    if !baseline.is_subset(writes) {
        return false;
    }
    let mut allowed = profiles::covered(kind, &[maker.to_owned()], baseline);
    match kind {
        "ProgressBar" => {
            if maker != "DialogControlCreate"
                || !profiles::RANGE.is_subset(baseline)
                || !profiles::SETUP.is_subset(writes)
            {
                return false;
            }
            let color = "libNtve_gf_SetDialogItemColor";
            if baseline.contains(color) {
                allowed.insert(color.to_owned());
            }
        }
        "Label" | "Button" | "Image"
            if maker.strip_prefix("libNtve_gf_CreateDialogItem") == Some(kind) => {}
        _ => return false,
    }
    writes.is_subset(&allowed)
}

fn csv(values: &Names) -> String {
    let mut list = values.iter().map(String::as_str).collect::<Vec<_>>();
    list.sort();
    if list.is_empty() {
        "-".into()
    } else {
        list.join(",")
    }
}

fn includes(parts: &[Interval], slot: i64) -> bool {
    parts
        .iter()
        .any(|(low, high, _)| (*low..=*high).contains(&slot))
}

impl Evidence {
    pub fn contracts(&self, path: &str, effects: &Effects) -> Option<Vec<Record>> {
        if !effects.escapes.is_empty() {
            return None;
        }
        let name = declaration(path);
        let mut sites = Vec::new();
        for (i, s) in self.sites.iter().enumerate() {
            if s.owner.as_ref() != Some(&name) {
                continue;
            }
            let [initial] = self.initial.get(&i)?.as_slice() else {
                return None;
            };
            sites.push((s.interval()?, initial));
        }
        sites.sort_by(|a, b| a.0.cmp(&b.0));
        let parts: Vec<_> = sites.iter().map(|(interval, _)| interval.clone()).collect();
        if !cells::valid(&parts) || parts.iter().all(|p| p.2 == parts[0].2) {
            return None;
        }
        let mut writes = Vec::new();
        for (_, index, op) in self.writes.iter().filter(|(field, _, _)| *field == name) {
            let slot = if index == "*" {
                None
            } else {
                let n = index.parse::<i64>().ok()?;
                if !includes(&parts, n) {
                    return None;
                }
                Some(n)
            };
            writes.push((slot, op));
        }
        let mut records = Vec::new();
        let mut observed = Names::new();
        let mut makers = Names::new();
        for ((lo, hi, native), (maker, initial, seeds)) in sites {
            let mut active = initial.clone();
            for (slot, op) in &writes {
                if slot.is_none_or(|n| (lo..=hi).contains(&n)) {
                    active.insert((*op).clone());
                }
            }
            if !covered(&native, maker, seeds, &active) {
                return None;
            }
            makers.insert(maker.clone());
            observed.extend(active.iter().cloned());
            records.push((
                lo.to_string(),
                hi.to_string(),
                native,
                maker.clone(),
                csv(seeds),
                csv(&active),
            ));
        }
        (observed == effects.writes.iter().cloned().collect()
            && makers == effects.makers.iter().cloned().collect())
        .then_some(records)
    }

    pub fn bind(
        &self,
        path: &str,
        parent: &str,
        native: &str,
        effects: &Effects,
        rows: &[String],
        routes: &HashSet<(String, String)>,
    ) -> Option<Vec<String>> {
        if native != format!("{}(i0)", cells::selector(path))
            || effects
                .events
                .iter()
                .any(|f| !routes.contains(&(path.to_owned(), f.clone())))
        {
            return None;
        }
        let records = self.contracts(path, effects)?;
        let ranges = cells::ranges(rows).ok()?;
        let expected = ranges.get(path)?;
        if records.len() != expected.len()
            || records
                .iter()
                .zip(expected)
                .any(|(r, p)| r.0 != p.0.to_string() || r.1 != p.1.to_string() || r.2 != p.2)
        {
            return None;
        }
        let mut wanted = Clicks::new();
        for key in &self.clicks {
            if indexed_path(&key.1) != path {
                continue;
            }
            if !target_in_range(&key.1, expected) {
                return None;
            }
            *wanted.entry(key.clone()).or_default() += 1;
        }
        if local(rows, path).ok()? != wanted {
            return None;
        }
        let mut output = Vec::new();
        for ((handler, target, alias), count) in wanted {
            output.push(format!(
                "SlotClick50\tControl\t{path}\t{handler}\t{target}\t{count}\t{alias}"
            ));
        }
        for (lo, hi, kind, maker, seeds, writes) in records {
            output.push(format!(
                "SlotEffects50\tControl\t{path}\t{lo}\t{hi}\t{kind}\t{maker}\t{seeds}\t{writes}"
            ));
        }
        for handler in &effects.events {
            output.push(format!("BuilderEvent49\tControl\t{path}\t{handler}"));
        }
        let writes = if effects.writes.is_empty() {
            "constructor".into()
        } else {
            effects.writes.join(",")
        };
        output.push(format!(
            "BuilderControl49\tControl\t{path}\t{parent}\t{native}\tRaw48\t{writes}"
        ));
        Some(output)
    }
}

fn target_in_range(target: &str, parts: &[Interval]) -> bool {
    let Some((_, tail)) = target.rsplit_once('[') else {
        return false;
    };
    let Some(slot) = tail.strip_suffix(']') else {
        return false;
    };
    if slot.is_empty() {
        return false;
    }
    if slot.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return slot.parse().is_ok_and(|n| includes(parts, n));
    }
    true
}

fn add_click(
    result: &mut Clicks,
    path: &str,
    handler: &str,
    target: &str,
    count: &str,
    alias: &str,
) -> Result<(), String> {
    let fail = || format!("Invalid mixed click contract {path}");
    let count = count
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(fail)?;
    let total = result
        .entry((handler.into(), target.into(), alias.into()))
        .or_default();
    *total = total.checked_add(count).ok_or_else(fail)?;
    Ok(())
}

fn local(rows: &[String], path: &str) -> Result<Clicks, String> {
    let mut entries = Clicks::new();
    let prefix = format!("LocalClick49\tControl\t{path}\t");
    for line in rows.iter().filter_map(|line| line.strip_prefix(&prefix)) {
        let cols: Vec<_> = line.split('\t').collect();
        let [_, handler, target, count, alias] = cols.as_slice() else {
            return Err(format!("Invalid local click {path}"));
        };
        add_click(&mut entries, path, handler, target, count, alias)?;
    }
    Ok(entries)
}

fn values(row: &str, empty: &str) -> Names {
    row.split(',')
        .filter(|v| *v != empty)
        .map(str::to_owned)
        .collect()
}

pub fn verify(rows: &[String], built: &[Vec<String>]) -> Result<Names, String> {
    let ranges = cells::ranges(rows)?;
    let mut clicks: HashMap<&str, Clicks> = HashMap::new();
    let mut proofs: HashMap<&str, (Vec<Interval>, Names)> = HashMap::new();
    for line in rows {
        if let Some(tail) = line.strip_prefix("SlotClick50\t") {
            let fields: Vec<_> = tail.split('\t').collect();
            let ["Control", path, handler, target, count, alias] = fields.as_slice() else {
                return Err(format!("Invalid mixed click contract {line}"));
            };
            if indexed_path(target) != *path
                || !ranges
                    .get(path)
                    .is_some_and(|parts| target_in_range(target, parts))
            {
                return Err(format!("Invalid mixed click contract {path}"));
            }
            add_click(
                clicks.entry(path).or_default(),
                path,
                handler,
                target,
                count,
                alias,
            )?;
        }
        if let Some(tail) = line.strip_prefix("SlotEffects50\t") {
            let fields: Vec<_> = tail.split('\t').collect();
            let ["Control", path, lo, hi, native, maker, seeds, writes] = fields.as_slice() else {
                return Err(format!("Invalid mixed property contract {line}"));
            };
            let fail = || format!("Invalid mixed property contract {path}");
            let ops = values(writes, "-");
            if !covered(native, maker, &values(seeds, "-"), &ops) {
                return Err(fail());
            }
            let (records, observed) = proofs.entry(path).or_default();
            records.push((
                lo.parse().map_err(|_| fail())?,
                hi.parse().map_err(|_| fail())?,
                native.to_string(),
            ));
            observed.extend(ops);
        }
    }
    let mut result = Names::new();
    for row in built {
        let [_, _, path, parent, native, codec, writes] = row.as_slice() else {
            return Err("Invalid builder control".into());
        };
        if *native != format!("{}(i0)", cells::selector(path)) {
            continue;
        }
        if clicks.remove(path.as_str()).unwrap_or_default() != local(rows, path)? {
            return Err(format!("Missing mixed click evidence {path}"));
        }
        let fail = || format!("Missing or inconsistent slot effects {path}");
        let (records, observed) = proofs.remove(path.as_str()).ok_or_else(fail)?;
        let live = format!("LiveControl48\tControl\t{path}\t{parent}\t{native}");
        if codec != "Raw48"
            || ranges.get(path.as_str()) != Some(&records)
            || !rows.contains(&live)
            || values(writes, "constructor") != observed
        {
            return Err(fail());
        }
        result.insert(path.clone());
    }
    if !proofs.is_empty() || !clicks.is_empty() {
        return Err("Orphan mixed property contract".into());
    }
    Ok(result)
}
