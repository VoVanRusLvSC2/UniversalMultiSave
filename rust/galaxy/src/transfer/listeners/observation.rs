//! Match runtime registration sites to the sealed source contract. A worker
//! can move to another component, but a sequence cannot span components.
use super::{
    journal, record,
    replay::{bindings, Batch},
    Union,
};
use crate::{source::ScalarText, tokens};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const EVENT: &str = "TriggerAddEventUnitRegion";
pub const WRAPPED: &str = "UMSX_TriggerAddEventUnitRegion";
pub struct Component<'a> {
    pub source: &'a str,
    pub calls: HashSet<usize>,
}
struct Site {
    component: usize,
    end: usize,
    args: String,
    preceding: String,
}

#[derive(Default)]
pub struct Changes {
    pub batches: Vec<usize>,
    pub unions: Vec<String>,
    pub text: Vec<(usize, String)>,
}

pub fn eligible(text: &str) -> bool {
    !["DataTableClear", "UMS.listen50.", "UMS.union50."]
        .iter()
        .any(|term| text.contains(term))
}

pub fn targets(
    batches: &[Batch],
    unions: &[(String, Union)],
    circles: &HashSet<String>,
) -> Option<HashSet<String>> {
    let mut keys = HashSet::new();
    for handler in batches
        .iter()
        .flat_map(|batch| batch.handlers.iter().map(|(h, _)| h))
        .chain(unions.iter().map(|(_, plan)| &plan.0))
    {
        if circles.contains(handler) || !keys.insert(handler.clone()) {
            return None;
        }
    }
    Some(keys)
}

fn collect(
    units: &[Component<'_>],
    targets: &HashSet<String>,
) -> Option<HashMap<String, Vec<Site>>> {
    let mut found = HashMap::<String, Vec<Site>>::new();
    for (component, unit) in units.iter().enumerate() {
        if unit.calls.is_empty() {
            continue;
        }
        let stream = tokens(unit.source).collect::<Result<Vec<_>, _>>().ok()?;
        let mut matched = 0;
        for (i, t) in stream.iter().enumerate() {
            if !unit.calls.contains(&t.start) {
                continue;
            }
            if !matches!(t.text, EVENT | WRAPPED) || stream.get(i + 1)?.text != "(" {
                return None;
            }
            matched += 1;
            let handler = stream.get(i + 2)?.text;
            if !targets.contains(handler) {
                continue;
            }
            if i == 0 || !matches!(stream[i - 1].text, ";" | "{" | "}") {
                return None;
            }
            let end = i + 1 + stream[i + 1..].iter().position(|v| v.text == ";")?;
            let args = stream[i + 1..=end].iter().map(|v| v.text).collect();
            let mut start = i - 1;
            while start > 0 && !matches!(stream[start - 1].text, ";" | "{" | "}") {
                start -= 1;
            }
            let preceding = stream[start..i].iter().map(|v| v.text).collect();
            found.entry(handler.to_owned()).or_default().push(Site {
                component,
                end: stream[end].end,
                args,
                preceding,
            });
        }
        if matched != unit.calls.len() {
            return None;
        }
    }
    Some(found)
}

pub fn observe(
    units: &[Component<'_>],
    batches: &[Batch],
    unions: &[(String, Union)],
    targets: &HashSet<String>,
) -> Result<Changes, String> {
    let mut result = Changes::default();
    let Some(found) = collect(units, targets) else {
        return Ok(result);
    };
    let mut edits: BTreeMap<usize, Vec<(usize, String)>> = BTreeMap::new();
    for (index, batch) in batches.iter().enumerate() {
        let number = index + 1;
        let entries = bindings(&batch.ops)?;
        let mut sites: Vec<_> = batch
            .handlers
            .iter()
            .filter_map(|(h, _)| found.get(h))
            .flatten()
            .collect();
        sites.sort_by_key(|s| (s.component, s.end));
        if sites.is_empty()
            || sites.len() != entries.len()
            || sites.iter().zip(&entries).any(|(s, (h, a, e))| {
                s.component != sites[0].component || s.args != format!("({h},null,{a},{e});")
            })
        {
            continue;
        }
        let records = journal(number, &entries, &[])?.records;
        for (site, body) in sites.into_iter().zip(records) {
            edits
                .entry(site.component)
                .or_default()
                .push((site.end, body));
        }
        result.batches.push(number);
    }
    for (area, (handler, _, direction, _, part)) in unions {
        let Some([site]) = found.get(handler).map(Vec::as_slice) else {
            continue;
        };
        let prefix = site
            .preceding
            .replace("UMSR47_RegionRect(", "RegionRect(")
            .replace("UMSR47_RegionCircle(", "RegionCircle(");
        if site.args != format!("({handler},null,{area},{direction});")
            || prefix != format!("RegionAddRegion({area},{part});")
        {
            continue;
        }
        edits
            .entry(site.component)
            .or_default()
            .push((site.end, record(area, handler)));
        result.unions.push(area.clone());
    }
    for (component, mut changes) in edits {
        let source = units[component].source;
        let view = ScalarText::new(source);
        changes.sort_by_key(|(end, _)| *end);
        let mut cursor = 0;
        let mut body = String::with_capacity(source.len());
        for (end, code) in changes {
            if end <= cursor {
                return Err("Overlapping region observer claims".into());
            }
            body.push_str(view.slice(cursor, end));
            body.push('\n');
            body.push_str(&code);
            body.push('\n');
            cursor = end;
        }
        body.push_str(&source[view.byte(cursor)..]);
        result.text.push((component, body));
    }
    Ok(result)
}
