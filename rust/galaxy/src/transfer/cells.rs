//! Native arrays may contain several control kinds. Prove a total partition
//! of the declared axis before emitting any selector or per-slot contract.
use super::{registry::layout::declaration, Names};
use crate::keys::binding_key;
use std::collections::{BTreeMap, HashMap};

pub type Interval = (i64, i64, String);
pub type Choices = Vec<(String, Vec<Interval>)>;

#[derive(Default)]
pub struct Site {
    pub owner: Option<String>,
    pub limits: Vec<(i64, i64)>,
    pub kinds: Vec<String>,
    pub relative: bool,
}
impl Site {
    pub fn interval(&self) -> Option<Interval> {
        let ([(low, high)], [kind]) = (self.limits.as_slice(), self.kinds.as_slice()) else {
            return None;
        };
        Some((*low, *high, kind.clone()))
    }
}

pub fn selector(path: &str) -> String {
    format!("UMSF48_Cell{}", binding_key(path, "Control"))
}

pub fn definition(path: &str, parts: &[Interval]) -> String {
    let mut text = format!("int {}(int slot) {{", selector(path));
    for (lo, hi, kind) in parts {
        text.push_str(&format!(
            "\n    if (slot>={lo} && slot<={hi}) {{ return {kind}; }}"
        ));
    }
    text.push_str("\n    return -1;\n}");
    text
}

pub fn valid(parts: &[Interval]) -> bool {
    let mut next = 0;
    for (low, high, kind) in parts {
        if *low != next
            || high < low
            || !matches!(
                kind.strip_prefix("c_triggerControlType"),
                Some("Button" | "Label" | "CheckBox" | "Image" | "ProgressBar")
            )
        {
            return false;
        }
        let Some(n) = high.checked_add(1) else {
            return false;
        };
        next = n;
    }
    next > 0
}

pub fn candidates(sites: &[Site], dimensions: BTreeMap<String, i64>) -> Choices {
    let mut grouped: HashMap<&str, Vec<&Site>> = HashMap::new();
    for site in sites {
        if let Some(owner) = &site.owner {
            grouped.entry(owner).or_default().push(site);
        }
    }
    dimensions
        .into_iter()
        .filter_map(|(path, limit)| {
            if !path.ends_with("[i0]") || limit <= 0 {
                return None;
            }
            let entries = grouped.get(declaration(&path).as_str())?;
            if entries.iter().any(|e| e.relative) {
                return None;
            }
            let mut parts = entries
                .iter()
                .map(|e| e.interval())
                .collect::<Option<Vec<_>>>()?;
            parts.sort();
            (valid(&parts) && parts.last()?.1 == limit - 1).then_some((path, parts))
        })
        .collect()
}

pub fn emit(choices: Choices, active: &Names) -> (Vec<String>, Vec<String>) {
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    for (path, parts) in choices {
        if !active.contains(&path) {
            continue;
        }
        lines.push(definition(&path, &parts));
        for (lo, hi, kind) in parts {
            rows.push(format!("CellRange48\tControl\t{path}\t{lo}\t{hi}\t{kind}"));
        }
    }
    (lines, rows)
}

pub fn ranges(rows: &[String]) -> Result<HashMap<&str, Vec<Interval>>, String> {
    let mut by_field = HashMap::new();
    for line in rows {
        if let Some(rest) = line.strip_prefix("CellRange48\t") {
            let fields: Vec<_> = rest.split('\t').collect();
            let ["Control", path, low, high, native] = fields.as_slice() else {
                return Err(format!("Invalid cell row {line}"));
            };
            let parse = |s: &str| {
                s.parse::<i64>()
                    .map_err(|_| format!("Invalid cell boundary for {path}"))
            };
            by_field.entry(*path).or_insert_with(Vec::new).push((
                parse(low)?,
                parse(high)?,
                native.to_string(),
            ));
        }
    }
    for (path, parts) in &by_field {
        if !valid(parts) {
            return Err(format!("Invalid cell intervals for {path}"));
        }
    }
    Ok(by_field)
}

/// Verify the selector against the tokenized final script. A second body
/// with different bounds must not hide behind a single matching definition.
pub fn verify(words: &[&str], rows: &[String]) -> Result<Names, String> {
    let partitions = ranges(rows)?;
    let mut verified = Names::new();
    for (path, parts) in partitions {
        let name = selector(path);
        let text = definition(path, &parts);
        let recipe = crate::tokens(&text)
            .map(|t| t.map(|x| x.text).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut starts = words
            .windows(3)
            .enumerate()
            .filter_map(|(i, w)| (w[0] == "int" && w[1] == name && w[2] == "(").then_some(i));
        let matches =
            starts.next().and_then(|i| words.get(i..i + recipe.len())) == Some(recipe.as_slice());
        if !matches || starts.next().is_some() {
            return Err(format!("Changed cell selector for {path}"));
        }
        let mut routes = rows
            .iter()
            .filter_map(|r| r.strip_prefix("LiveControl48\tControl\t"))
            .filter_map(|r| r.split_once('\t'))
            .filter(|(p, _)| *p == path);
        let want = format!("{name}(i0)");
        if routes
            .next()
            .and_then(|(_, r)| r.split_once('\t'))
            .map(|(_, n)| n)
            != Some(want.as_str())
            || routes.next().is_some()
        {
            return Err(format!("Missing mixed control route for {path}"));
        }
        verified.insert(path.to_owned());
    }
    Ok(verified)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_partitions_never_emit_a_selector() {
        let mut site = Site {
            owner: Some("grid[]".into()),
            kinds: vec!["c_triggerControlTypeLabel".into()],
            limits: vec![(0, 2)],
            relative: false,
        };
        let count = |s: &Site| {
            candidates(
                std::slice::from_ref(s),
                BTreeMap::from([("grid[i0]".into(), 3)]),
            )
            .len()
        };
        assert_eq!(count(&site), 1);
        site.limits.push((0, 2));
        assert_eq!(count(&site), 0);
        site.limits = vec![(1, 2)];
        assert_eq!(count(&site), 0);
        site.limits = vec![(0, 2)];
        site.kinds.push("c_triggerControlTypeImage".into());
        assert_eq!(count(&site), 0);
    }
}
