//! Join per-tree alias, constructor and lifetime evidence before publishing
//! any status change. Missing/ambiguous writers always leave a field pending.
use super::{
    art_order, ascii_json,
    dialogs::{retirement, Families},
    startup_rosters as roster, Fields, Names, Routes,
};
use crate::{keys::binding_key, packed::tokens};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
mod builders;

pub type Triple = (String, String, String);
pub type Pending = HashMap<String, usize>;
pub type Chain = Vec<String>;

#[derive(Default)]
pub struct Effects {
    pub count: usize,
    pub writes: Vec<String>,
    pub children: bool,
    pub escapes: Vec<String>,
}

pub struct Family {
    pub parent: String,
    pub members: Vec<String>,
    pub route: Chain,
    pub elapsed: bool,
    pub sites: HashSet<usize>,
}
#[derive(Default)]
pub struct Evidence {
    pub sources: Vec<(String, Chain, String)>,
    pub owners: Vec<Triple>,
    pub effects: HashMap<String, Effects>,
    pub unknown: Names,
    pub unbound: Names,
    pub closed: Names,
    pub borrowed: HashMap<String, Names>,
    pub retained: Names,
    pub eager: Families,
    pub projected: Vec<(String, Vec<roster::Slot>, Vec<String>)>,
    pub bounded: Vec<(String, Vec<roster::Range>, Vec<String>)>,
    pub families: Vec<Family>,
}

#[derive(Default)]
pub struct Graph {
    pub windows: Families,
    pub private: Names,
    pub built: HashMap<String, Triple>,
    pub edges: Routes,
    pub builders: Vec<(String, String)>,
    pub triggers: Routes,
    pub includes: Names,
    pub clocks: Routes,
    pub candidate: Pending,
    pub isolated: Pending,
    pub clock_installed: bool,
}

pub type Fixed = (String, Chain, String);
pub type Cell = (String, usize, usize);
pub type Group = (String, Vec<String>, Option<String>);
#[derive(Default)]
pub struct Output {
    pub fixed: Vec<Fixed>,
    pub cells: Vec<Cell>,
    pub groups: Vec<Group>,
    pub code: Vec<String>,
    pub notes: Vec<String>,
    pub edits: Vec<(usize, String)>,
}

struct Analysis<'a> {
    facts: &'a Evidence,
    graph: &'a Graph,
    report: &'a [String],
    rows: &'a Fields,
    supported: HashSet<&'a str>,
    projected: HashSet<&'a str>,
    pending: HashMap<&'a str, Option<usize>>,
}
fn shape(name: &str) -> String {
    let mut result = String::new();
    let mut remaining = name;
    while let Some((head, tail)) = remaining.split_once('[') {
        let Some((_, end)) = tail.split_once(']') else {
            break;
        };
        result += head;
        result += "[]";
        remaining = end;
    }
    result + remaining
}
fn number(s: &str) -> Option<usize> {
    s.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| s.parse().ok())
        .flatten()
}
fn literal(path: &str) -> Option<(String, usize)> {
    let (base, i) = path.strip_suffix(']')?.split_once('[')?;
    if i.len() > 9
        || base.split('.').any(|p| {
            p.is_empty()
                || p.as_bytes()[0].is_ascii_digit()
                || !p.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
        })
    {
        return None;
    }
    let cell = number(i)?;
    (cell.to_string() == i).then(|| (format!("{base}[i0]"), cell))
}
pub(crate) fn valid_clock(clock: &str) -> bool {
    clock.strip_prefix("OnceClock").is_some_and(|s| {
        s.len() == 14
            && s.bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
    })
}
fn supported_effect(method: &str) -> bool {
    matches!(
        method,
        "DialogSetVisible"
            | "DialogIsVisible"
            | "DialogGetWidth"
            | "DialogGetHeight"
            | "DialogSetPosition"
            | "DialogSetSize"
            | "DialogSetEnabled"
            | "DialogSetTransparency"
            | "DialogGetTransparency"
    )
}

impl<'a> Analysis<'a> {
    fn new(facts: &'a Evidence, graph: &'a Graph, report: &'a [String], rows: &'a Fields) -> Self {
        let mut supported = HashSet::new();
        let mut projected = HashSet::new();
        let mut pending = HashMap::new();
        for (i, line) in report.iter().enumerate() {
            let mut fields = line.split('\t');
            match (fields.next(), fields.next(), fields.next()) {
                (Some("Supported"), Some("Control"), Some(field)) => {
                    supported.insert(field);
                }
                (Some("GraphControl49"), Some("Control"), Some(field)) => {
                    projected.insert(field);
                }
                (Some("Partial"), Some("Dialog"), Some(field)) => {
                    pending
                        .entry(field)
                        .and_modify(|v| *v = None)
                        .or_insert(Some(i));
                }
                _ => {}
            }
        }
        Self {
            facts,
            graph,
            report,
            rows,
            supported,
            projected,
            pending,
        }
    }
    fn checked(&self, path: &str, pending: Option<&Pending>) -> Option<usize> {
        let index = self.pending.get(path).copied().flatten()?;
        if let Some(table) = pending {
            return (table.get(path) == Some(&index)).then_some(index);
        }
        (self.report[index] == format!("Partial\tDialog\t{path}\tExisting window")).then_some(index)
    }
    fn startup(&self, route: &[String], elapsed: bool) -> bool {
        let [callback, handle] = route else {
            return false;
        };
        let event = if elapsed {
            "TriggerAddEventTimeElapsed"
        } else {
            "TriggerAddEventMapInit"
        };
        let label =
            format!("Supported\ttrigger\t{handle}\tSingle startup binding {callback}, {event}.");
        self.graph.triggers.get(handle) == Some(callback)
            && self.report.iter().any(|r| r.starts_with(&label))
    }
    fn fixed(&self, eager: &[builders::Builder], out: &mut Output) {
        let mut sites = HashMap::new();
        let mut indexed = HashMap::new();
        for (name, chain, helper) in &self.facts.sources {
            sites
                .entry(name.as_str())
                .and_modify(|v| *v = None)
                .or_insert(Some((chain, helper)));
            if let Some((field, cell)) = literal(name) {
                indexed
                    .entry(field)
                    .and_modify(|v| *v = None)
                    .or_insert(Some((name, cell)));
            }
        }
        let limits = self.widths("Dialog");
        let roots = self
            .graph
            .windows
            .iter()
            .map(|(p, c)| (p, c, None))
            .chain(eager.iter().map(|b| (&b.name, &b.members, Some(b))));
        for (path, children, builder) in roots {
            let Some(index) = self.checked(path, builder.map(|_| &self.graph.candidate)) else {
                continue;
            };
            if children.is_empty() || !children.iter().all(|c| self.supported.contains(c.as_str()))
            {
                continue;
            }
            let mut cell = None;
            let name = shape(path);
            let slot = if path.contains('[') {
                let Some(&(slot, i)) = indexed.get(path).and_then(Option::as_ref) else {
                    continue;
                };
                let Some(&size) = limits.get(path.as_str()) else {
                    continue;
                };
                if i >= size
                    || children
                        .iter()
                        .any(|c| self.graph.edges.get(c) != Some(slot))
                {
                    continue;
                }
                cell = Some((i, size));
                slot
            } else {
                path
            };
            let Some(&(chain, helper)) = sites.get(slot.as_str()).and_then(Option::as_ref) else {
                continue;
            };
            let root = path.split(['.', '[']).next().unwrap_or(path);
            let imports = &self.graph.includes;
            if self.facts.unknown.contains(&name)
                || chain.len() < 3
                || chain.last().is_none_or(|s| s != "InitMap")
                || !self.startup(&chain[..2], false)
                || imports.contains(root)
                || imports.contains(helper)
                || chain.iter().any(|n| imports.contains(n))
            {
                continue;
            }
            let Some(effect) = self.facts.effects.get(&name) else {
                continue;
            };
            let borrowed = self.facts.borrowed.get(path).is_some_and(|allowed| {
                !allowed.is_empty()
                    && allowed.is_disjoint(imports)
                    && effect
                        .escapes
                        .iter()
                        .all(|f| f == "BinaryExpression" || allowed.contains(f))
            });
            let retained = !borrowed
                && effect.escapes == ["UMSL47_HideDialog"]
                && self.facts.retained.contains(path);
            if effect.count != 1
                || (!effect.escapes.is_empty() && !borrowed && !retained)
                || !effect.writes.iter().all(|f| supported_effect(f))
            {
                continue;
            }
            if let Some((i, size)) = cell {
                out.cells.push((path.clone(), i, size));
                out.notes
                    .push(format!("FixedCell49\tDialog\t{path}\t{i}\t{size}"));
            }
            if let Some(b) = builder {
                out.notes.push(format!(
                    "FixedBuilder50\tDialog\t{path}\t{}",
                    children.join(",")
                ));
                out.notes.extend(b.note.clone());
            }
            if retained {
                out.notes.push(format!("FixedHide50\tDialog\t{path}"));
            }
            out.fixed
                .push((path.clone(), chain.clone(), helper.clone()));
            out.edits.push((index,format!("Supported\tDialog\t{path}\tFixed startup window. Constructor, child ownership, mapped visibility, flags and layout checked.")));
            out.notes.push(format!(
                "FixedWindow49\tDialog\t{path}\t{helper}\t{}",
                chain.join("\t")
            ));
        }
    }

    fn widths(&self, role: &str) -> HashMap<&str, usize> {
        self.rows
            .iter()
            .filter_map(|(name, kind, dims)| {
                let [(axis, n)] = dims.as_slice() else {
                    return None;
                };
                (axis == "i0" && kind == role && name.ends_with("[i0]"))
                    .then_some((name.as_str(), number(n)?))
            })
            .collect()
    }

    fn atomic(&self, registry: &super::registry::Registry, out: &mut Output) {
        let controls = self.widths("Control");
        let dialogs = self.widths("Dialog");
        let imports = &self.graph.includes;
        let mut clock_installed = self.graph.clock_installed;
        let mut chosen = HashSet::new();
        let mut duplicate = HashSet::new();
        for f in &self.facts.families {
            if !chosen.insert(&f.parent) {
                duplicate.insert(&f.parent);
            }
        }
        for f in &self.facts.families {
            let parent = &f.parent;
            let indexed = parent.ends_with("[i0]");
            let children = &f.members;
            if duplicate.contains(parent)
                || children.is_empty()
                || f.route.last().is_none_or(|s| s != "InitMap")
            {
                continue;
            }
            let origin = (indexed && self.graph.isolated.contains_key(parent))
                .then_some(&self.graph.isolated);
            let Some(index) = self.checked(parent, origin) else {
                continue;
            };
            if out.edits.iter().any(|(i, _)| *i == index) {
                continue;
            }
            if indexed {
                let Some(&size) = dialogs.get(parent.as_str()) else {
                    continue;
                };
                if size == 0
                    || f.sites.len() != children.len()
                    || parent.contains('.')
                    || children.iter().any(|c| {
                        c.contains('.')
                            || controls.get(c.as_str()) != Some(&size)
                            || self.graph.edges.get(c) != Some(parent)
                    })
                {
                    continue;
                }
            }
            let Some((_, owned)) = self.graph.windows.iter().find(|(p, _)| p == parent) else {
                continue;
            };
            if owned.len() != children.len()
                || !children.iter().all(|c| {
                    owned.contains(c)
                        && self.supported.contains(c.as_str())
                        && self.projected.contains(c.as_str())
                })
            {
                continue;
            }
            let key = shape(parent);
            let keys: Vec<_> = children.iter().map(|c| shape(c)).collect();
            let paths: HashSet<_> = keys.iter().chain([&key]).collect();
            if paths.len() != children.len() + 1
                || paths
                    .iter()
                    .any(|p| imports.contains(*p) || imports.contains(p.split('[').next().unwrap()))
                || f.route.iter().any(|n| imports.contains(n))
            {
                continue;
            }
            if !self
                .facts
                .effects
                .get(&key)
                .is_some_and(|e| e.count == 1 && e.escapes.is_empty())
                || !registry.private(&key, keys, &f.sites, &HashMap::new())
            {
                continue;
            }
            let clock = if f.elapsed {
                if !indexed || f.route.len() < 3 || !self.startup(&f.route[..2], true) {
                    continue;
                }
                let Some(c) = self
                    .graph
                    .clocks
                    .get(&f.route[1])
                    .filter(|s| valid_clock(s))
                else {
                    continue;
                };
                Some(c.clone())
            } else {
                if !f.route.windows(2).any(|p| self.startup(p, false)) {
                    continue;
                }
                None
            };
            let retired = retirement(
                vec![(parent.clone(), children.clone())],
                &children.iter().cloned().collect(),
                imports,
                &Routes::new(),
                indexed,
            );
            if retired.owners.is_empty() {
                continue;
            }
            out.code.extend(retired.code);
            out.notes.extend(retired.notes);
            if let Some(c) = &clock {
                if !clock_installed {
                    out.code.push(galaxy!("OnceWindow50").to_owned());
                    clock_installed = true;
                }
                out.notes.push(format!(
                    "OnceWindow50\tDialog\t{parent}\t{}\t{c}",
                    f.route[1]
                ));
            }
            out.groups.push((parent.clone(), children.clone(), clock));
            out.edits.push((index,format!("Supported\tDialog\t{parent}\tAtomic startup family. Explicit absence, ordered stock children and layout checked.")));
            out.notes.push(format!(
                "AtomicWindow50\tDialog\t{parent}\t{}\t{}",
                children.join(","),
                f.route.join("\t")
            ));
        }
    }
}

pub fn bind(
    facts: &Evidence,
    graph: &Graph,
    rows: &Fields,
    report: &[String],
    registry: Option<&super::registry::Registry>,
    guard: impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<Output, String> {
    let analysis = Analysis::new(facts, graph, report, rows);
    let mut out = Output::default();
    let eager = analysis.builders(guard)?;
    analysis.fixed(&eager, &mut out);
    if let Some(registry) = registry {
        analysis.atomic(registry, &mut out);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_creator_or_report_never_grants_startup_ownership() {
        let mut facts = Evidence::default();
        facts.sources.push((
            "panel".into(),
            vec!["Boot".into(), "start".into(), "InitMap".into()],
            "DialogCreate".into(),
        ));
        facts.effects.insert(
            "panel".into(),
            Effects {
                count: 1,
                ..Default::default()
            },
        );
        let mut graph = Graph::default();
        graph.windows.push(("panel".into(), vec!["ok".into()]));
        graph.triggers.insert("start".into(), "Boot".into());
        let mut report = vec![
            "Partial\tDialog\tpanel\tExisting window".into(),
            "Supported\tControl\tok\tButton".into(),
            "Supported\ttrigger\tstart\tSingle startup binding Boot, TriggerAddEventMapInit."
                .into(),
        ];
        let run = |facts: &Evidence, report: &[String]| {
            bind(facts, &graph, &vec![], report, None, |_, _| unreachable!())
                .unwrap()
                .edits
                .len()
        };
        assert_eq!(run(&facts, &report), 1);
        report.push("Partial\tDialog\tpanel\tOther writer".into());
        assert_eq!(run(&facts, &report), 0);
        report.pop();
        facts.sources.push(facts.sources[0].clone());
        assert_eq!(run(&facts, &report), 0);
    }
}
