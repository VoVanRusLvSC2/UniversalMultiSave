//! Independently reconstruct XML slot claims from the packed report. Do not
//! accept a planner's cached bindings as evidence for what made it into a map.
use super::{xml_path, Part, Slots};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Evidence {
    pub arrays: Vec<(String, Slots)>,
    pub children: Vec<Part>,
}

fn number(text: &str) -> Option<usize> {
    let value = text.parse::<usize>().ok()?;
    (text == value.to_string()).then_some(value)
}

fn binding(rule: &str, width: usize) -> Option<(usize, &str)> {
    let (slot, layout) = rule.strip_prefix("i0==")?.split_once(' ')?;
    let index = number(slot)?;
    (index < width && xml_path(layout)).then_some((index, layout))
}

fn roster(
    row: &str,
    items: &[(&str, &str)],
    handlers: &HashMap<&str, Vec<&str>>,
) -> Result<(String, Slots), String> {
    let fields = row.split('\t').collect::<Vec<_>>();
    let ["LayoutSlots50", "Control", path, size, kind, measured, callback, handle] = fields[..]
    else {
        return Err("Malformed startup XML roster".into());
    };
    let prefix = format!("Single startup binding {callback}, TriggerAddEventMapInit.");
    let width = number(size).ok_or_else(|| format!("Invalid startup width for {path}"))?;
    if !path.ends_with("[i0]")
        || !matches!(measured, "0" | "1")
        || !matches!(
            kind,
            "c_triggerControlTypePanel" | "c_triggerControlTypeButton"
        )
        || handlers
            .get(handle)
            .into_iter()
            .flatten()
            .filter(|s| s.starts_with(&prefix))
            .count()
            != 1
    {
        return Err(format!("Unverified startup roster for {path}"));
    }
    let mut cells = BTreeMap::new();
    let mut used = HashSet::new();
    for &(actual, rule) in items {
        let error = || format!("Invalid XML binding for {path}: {rule}");
        let (index, layout) = binding(rule, width).ok_or_else(error)?;
        if actual != kind
            || cells.insert(index, layout.into()).is_some()
            || !used.insert(layout.to_ascii_lowercase())
        {
            return Err(error());
        }
    }
    if cells.len() < 2 {
        return Err(format!("Incomplete XML bindings for {path}"));
    }
    Ok((
        path.into(),
        Slots {
            kind: kind.into(),
            width,
            sized: measured == "1",
            cells: cells.into_iter().collect(),
        },
    ))
}

fn attachment(
    row: &str,
    panels: &HashSet<&str>,
    anchors: &HashMap<String, HashSet<usize>>,
) -> Result<Part, String> {
    let fields = row.split('\t').collect::<Vec<_>>();
    let ["StockPart50", "Control", path, panel, kind, slots, offset, width, lo, hi] = fields[..]
    else {
        return Err("Malformed stock panel attachment".into());
    };
    let error = || format!("Unverified stock panel attachment {path}");
    let [Some(offset), Some(width), Some(low), Some(high)] = [offset, width, lo, hi].map(number)
    else {
        return Err(error());
    };
    let targets = anchors.get(slots).ok_or_else(error)?;
    if !panels.contains(panel)
        || !matches!(
            kind,
            "c_triggerControlTypeImage" | "c_triggerControlTypeLabel"
        )
        || width > 512
        || path.ends_with("[i0]") != (width > 0)
        || low >= high
        || high > width.max(1)
        || !(low..high).all(|n| {
            offset
                .checked_add(n)
                .is_some_and(|id| targets.contains(&id))
        })
    {
        return Err(error());
    }
    Ok(Part {
        path: path.into(),
        panel: panel.into(),
        kind: kind.into(),
        slots: slots.into(),
        offset,
        width,
        low,
        high,
    })
}

pub fn verify(rows: &[String]) -> Result<Evidence, String> {
    let mut handlers: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut bindings: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    let mut positions = HashMap::new();
    let mut panels = HashSet::new();
    let mut array_claims = HashSet::new();
    let mut child_claims = HashSet::new();
    let mut rosters = vec![];
    let mut parts = vec![];
    for line in rows {
        if line.starts_with("LayoutSlots50\t") {
            rosters.push(line);
            continue;
        }
        if line.starts_with("StockPart50\t") {
            parts.push(line);
            continue;
        }
        if let Some(path) = line.strip_prefix("StockPosition\tControl\t") {
            *positions.entry(path).or_insert(0usize) += 1;
            continue;
        }
        let mut fields = line.splitn(4, '\t');
        let Some(tag) = fields.next() else {
            continue;
        };
        if !matches!(tag, "LayoutBinding" | "Supported" | "StartupPosition48") {
            continue;
        }
        let (Some(kind), Some(path), Some(note)) = (fields.next(), fields.next(), fields.next())
        else {
            if tag == "LayoutBinding" {
                return Err("Malformed layout binding".into());
            }
            continue;
        };
        match (tag, kind) {
            ("LayoutBinding", _) => bindings.entry(path).or_default().push((kind, note)),
            ("Supported", "trigger") => handlers.entry(path).or_default().push(note),
            ("StartupPosition48", "Control") => {
                panels.insert(path);
            }
            ("Supported", "Control") => {
                if note.starts_with("Startup layout array.") && !array_claims.insert(path) {
                    return Err(format!("Duplicate startup layout array {path}"));
                }
                if note.starts_with("Startup panel child.") && !child_claims.insert(path) {
                    return Err(format!("Duplicate startup panel child {path}"));
                }
            }
            _ => {}
        }
    }
    let mut arrays = Vec::new();
    let mut anchors = HashMap::new();
    let mut symbols = HashSet::new();
    for row in rosters {
        let path = row.split('\t').nth(2).unwrap_or_default();
        if !array_claims.remove(path)
            || positions.get(path) != Some(&1)
            || !symbols.insert(Slots::symbol(path))
        {
            return Err(format!("Unverified startup roster for {path}"));
        }
        let items = bindings.remove(path).unwrap_or_default();
        let (name, layout) = roster(row, &items, &handlers)?;
        anchors.insert(name.clone(), layout.cells.iter().map(|(i, _)| *i).collect());
        arrays.push((name, layout));
    }
    if !array_claims.is_empty() {
        return Err("Missing or duplicate startup layout array".into());
    }
    let mut children = vec![];
    for row in parts {
        let part = attachment(row, &panels, &anchors)?;
        if !child_claims.remove(part.path.as_str()) || anchors.contains_key(&part.path) {
            return Err(format!("Unverified stock panel attachment {}", part.path));
        }
        children.push(part);
    }
    if !child_claims.is_empty() {
        return Err("Missing stock panel attachments".into());
    }
    Ok(Evidence { arrays, children })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<String> {
        vec![
            "StockPart50\tControl\timage\twindow\tc_triggerControlTypeImage\tbar[i0]\t2\t0\t0\t1",
            "LayoutSlots50\tControl\tbar[i0]\t4\tc_triggerControlTypeButton\t1\tStart\tready",
            "Supported\tControl\tbar[i0]\tStartup layout array.",
            "Supported\tControl\timage\tStartup panel child.",
            "Supported\ttrigger\tready\tSingle startup binding Start, TriggerAddEventMapInit.",
            "StockPosition\tControl\tbar[i0]",
            "StartupPosition48\tControl\twindow\t\"UI/Host\"",
            "LayoutBinding\tc_triggerControlTypeButton\tbar[i0]\ti0==2 \"UI/B\"",
            "LayoutBinding\tc_triggerControlTypeButton\tbar[i0]\ti0==1 \"UI/A\"",
        ]
        .into_iter()
        .map(String::from)
        .collect()
    }
    #[test]
    fn report_is_order_independent_but_requires_every_link() {
        let mut data = rows();
        data.reverse();
        assert_eq!(verify(&data).unwrap().children[0].offset, 2);
        for i in 0..data.len() {
            let mut damaged = data.clone();
            damaged.remove(i);
            assert!(verify(&damaged).is_err(), "removed {i}");
        }
    }
    #[test]
    fn reject_ambiguous_evidence_or_an_attachment_to_a_hole() {
        for value in [
            "i0==02 \"UI/B\"",
            "i0==1 \"UI/B\"",
            "i0==2 \"ui/a\"",
            "i0==3 \"UI/B\"",
        ] {
            let mut data = rows();
            data[7] = format!("LayoutBinding\tc_triggerControlTypeButton\tbar[i0]\t{value}");
            assert!(verify(&data).is_err());
        }
        for i in [0, 1, 2, 3, 4, 5, 7, 8] {
            let mut data = rows();
            data.push(data[i].clone());
            assert!(verify(&data).is_err());
        }
    }
}
