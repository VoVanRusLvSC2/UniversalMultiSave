//! Close a projection only when constructor, operations, event routes and
//! placement are all covered. A plan returns edits, never a rewritten report:
//! the caller may still own typed evidence on untouched rows.
use super::{
    profiles::{self, Meter},
    registry::layout::declaration,
    Names, Routes,
};
use std::collections::{BTreeSet, HashMap, HashSet};

const RELATIVE: &str = "DialogControlSetPositionRelative";
#[derive(Default, Debug, Clone)]
pub struct Effects {
    pub makers: Vec<String>,
    pub writes: Vec<String>,
    pub events: Vec<String>,
    pub escapes: Vec<String>,
    pub baseline: Names,
}
#[derive(Default)]
pub struct Sites {
    pub owners: Vec<String>,
    pub named: Vec<(usize, String)>,
    pub relative: Vec<(usize, String)>,
    pub effects: Vec<(String, Effects)>,
    pub selections: Vec<(Vec<String>, (String, Effects))>,
    pub checked: Vec<String>,
}
#[derive(Default)]
pub struct Graph {
    pub edges: Vec<(String, String, String)>,
    pub delayed: HashMap<String, Vec<String>>,
    pub fixed: HashMap<String, i64>,
    pub capacities: HashMap<String, usize>,
    pub anchors: HashMap<String, Names>,
    pub aliases: Vec<(String, String)>,
    pub native: Routes,
    pub displaced: Names,
    pub includes: Names,
    pub panels: Routes,
}
#[derive(Default, Debug)]
pub struct Patch {
    pub replace: Vec<(usize, String)>,
    pub append: Vec<String>,
    pub samples: HashMap<String, u32>,
    pub panels: HashMap<String, (String, String)>,
    pub named: HashMap<String, (String, usize)>,
    pub profiles: Names,
}

type RouteSet = HashSet<(String, String)>;
pub fn routes(rows: &[String], projected_only: bool) -> RouteSet {
    rows.iter()
        .filter_map(|line| {
            let mut r = line.split('\t');
            let category = r.next()?;
            let include = match category {
                "ClickRoute48" | "LocalClick49" | "IndexedClick49" | "ReverseClick49"
                | "ExcludedClick49" | "PredicateClick49" | "ProjectedPointer49"
                | "HelperClick74" => true,
                "ProjectedChecked49" => projected_only,
                "ChildClick49" | "ChildReverseClick57" | "ChildChecked49" | "ChildPointer50" => {
                    !projected_only
                }
                _ => false,
            };
            if !include {
                return None;
            }
            Some((r.nth(1)?.into(), r.nth(1)?.into()))
        })
        .collect()
}

fn base(path: &str) -> &str {
    path.split(['[', '.']).next().unwrap_or("")
}
fn list(entries: &[String]) -> String {
    // Match historical human-readable diagnostics. These names originate
    // in the AST, never in the code emitter.
    let quoted = entries
        .iter()
        .map(|s| {
            let mark = if s.contains('\'') && !s.contains('"') {
                '"'
            } else {
                '\''
            };
            let safe = s
                .replace('\\', "\\\\")
                .replace(mark, &format!("\\{mark}"))
                .replace('\n', "\\n")
                .replace('\t', "\\t")
                .replace('\r', "\\r");
            format!("{mark}{safe}{mark}")
        })
        .collect::<Vec<_>>();
    format!("[{}]", quoted.join(", "))
}

pub fn unresolved(
    delayed: &HashMap<String, Vec<String>>,
    path: &str,
    reasons: &[String],
) -> Vec<String> {
    let shape = declaration(path);
    reasons
        .iter()
        .filter(|reason| {
            !reason
                .strip_prefix("dispatch:")
                .and_then(|id| delayed.get(id))
                .is_some_and(|targets| targets.iter().any(|target| declaration(target) == shape))
        })
        .cloned()
        .collect()
}

/// Keep the AST row index so both builder and graph paths reuse the same
/// evidence, including properties not converted by the bridge.
pub type SelectionMap<'a> = HashMap<&'a str, (Vec<String>, usize)>;
pub fn selection_uses<'a>(sites: &'a Sites, graph: &Graph) -> SelectionMap<'a> {
    let mut counts = HashMap::new();
    for field in &sites.owners {
        *counts.entry(field).or_insert(0usize) += 1;
    }
    let mut aliases: HashMap<String, Routes> = HashMap::new();
    for (dest, src) in &graph.aliases {
        aliases
            .entry(declaration(src))
            .or_default()
            .insert(declaration(dest), dest.clone());
    }
    let mut result = HashMap::new();
    for (index, (peers, (name, fact))) in sites.selections.iter().enumerate() {
        let Some(claims) = aliases.get(name) else {
            continue;
        };
        if !matches!(fact.makers.as_slice(),[m] if matches!(m.as_str(),"libNtve_gf_CreateDialogItemButton"|"libNtve_gf_CreateDialogItemImage"))
            || counts.get(name) != Some(&1)
            || claims.is_empty()
            || !fact.escapes.is_empty()
            || fact.writes.iter().any(|w| w == "DialogControlDestroy")
            || peers
                .iter()
                .any(|n| counts.contains_key(n) || !claims.contains_key(n))
            || peers.iter().collect::<HashSet<_>>().len() != claims.len()
            || claims
                .values()
                .any(|s| graph.includes.contains(s.split('[').next().unwrap()))
        {
            continue;
        }
        let mut paths: Vec<_> = claims.values().cloned().collect();
        paths.sort();
        result.insert(name.as_str(), (paths, index));
    }
    result
}

struct Placement<'a> {
    graph: &'a Graph,
    edges: HashMap<&'a str, (&'a str, &'a str)>,
    paths: HashMap<String, &'a str>,
    named: Routes,
    relative: HashMap<String, Names>,
}

impl<'a> Placement<'a> {
    fn new(graph: &'a Graph, sites: &Sites) -> Result<Self, String> {
        let mut edges = HashMap::new();
        let mut paths = HashMap::new();
        for (path, owner, expression) in &graph.edges {
            edges.insert(path.as_str(), (owner.as_str(), expression.as_str()));
            paths.insert(declaration(path), path.as_str());
        }
        let mut named = Routes::new();
        let mut relative: HashMap<String, Names> = HashMap::new();
        let site = |i: usize| {
            sites
                .owners
                .get(i)
                .cloned()
                .ok_or_else(|| format!("Unknown control allocation site {i}"))
        };
        for (i, parent) in &sites.named {
            named.insert(site(*i)?, parent.clone());
        }
        for (i, parent) in &sites.relative {
            relative
                .entry(site(*i)?)
                .or_default()
                .insert(parent.clone());
        }
        Ok(Self {
            graph,
            edges,
            paths,
            named,
            relative,
        })
    }
    fn local(&self, path: &str) -> bool {
        self.edges.get(path).is_some_and(|(owner, _)| {
            !self.graph.includes.contains(base(owner)) && !self.graph.includes.contains(base(path))
        })
    }
    fn panel(&self, path: &str) -> Option<(String, String)> {
        let hosts = self.relative.get(path)?;
        if hosts.len() != 1 || path.contains('[') || self.graph.displaced.contains(path) {
            return None;
        }
        let host = hosts.iter().next()?;
        if host == path || self.graph.includes.contains(host.split('.').next()?) {
            return None;
        }
        Some((host.clone(), self.graph.panels.get(host)?.clone()))
    }
    fn anchor(&self, path: &str) -> Option<(String, usize)> {
        let g = self.graph;
        let name = self.named.get(&declaration(path))?;
        let host = *self.paths.get(name)?;
        let capacity = *g.capacities.get(host)?;
        if capacity == 0
            || !g.capacities.contains_key(path)
            || self.named.contains_key(name)
            || self.relative.contains_key(name)
            || self.relative.contains_key(path)
            || g.displaced.contains(path)
            || g.displaced.contains(host)
            || path == host
            || !self.local(host)
        {
            return None;
        }
        Some((host.to_owned(), capacity))
    }
}

fn joined(rows: &[String]) -> String {
    let s = rows.join(",");
    if s.is_empty() {
        "-".to_string()
    } else {
        s
    }
}
fn checked_routes(
    report: &[String],
    path: &str,
    sites: &Sites,
    events: &[String],
) -> Option<Vec<String>> {
    let matching: Vec<_> = report
        .iter()
        .map(|s| s.split('\t').collect::<Vec<_>>())
        .filter(|row| {
            row.len() == 7
                && matches!(
                    row[0],
                    "ClickRoute48" | "IndexedClick49" | "ProjectedChecked49"
                )
                && row[1] == "Control"
                && row[2] == path
        })
        .collect();
    if !events.iter().all(|f| {
        matching
            .iter()
            .any(|r| r[4] == f && sites.checked.iter().filter(|x| *x == r[3]).count() == 1)
    }) {
        return None;
    }
    Some(
        matching
            .into_iter()
            .filter(|r| r[0] != "ProjectedChecked49" && events.iter().any(|s| s == r[4]))
            .map(|r| format!("ProjectedChecked49\t{}", r[1..].join("\t")))
            .collect(),
    )
}

pub fn plan(sites: &Sites, graph: &Graph, report: &[String]) -> Result<Patch, String> {
    let fields = report.iter().enumerate().filter_map(|(i, row)| {
        Some((
            i,
            row.strip_prefix("Partial\tControl\t")?.split('\t').next()?,
        ))
    });
    plan_fields(sites, graph, report, fields)
}

/// Native plans have stable field indices before the report is rendered.
pub fn plan_fields<'a>(
    sites: &Sites,
    graph: &Graph,
    report: &[String],
    fields: impl IntoIterator<Item = (usize, &'a str)>,
) -> Result<Patch, String> {
    let layout = Placement::new(graph, sites)?;
    let mut effects = HashMap::new();
    for (name, fact) in &sites.effects {
        effects
            .entry(name.as_str())
            .and_modify(|v| *v = None)
            .or_insert(Some(fact));
    }
    let selections = selection_uses(sites, graph);
    let known = routes(report, false);
    let projected = routes(report, true);
    let mut out = Patch::default();
    for (i, path) in fields {
        if !layout.local(path) {
            continue;
        }
        let expression = layout.edges[path].1;
        let shape = declaration(path);
        let gap = |why: &str| format!("GraphGap49\tControl\t{path}\t{why}");
        let (fact, peers) = if let Some(Some(f)) = effects.get(shape.as_str()) {
            (*f, &[][..])
        } else if let Some((peers, index)) = selections.get(shape.as_str()) {
            let (_, (_, fact)) = &sites.selections[*index];
            (fact, peers.as_slice())
        } else {
            out.append.push(gap("No closed use set"));
            continue;
        };
        let native = graph
            .native
            .get(path)
            .ok_or_else(|| format!("Missing native type for {path}"))?;
        let kind = native
            .strip_prefix("c_triggerControlType")
            .unwrap_or(native);
        let escapes = unresolved(&graph.delayed, path, &fact.escapes);
        let makers = &fact.makers;
        let checkbox = kind == "CheckBox" && makers == &["libNtve_gf_CreateDialogItemCheckBox"];
        let writes: Names = fact.writes.iter().cloned().collect();
        let events = &fact.events;
        let fixed = kind == "ProgressBar"
            && graph.fixed.contains_key(path)
            && Meter::Fixed.accepts(
                makers,
                &writes,
                !events.is_empty(),
                !fact.escapes.is_empty(),
                &fact.baseline,
            );
        let progress = fixed
            || kind == "ProgressBar"
                && Meter::Seat.accepts(
                    makers,
                    &writes,
                    !events.is_empty(),
                    !escapes.is_empty(),
                    &fact.baseline,
                );
        let edit = kind == "EditBox"
            && makers == &["DialogControlCreate"]
            && profiles::literal_edit_owner(path, expression)
            && events.is_empty()
            && fact.escapes.is_empty()
            && fact
                .baseline
                .contains("libNtve_gf_SetDialogItemEditorValue")
            && profiles::direct_edit_contract(&writes);
        if (!checkbox && !progress && !edit && !matches!(kind, "Image" | "Label" | "Button"))
            || makers.len() != 1
            || !escapes.is_empty()
        {
            out.append.push(gap(&format!(
                "{kind} origins={} escapes={}",
                list(makers),
                list(&escapes)
            )));
            continue;
        }
        if events.iter().any(|f| {
            let route = (path.to_string(), f.clone());
            !known.contains(&route) && !(checkbox && projected.contains(&route))
        }) {
            out.append
                .push(gap(&format!("Unverified listener {}", list(events))));
            continue;
        }
        if checkbox && !events.is_empty() {
            let Some(rows) = checked_routes(report, path, sites, events) else {
                out.append.push(gap("Missing checked subscription"));
                continue;
            };
            out.append.extend(rows);
        }
        let mut allowed = profiles::covered(kind, makers, &fact.baseline);
        if edit {
            allowed.extend(writes.iter().cloned());
        }
        allowed.extend(profiles::projected_reads(kind, &makers[0], &writes));
        if fixed {
            allowed.extend(profiles::meter_art().iter().cloned());
        }
        let panel = layout.panel(path);
        let named = layout.anchor(path).filter(|_| writes.contains(RELATIVE));
        if named.is_some() || panel.is_some() || graph.anchors.contains_key(path) {
            allowed.insert(RELATIVE.into());
        }
        let mask = if graph.displaced.contains(path) {
            0
        } else {
            profiles::samples(kind, makers, &writes, Some(&allowed))
        };
        if mask != 0 {
            out.samples.insert(path.into(), mask);
            out.append
                .push(format!("StockSample49\tControl\t{path}\t{kind}\t{mask}"));
        } else if !writes.is_subset(&allowed) {
            let mut missing = writes.difference(&allowed).cloned().collect::<Vec<_>>();
            missing.sort();
            out.append
                .push(gap(&format!("Unproven effects {}", list(&missing))));
            continue;
        }
        if let Some((host, recipe)) = panel.filter(|_| writes.contains(RELATIVE)) {
            out.append
                .push(format!("PanelAnchor49\tControl\t{path}\t{host}\t{recipe}"));
            out.panels.insert(path.into(), (host, recipe));
        }
        if let Some((host, limit)) = named {
            out.append
                .push(format!("NamedAnchor49\tControl\t{path}\t{host}\t{limit}"));
            out.named.insert(path.into(), (host, limit));
        }
        if fixed {
            let art = profiles::meter_art()
                .intersection(&fact.baseline)
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
                .join(",");
            out.append.push(format!(
                "FixedMeter50\tControl\t{path}\t{}\t{art}",
                graph.fixed[path]
            ));
        }
        out.profiles.insert(path.into());
        for peer in peers {
            out.append.push(format!(
                "SelectionUse50\tControl\t{peer}\t{path}\t{expression}"
            ));
        }
        if let Some(anchors) = graph.anchors.get(path) {
            for anchor in anchors.iter().collect::<BTreeSet<_>>() {
                out.append
                    .push(format!("GraphAnchor49\tControl\t{path}\t{anchor}"));
            }
        }
        out.append.push(format!(
            "GraphControl49\tControl\t{path}\t{expression}\t{kind}\t{}\t{}\t{}",
            makers[0],
            joined(&fact.writes),
            joined(events)
        ));
        let fade = if writes.contains("DialogControlFadeTransparency") {
            " Fade sample, target and duration checked. Interpolation approximate."
        } else {
            ""
        };
        out.replace.push((i,format!("Supported\tControl\t{path}\tProjected stock control with window factory. Seat flags, placement, journal and declared click routes checked. Localized text verified by payload presence only.{fade}")));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> (Sites, Graph, Vec<String>) {
        let key = "gv_box[i0]";
        let maker = Effects {
            makers: vec!["libNtve_gf_CreateDialogItemCheckBox".into()],
            writes: vec!["DialogControlSetEnabled".into()],
            events: vec!["Pick".into()],
            ..Effects::default()
        };
        let sites = Sites {
            effects: vec![("gv_box[]".into(), maker)],
            owners: vec!["gv_box[]".into()],
            checked: vec!["gt".into()],
            ..Sites::default()
        };
        let graph = Graph {
            native: Routes::from([(key.into(), "c_triggerControlTypeCheckBox".into())]),
            edges: vec![(key.into(), "gv_parent".into(), "gv_parent".into())],
            ..Graph::default()
        };
        let rows = vec![
            format!("Partial\tControl\t{key}\tunchecked"),
            format!("ClickRoute48\tControl\t{key}\tgt\tPick\tgv_box[1]\t1"),
        ];
        (sites, graph, rows)
    }

    #[test]
    fn projected_reads_require_the_matching_absolute_stock_layout() {
        let (mut sites, mut graph, rows) = example();
        for kind in ["Button", "Image"] {
            graph
                .native
                .insert("gv_box[i0]".into(), format!("c_triggerControlType{kind}"));
            let mut fact = Effects {
                makers: vec![format!("libNtve_gf_CreateDialogItem{kind}")],
                writes: [
                    "GetWidth",
                    "GetHeight",
                    "GetOffsetX",
                    "GetOffsetY",
                    "SetPosition",
                ]
                .map(|name| format!("DialogControl{name}"))
                .to_vec(),
                ..Effects::default()
            };
            if kind == "Button" {
                fact.writes.push("DialogControlIsEnabled".into());
            }
            sites.effects[0].1 = fact;
            assert_eq!(plan(&sites, &graph, &rows).unwrap().replace.len(), 1);
            for name in [
                "SetFullDialog",
                "SetPositionRelative",
                "GetRelativeControl",
                "GetPropertyAsString",
            ] {
                sites.effects[0]
                    .1
                    .writes
                    .push(format!("DialogControl{name}"));
                assert!(plan(&sites, &graph, &rows).unwrap().replace.is_empty());
                sites.effects[0].1.writes.pop();
            }
            sites.effects[0].1.makers[0] = "DialogControlCreate".into();
            assert!(plan(&sites, &graph, &rows).unwrap().replace.is_empty());
        }
    }

    #[test]
    fn checked_only_route_is_typed_and_is_not_duplicated() {
        let (mut sites, mut graph, mut rows) = example();
        rows[1] = rows[1].replace("ClickRoute48", "ProjectedChecked49");
        let patch = plan(&sites, &graph, &rows).unwrap();
        assert_eq!(patch.replace.len(), 1);
        assert!(!patch
            .append
            .iter()
            .any(|s| s.starts_with("ProjectedChecked49")));
        sites.checked.clear();
        assert!(plan(&sites, &graph, &rows).unwrap().replace.is_empty());
        sites.checked.push("gt".into());
        sites.effects[0].1.makers[0] = "libNtve_gf_CreateDialogItemButton".into();
        graph.native.insert("gv_box[i0]".into(), "Button".into());
        assert!(plan(&sites, &graph, &rows).unwrap().replace.is_empty());
    }

    #[test]
    fn checked_requires_one_listener_and_the_same_click_owner() {
        let (mut sites, graph, rows) = example();
        let patch = plan(&sites, &graph, &rows).unwrap();
        assert_eq!(patch.replace.len(), 1);
        assert!(patch
            .append
            .iter()
            .any(|r| r.starts_with("ProjectedChecked49\t")));
        for checked in [vec![], vec!["gt".into(), "gt".into()], vec!["other".into()]] {
            sites.checked = checked;
            let patch = plan(&sites, &graph, &rows).unwrap();
            assert!(patch.replace.is_empty() && patch.profiles.is_empty());
            assert!(patch.append[0].ends_with("Missing checked subscription"));
        }
    }

    #[test]
    fn delayed_path_does_not_cover_foreign_escape_or_unknown_writer() {
        let (mut sites, mut graph, rows) = example();
        sites.effects[0].1.escapes.push("dispatch:choice".into());
        graph
            .delayed
            .insert("choice".into(), vec!["other[1]".into()]);
        assert!(plan(&sites, &graph, &rows).unwrap().profiles.is_empty());
        graph
            .delayed
            .insert("choice".into(), vec!["gv_box[1]".into()]);
        assert_eq!(plan(&sites, &graph, &rows).unwrap().profiles.len(), 1);
        sites.effects[0].1.writes.push("UnknownSetter".into());
        let patch = plan(&sites, &graph, &rows).unwrap();
        assert!(patch.replace.is_empty() && patch.samples.is_empty());
        assert!(patch
            .append
            .last()
            .unwrap()
            .ends_with("Unproven effects ['UnknownSetter']"));
    }

    #[test]
    fn ambiguous_creator_or_imported_parent_cannot_certify_control() {
        let (mut sites, mut graph, rows) = example();
        graph.includes.insert("gv_parent".into());
        assert!(plan(&sites, &graph, &rows).unwrap().replace.is_empty());
        graph.includes.clear();
        sites.effects.push(("gv_box[]".into(), Effects::default()));
        let patch = plan(&sites, &graph, &rows).unwrap();
        assert!(patch.replace.is_empty());
        assert!(patch.append[0].ends_with("No closed use set"));
    }
}
