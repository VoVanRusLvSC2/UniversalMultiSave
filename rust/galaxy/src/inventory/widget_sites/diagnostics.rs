//! Explanatory evidence is independent from permission to replay a control.
//! Offsets and owner IDs are local to one include, even for identical names.
use super::{Owner, Publication};
use crate::source::ScalarText;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

pub type Site = (String, String, usize, String);
pub type Placement = (String, usize, String, String);
pub type Helper = (String, String, usize, String, usize, usize, String);
pub type Function = (usize, usize, String);

fn breaks(text: &str) -> Vec<usize> {
    text.chars()
        .enumerate()
        .filter_map(|(i, c)| (c == '\n').then_some(i))
        .collect()
}
fn line(lines: &[usize], offset: usize) -> usize {
    lines.partition_point(|p| *p < offset) + 1
}

#[derive(Default)]
pub struct Diagnostics {
    pub anonymous: Vec<Site>,
    pub helpers: Vec<Helper>,
    pub placements: Vec<Placement>,
}
impl Diagnostics {
    pub fn render(
        mut self,
        path: &str,
        source: &str,
        captured: &HashSet<Publication>,
    ) -> Result<String, String> {
        if self.anonymous.is_empty() && self.helpers.is_empty() {
            return Ok(String::new());
        }
        let view = ScalarText::new(source);
        let len = source.chars().count();
        let lines = breaks(source);
        let mut output = String::new();
        self.anonymous.sort_by_key(|r| r.2);
        for (parent, creator, pos, owner) in self.anonymous {
            let n = line(&lines, pos);
            if !captured.contains(&(parent.clone(), creator.clone(), n)) {
                writeln!(
                    output,
                    "UnboundDialogChild\t{path}\t{owner}\t{parent}\t{creator}\tline {n}"
                )
                .unwrap();
            }
        }
        let positions: HashMap<_, _> = self
            .placements
            .into_iter()
            .map(|(name, pos, x, y)| (name, (pos, x, y)))
            .collect();
        let mut order = vec![];
        let mut affected: HashMap<String, Vec<String>> = HashMap::new();
        self.helpers.sort_by_key(|r| r.5);
        for (field, helper, slot, parent, created, assigned, owner) in self.helpers {
            if created >= len
                || assigned >= len
                || !source[view.byte(created)..].starts_with(&helper)
                || !source[view.byte(assigned)..].starts_with("DialogControlLastCreated")
            {
                return Err(format!("Mismatched helper assignment span in {path}"));
            }
            let tag = if !parent.is_empty() && !parent.contains('?') {
                "ControlHelperBinding"
            } else {
                "ControlHelperOrigin"
            };
            let first = line(&lines, created);
            writeln!(output,"{tag}\t{path}\t{owner}\t{field}\t{helper}\targ {slot}\t{parent}\tcall line {first}\tbinding line {}",line(&lines,assigned)).unwrap();
            if field.contains("[]") && positions.contains_key(&helper) {
                if !affected.contains_key(&helper) {
                    order.push(helper.clone());
                }
                affected
                    .entry(helper)
                    .or_default()
                    .push(format!("{owner}.{field} (line {first})"));
            }
        }
        for name in order {
            let (pos, x, y) = &positions[&name];
            let sites = &affected[&name];
            writeln!(output,"ControlPositionBranch\t{path}\t{name}\tif line {}\tEmpty true branch keeps ({x}, {y}). Repeated controls may overlap.\t{} indexed assignments\t{}",line(&lines,*pos),sites.len(),sites.join(", ")).unwrap();
        }
        Ok(output)
    }
}

#[derive(Default)]
pub struct Suspended {
    pub owners: Vec<Owner>,
    pub aliases: HashMap<usize, String>,
    pub retirements: Vec<Site>,
    pub locals: Vec<(usize, String)>,
    pub waits: HashMap<String, Vec<usize>>,
}
impl Suspended {
    pub fn render(mut self, source: &str, filename: &str) -> Result<Vec<String>, String> {
        if self.locals.is_empty() {
            return Ok(vec![]);
        }
        let mut children: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut origins: HashMap<String, HashSet<String>> = HashMap::new();
        for (site, (field, kind, parent)) in self.owners.into_iter().enumerate() {
            if kind != "Control" {
                continue;
            }
            let host = self.aliases.remove(&site).unwrap_or(parent);
            children
                .entry(host.clone())
                .or_default()
                .insert(field.clone());
            origins.entry(field).or_default().insert(host);
        }
        self.locals.sort();
        let lines = breaks(source);
        let mut output = vec![];
        for (index, host) in self.locals {
            let (local, _, stop, function) = self
                .retirements
                .get(index)
                .ok_or("Unknown local retirement site")?;
            let start = host
                .strip_prefix('#')
                .and_then(|v| v.parse::<usize>().ok())
                .ok_or("Invalid dialog owner offset")?;
            let Some(fields) = children.get(&host) else {
                continue;
            };
            let Some(waits) = self.waits.get(function) else {
                continue;
            };
            let pauses = waits
                .iter()
                .filter(|pos| start < **pos && **pos < *stop)
                .count();
            if pauses == 0 {
                continue;
            }
            for field in fields {
                let sites = if origins[field].len() > 1 {
                    "multiple parent sites"
                } else {
                    "single parent site"
                };
                output.push(format!("SuspendedDialog49\tControl\t{field}\t{function}\t{local}\t{filename}:{}-{}\t{pauses} Wait sites\t{sites}",line(&lines,start),line(&lines,*stop)));
            }
        }
        Ok(output)
    }
}

/// File order is meaningful only inside one callback for one named owner.
/// A different callback can run while the first is suspended.
pub fn siblings(
    mut functions: Vec<Function>,
    sites: Vec<Site>,
    targets: &HashMap<String, String>,
) -> Vec<Vec<String>> {
    let mut matched: Vec<_> = sites
        .into_iter()
        .filter_map(|(owner, target, pos, _)| {
            (targets.get(&target) == Some(&owner)).then_some((pos, owner, target))
        })
        .collect();
    matched.sort();
    functions.sort();
    let mut functions = functions.into_iter().peekable();
    let mut slots = HashMap::new();
    let mut groups: Vec<Vec<String>> = vec![];
    for (pos, owner, target) in matched {
        while functions.peek().is_some_and(|f| f.1 <= pos) {
            functions.next();
        }
        if let Some((start, _, _)) = functions.peek().filter(|f| f.0 <= pos) {
            let slot = slots.entry((*start, owner)).or_insert_with(|| {
                groups.push(vec![]);
                groups.len() - 1
            });
            groups[*slot].push(target);
        }
    }
    groups.retain(|group| group.len() > 1);
    groups
}

/// A pending getter is diagnostic evidence only. Resolve its source location
/// without granting a constructor when several projections share a shape.
pub fn pending_slots(
    source: &str,
    mut sites: Vec<Publication>,
    report: &[String],
) -> Result<Vec<String>, String> {
    use crate::transfer::registry::layout::declaration;
    if sites.is_empty() {
        return Ok(vec![]);
    }
    let mut paths = HashMap::new();
    for row in report {
        let Some((path, _)) = row
            .strip_prefix("Partial\tControl\t")
            .and_then(|s| s.split_once('\t'))
        else {
            continue;
        };
        paths
            .entry(declaration(path))
            .and_modify(|previous| {
                if *previous != Some(path) {
                    *previous = None
                }
            })
            .or_insert(Some(path));
    }
    let lines = breaks(source);
    let len = source.chars().count();
    let mut out = vec![];
    sites.sort_by_key(|r| r.2);
    for (name, cell, pos) in sites {
        if pos >= len {
            return Err(format!("Pending control outside source at {pos}"));
        }
        if let Some(Some(path)) = paths.get(&name) {
            out.push(format!("PendingControlSlot50\tControl\t{path}\t{cell}\tMapScript.galaxy:{}\tFixed destination. Last-created handle requires a separate binding proof.",line(&lines,pos)));
        }
    }
    Ok(out)
}

#[test]
fn pending_cells_use_scalar_coordinates_and_reject_ambiguous_names() {
    let source = "🔬 Ж\nX";
    let inputs = vec![("x[]".into(), "4".into(), 4)];
    let rows = [
        "Partial\tControl\tx[i]\tExisting control",
        "Partial\tControl\tx[j]\tExisting control",
    ]
    .map(String::from);
    assert!(
        pending_slots(source, inputs.clone(), &rows[..1]).unwrap()[0]
            .contains("\tMapScript.galaxy:2\t")
    );
    assert!(pending_slots(source, inputs.clone(), &rows)
        .unwrap()
        .is_empty());
    assert!(pending_slots("X", inputs, &rows).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_callbacks_never_supply_sibling_order() {
        let functions = vec![(30, 80, "b".into()), (0, 20, "a".into())];
        let sites = [("x", 14), ("y", 12), ("z", 31)]
            .map(|(n, p)| ("w".into(), n.into(), p, String::new()))
            .to_vec();
        let targets = ["x", "y", "z"]
            .into_iter()
            .map(|v| (v.to_string(), "w".to_string()))
            .collect();
        assert_eq!(siblings(functions, sites, &targets), vec![vec!["y", "x"]]);
    }
    #[test]
    fn bad_helper_span_is_rejected() {
        let mut info = Diagnostics::default();
        info.helpers.push((
            "button".into(),
            "Setup".into(),
            1,
            "panel".into(),
            2,
            99,
            "fn".into(),
        ));
        assert!(info.render("ui", "🦀 Setup()", &HashSet::new()).is_err());
    }
}
