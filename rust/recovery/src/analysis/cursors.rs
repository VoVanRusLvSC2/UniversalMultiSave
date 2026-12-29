//! Match imported cursor users against reviewed SDK declarations and the
//! original provider graph. A witness is diagnostic, never replay authority.
use super::{input, literal, Analysis};
use crate::{Failure, Scalar};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use ums_galaxy::transfer::{ascii_json, registry::layout::declaration, Names};

pub type Graph = HashMap<String, Option<(String, Vec<String>)>>;
pub type Requirements = Vec<(usize, Vec<String>)>;
pub type Widgets = Vec<(String, String, String)>;
pub type Sources = Vec<(String, String)>;
pub type Contracts = Vec<(String, (usize, Vec<String>))>;

/// Return only the provider's own entries. A duplicate anywhere in the include
/// set remains ambiguous, including duplicates in a single declaration list.
pub fn library(
    library: &str,
    existing: &Names,
    functions: Vec<String>,
    calls: Vec<(isize, String)>,
) -> Graph {
    let mut edges = vec![BTreeSet::new(); functions.len()];
    for (owner, call) in calls {
        if let Some(targets) = edges.get_mut(owner as usize) {
            targets.insert(call);
        }
    }
    let mut entries = Graph::new();
    for (name, callees) in functions.into_iter().zip(edges) {
        let provider = if existing.contains(&name) || entries.contains_key(&name) {
            None
        } else {
            Some((library.to_owned(), callees.into_iter().collect()))
        };
        entries.insert(name, provider);
    }
    entries
}

/// A provider may be indexed even when its source is absent from the
/// projection. In that case the JS resolver sees only one of two definitions.
/// Invalidate precisely the callers of ambiguous names, including cycles.
fn ambiguous_paths(graph: &Graph) -> HashSet<&str> {
    let mut invalid: HashSet<&str> = graph
        .iter()
        .filter_map(|(name, entry)| entry.is_none().then_some(name.as_str()))
        .collect();
    if invalid.is_empty() {
        return invalid;
    }
    let mut callers: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, entry) in graph {
        if let Some((_, targets)) = entry {
            for target in targets {
                callers.entry(target).or_default().push(name);
            }
        }
    }
    let mut pending = invalid.iter().copied().collect::<Vec<_>>();
    while let Some(node) = pending.pop() {
        if let Some(parents) = callers.get(node) {
            for &parent in parents {
                if invalid.insert(parent) {
                    pending.push(parent);
                }
            }
        }
    }
    invalid
}

pub fn witness(graph: &Graph, root: &str) -> String {
    let mut previous = HashMap::from([(root, None)]);
    let mut queue = VecDeque::from([root]);
    while let Some(node) = queue.pop_front() {
        let Some(Some((_, calls))) = graph.get(node) else {
            continue;
        };
        for op in calls {
            if matches!(
                op.as_str(),
                "DialogCreate"
                    | "DialogDestroy"
                    | "DialogDestroyAll"
                    | "TriggerExecute"
                    | "UnitRemove"
                    | "UnitKill"
                    | "UnitCreate"
                    | "Wait"
                    | "TriggerWaitForTrigger"
                    | "BankValueGetAsUnit"
            ) {
                let mut path = vec![op.as_str(), node];
                let mut pos = node;
                while let Some(Some(caller)) = previous.get(pos) {
                    path.push(*caller);
                    pos = caller;
                }
                path.reverse();
                return path.join(" -> ");
            }
            if !previous.contains_key(op.as_str()) {
                previous.insert(op, Some(node));
                queue.push_back(op);
            }
        }
    }
    String::new()
}

#[derive(Default)]
pub struct Dependencies {
    pub notes: Vec<String>,
    pub required: BTreeSet<String>,
    pub candidates: Vec<String>,
}

pub fn dependencies(
    sites: Widgets,
    requirements: Requirements,
    rows: &[String],
    graph: &Graph,
) -> Dependencies {
    let mut out = Dependencies::default();
    let mut calls = HashMap::new();
    let mut ambiguous = HashSet::new();
    let mut grouped = HashMap::new();
    for (site, ops) in requirements {
        let Some((name, ..)) = sites.get(site) else {
            return out;
        };
        grouped
            .entry(name)
            .or_insert_with(BTreeSet::new)
            .extend(ops.iter().cloned());
        if calls.insert(site, ops).is_some() {
            ambiguous.insert(site);
        }
    }
    let conflicts = ambiguous_paths(graph);
    let mut paths = BTreeMap::new();
    let mut details = HashMap::new();
    for line in rows {
        let Some(tail) = line.strip_prefix("CursorGuard49\tControl\t") else {
            continue;
        };
        let Some((field, parent)) = tail.split_once('\t') else {
            continue;
        };
        let name = declaration(field);
        let Some(ops) = grouped.get(&name) else {
            continue;
        };
        for op in ops {
            let func = op.split('/').next().unwrap();
            let origin = details.entry(func).or_insert_with(|| {
                let provider = match graph.get(func) {
                    None => "unresolved",
                    Some(None) => "ambiguous",
                    Some(Some((provider, _))) => provider,
                };
                let detail = witness(graph, func);
                let text = if detail.is_empty() {
                    "No proven cursor contract"
                } else {
                    &detail
                };
                format!("{provider}\t{text}")
            });
            out.notes.push(format!(
                "CursorDependency49\tControl\t{field}\t{op}\t{origin}"
            ));
        }
        let mut deps = BTreeSet::new();
        for (i, (path, role, owner)) in sites.iter().enumerate() {
            if path != &name || role != "Control" || owner != "?" {
                continue;
            }
            if ambiguous.contains(&i) || calls.get(&i).is_none_or(Vec::is_empty) {
                deps.clear();
                break;
            }
            deps.extend(calls[&i].iter().cloned());
        }
        if !deps.is_empty()
            && !deps
                .iter()
                .any(|op| conflicts.contains(op.split('/').next().unwrap()))
        {
            paths.insert(field, (parent, deps));
        }
    }
    for (child, (parent, deps)) in paths {
        let list = deps.iter().cloned().collect::<Vec<_>>().join(",");
        out.required.extend(deps);
        out.candidates.push(format!(
            "CursorStartup49\tControl\t{child}\t{parent}\t{list}"
        ));
    }
    out
}

fn decode(e: serde_json::Error) -> Failure {
    Failure::Query(e.to_string())
}
impl Analysis<'_> {
    /// Recompute only facts affected by imports. Run this on the project
    /// session since the small worker bundle deliberately omits umsWidgets.
    pub fn relink_widgets(
        &mut self,
        source: String,
        lazy: Vec<(String, String)>,
        contracts: Contracts,
    ) -> Result<Option<String>, Failure> {
        let source = input(source);
        let positions = ums_galaxy::positions::Positions::new(&source);
        let args = [
            Scalar::Text(source),
            Scalar::Text(literal(&json!(lazy))),
            Scalar::Text(literal(&json!(contracts))),
        ];
        let raw = self.request("umsRelinkWidgets", &args)?;
        if positions.identity() {
            return Ok(raw);
        }
        raw.map(|s| {
            let mut widgets = crate::parse::decode(&s)?;
            positions.widgets(&mut widgets).map_err(Failure::Query)?;
            Ok(widgets.to_string())
        })
        .transpose()
    }

    pub fn dialog_roots(
        &mut self,
        source: String,
        providers: Sources,
        requirements: BTreeSet<String>,
        link: bool,
    ) -> Result<Option<Value>, Failure> {
        if !link && (providers.is_empty() || requirements.is_empty()) {
            return Ok(None);
        }
        let libraries = providers
            .into_iter()
            .map(|(name, code)| (name, Value::String(input(code))))
            .collect::<serde_json::Map<_, _>>();
        // A known name alone cannot authorize an arbitrary native call.
        // Derive arities from the same merged SDK for both proof modes.
        let arities = include_str!("cursor_leaves.txt")
            .split_whitespace()
            .filter_map(|s| self.frontend.arity(s).map(|n| (s, n)))
            .collect::<Vec<_>>();
        let args = [
            Scalar::Text(input(source)),
            Scalar::Text(literal(&Value::Object(libraries))),
            Scalar::Text(literal(&json!(requirements))),
            Scalar::Text(literal(&json!(arities))),
            Scalar::Boolean(link),
        ];
        self.request("umsDialogRoots", &args)?
            .map(|s| serde_json::from_str(&s).map_err(decode))
            .transpose()
    }

    pub fn cursor_contracts(
        &mut self,
        source: String,
        providers: Sources,
        graph: &Graph,
        outside: &Names,
        unresolved: &Names,
    ) -> Result<Option<Resolved>, Failure> {
        let actions = self.frontend.cursor_actions()?;
        let native = actions
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Names>();
        if !unresolved
            .iter()
            .any(|name| native.contains(name) || matches!(graph.get(name), Some(Some(_))))
        {
            return Ok(None);
        }
        let mut additional = vec![];
        for (name, arity) in actions {
            if !outside.contains(&name) && !graph.contains_key(&name) && source.contains(&name) {
                additional.push((name.clone(), (arity, vec![name])));
            }
        }
        let Some(mut roots) = self.dialog_roots(source, providers, BTreeSet::new(), true)? else {
            return Ok(None);
        };
        let specs = roots
            .as_object_mut()
            .and_then(|obj| obj.shift_remove("contracts"))
            .ok_or_else(|| Failure::Query("Missing cursor contracts".into()))?;
        let mut contracts: Contracts = serde_json::from_value(specs).map_err(decode)?;
        let conflicts = ambiguous_paths(graph);
        contracts.retain(|(name, (_, deps))| {
            !conflicts.contains(name.as_str())
                && !native.contains(name)
                && matches!(graph.get(name), Some(Some(_)))
                && !deps.iter().any(|d| outside.contains(d))
        });
        contracts.extend(additional);
        if !contracts.iter().any(|(name, _)| unresolved.contains(name)) {
            return Ok(None);
        }
        let sources = contracts
            .iter()
            .map(|(name, (arity, _))| {
                let provider = if native.contains(name) {
                    "natives.galaxy"
                } else {
                    &graph[name].as_ref().unwrap().0
                };
                (name.clone(), provider.to_owned(), *arity)
            })
            .collect();
        Ok(Some(Resolved {
            contracts,
            roots,
            sources,
        }))
    }
}

pub struct Resolved {
    pub contracts: Contracts,
    roots: Value,
    sources: Vec<(String, String, usize)>,
}
impl Resolved {
    pub fn report(&self, used: &Names) -> Option<String> {
        let paths = self
            .sources
            .iter()
            .filter(|(name, ..)| used.contains(name))
            .collect::<Vec<_>>();
        if paths.is_empty() {
            return None;
        }
        let mut roots = self.roots.clone();
        roots["imports"] = json!(paths);
        Some(format!("CursorImports50\t{}", ascii_json(&roots)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_publications_never_supply_replay_evidence() {
        let sites = vec![("button".into(), "Control".into(), "?".into()); 2];
        let rows = vec!["CursorGuard49\tControl\tbutton\tpanel".into()];
        let call = (0, vec!["Read/0".into()]);
        let other = (1, vec!["Other/1".into()]);
        let run = |calls| dependencies(sites.clone(), calls, &rows, &Graph::new());
        assert!(run(vec![call.clone()]).candidates.is_empty());
        assert!(run(vec![call.clone(), other.clone(), call.clone()])
            .candidates
            .is_empty());
        assert!(run(vec![call.clone(), other.clone(), (2, vec![])])
            .candidates
            .is_empty());
        assert_eq!(
            run(vec![call, other]).candidates,
            ["CursorStartup49\tControl\tbutton\tpanel\tOther/1,Read/0"]
        );
    }
    #[test]
    fn ambiguous_leaf_blocks_its_callers_but_keeps_unrelated_sites() {
        let graph = Graph::from([
            ("Helper".into(), Some(("Base".into(), vec!["Alias".into()]))),
            (
                "Alias".into(),
                Some(("Base".into(), vec!["Helper".into(), "Read".into()])),
            ),
            ("Read".into(), None),
            ("Independent".into(), Some(("Good".into(), vec![]))),
        ]);
        let sites = vec![
            ("x".into(), "Control".into(), "?".into()),
            ("y".into(), "Control".into(), "?".into()),
        ];
        let rows = vec![
            "CursorGuard49\tControl\tx\tpanel".into(),
            "CursorGuard49\tControl\ty\tpanel".into(),
        ];
        let deps = dependencies(
            sites,
            vec![
                (0, vec!["Helper/0".into()]),
                (1, vec!["Independent/0".into()]),
            ],
            &rows,
            &graph,
        );
        assert_eq!(deps.required, BTreeSet::from(["Independent/0".to_owned()]));
        assert_eq!(deps.notes.len(), 2);
    }
    #[test]
    fn cyclic_providers_keep_the_shortest_dispatch_path() {
        let mut graph = Graph::new();
        for (f, calls) in [
            ("A", vec!["A", "B", "C"]),
            ("B", vec!["C"]),
            ("C", vec!["A", "UnitRemove"]),
        ] {
            graph.insert(
                f.into(),
                Some(("lib".into(), calls.into_iter().map(String::from).collect())),
            );
        }
        assert_eq!(witness(&graph, "A"), "A -> C -> UnitRemove");
        graph.insert("C".into(), None);
        assert!(witness(&graph, "A").is_empty());
    }
}
