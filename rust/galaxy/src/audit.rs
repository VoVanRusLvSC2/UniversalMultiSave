//! Type and event-context audit over Recovery's project facts.
//! Keep event registration separate from direct invocation: callbacks run
//! with a different context even when their creator is reached from InitMap.
pub mod interface;
use crate::codecs;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write;

pub type Catalog = BTreeMap<String, BTreeSet<String>>;

pub fn native_classes(editor: &str, sdk: &str) -> Result<Catalog, String> {
    type Entries = BTreeMap<String, Value>;
    let editor: Entries = serde_json::from_str(editor).map_err(|e| e.to_string())?;
    let sdk: BTreeMap<String, Entries> = serde_json::from_str(sdk).map_err(|e| e.to_string())?;
    let mut result = Catalog::new();
    for row in editor.values() {
        for key in ["editor97563", "sdk"] {
            if let Some(args) = row[key].as_array() {
                for name in args.iter().filter_map(Value::as_str) {
                    result.entry(name.into()).or_default().insert(key.into());
                }
            }
        }
    }
    for library in sdk.values() {
        for signature in library.values().filter_map(Value::as_array) {
            for name in signature.iter().filter_map(Value::as_str) {
                result
                    .entry(name.split('[').next().unwrap().into())
                    .or_default()
                    .insert("library".into());
            }
        }
    }
    result.remove("void");
    Ok(result)
}

type Decl = (String, String, Value, usize);
type Function = (i64, i64, String);
type Call = (usize, usize, i64, String, usize);
type Conditional = (String, usize, usize, String);
type Facts = (
    Vec<Function>,
    Vec<Call>,
    Vec<Decl>,
    Vec<(String, Vec<Decl>)>,
    Vec<Decl>,
    BTreeMap<String, usize>,
    Vec<Conditional>,
);
type Site = (usize, String, String, usize);
#[derive(Default)]
struct Usage {
    globals: usize,
    members: usize,
    locals: usize,
    record: bool,
    alias: bool,
}

#[derive(Default)]
struct Calls {
    definitions: HashMap<String, usize>,
    sites: Vec<(String, Vec<Site>)>,
}

impl Calls {
    fn add(&mut self, path: &str, functions: &[Function], calls: Vec<Call>) -> Result<(), String> {
        for (_, _, name) in functions {
            *self.definitions.entry(name.clone()).or_default() += 1;
        }
        let mut sites = Vec::new();
        for (start, _, owner, callee, arity) in calls {
            if owner < 0 {
                continue;
            }
            let caller = &functions
                .get(owner as usize)
                .ok_or_else(|| format!("{path}: unknown function index {owner}"))?
                .2;
            sites.push((start, caller.clone(), callee, arity));
        }
        self.sites.push((path.to_owned(), sites));
        Ok(())
    }

    fn warnings(&self) -> Vec<(&str, usize, String)> {
        if self.definitions.get("InitMap") != Some(&1) {
            return vec![];
        }
        let mut edges: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        let mut reads = Vec::new();
        for (path, sites) in &self.sites {
            for (start, caller, callee, arity) in sites {
                match self.definitions.get(callee) {
                    Some(1) => {
                        edges.entry(caller).or_default().insert(callee);
                    }
                    None if *arity == 0
                        && matches!(
                            callee.as_str(),
                            "EventUnit" | "EventPlayer" | "EventTimer" | "EventDialogControl"
                        ) =>
                    {
                        reads.push((path.as_str(), *start, caller.as_str(), callee.as_str()));
                    }
                    _ => (),
                }
            }
        }
        let mut parents = HashMap::from([("InitMap", None)]);
        let mut todo = VecDeque::from(["InitMap"]);
        while let Some(node) = todo.pop_front() {
            for &child in edges.get(node).into_iter().flatten() {
                if let std::collections::hash_map::Entry::Vacant(entry) = parents.entry(child) {
                    entry.insert(Some(node));
                    todo.push_back(child);
                }
            }
        }
        let mut warnings = Vec::new();
        for (path, start, caller, callee) in reads {
            if !parents.contains_key(caller) {
                continue;
            }
            let mut chain = vec![callee];
            let mut next = Some(caller);
            while let Some(node) = next {
                chain.push(node);
                next = parents[node];
            }
            chain.reverse();
            warnings.push((path, start, chain.join(" -> ")));
        }
        warnings
    }
}

pub type Source = (String, String, Option<String>);
pub fn report(
    catalog: &Catalog,
    editor: Vec<(String, Vec<String>)>,
    sources: Vec<Source>,
) -> Result<String, String> {
    let mut notices = String::new();
    for (kind, values) in editor {
        let types = if values.is_empty() {
            "Unknown".to_owned()
        } else {
            values.join(",")
        };
        writeln!(
            notices,
            "EditorClass\t{kind}\t{types}\tNative representation only"
        )
        .unwrap();
    }
    let mut counts = BTreeMap::<String, Usage>::new();
    for name in catalog.keys() {
        counts.entry(name.clone()).or_default();
    }
    let mut calls = Calls::default();
    let mut lines = HashMap::new();
    for (path, source, data) in sources {
        let Some(encoded) = data else {
            writeln!(
                notices,
                "TypeAuditIncomplete\t{path}\tRecovery syntax diagnostics"
            )
            .unwrap();
            continue;
        };
        let (functions, sites, globals, records, aliases, locals, conditions): Facts =
            serde_json::from_str(&encoded)
                .map_err(|e| format!("{path}: invalid Recovery type facts: {e}"))?;
        calls.add(&path, &functions, sites)?;
        for (owner, factory, line, action) in conditions {
            writeln!(notices,"ConditionalHandle\t{path}:{line}\t{owner} -> {action}\tDialogCreate on line {factory} may be skipped. DialogLastCreated can be stale or empty.").unwrap();
        }
        for (_, kind, _, _) in globals {
            counts.entry(kind).or_default().globals += 1;
        }
        for (name, fields) in records {
            counts.entry(name).or_default().record = true;
            for (_, kind, _, _) in fields {
                counts.entry(kind).or_default().members += 1;
            }
        }
        for (alias, kind, _, line) in aliases {
            writeln!(notices, "TypeAlias\t{alias}\t{kind}\t{path}:{line}").unwrap();
            counts.entry(alias).or_default().alias = true;
        }
        for (kind, n) in locals {
            counts.entry(kind).or_default().locals += n;
        }
        let newlines: Vec<_> = source
            .chars()
            .enumerate()
            .filter_map(|(i, c)| (c == '\n').then_some(i))
            .collect();
        lines.insert(path, newlines);
    }
    for (path, start, chain) in calls.warnings() {
        let line = lines[path].partition_point(|&offset| offset < start) + 1;
        writeln!(notices,"EventContextRisk\t{path}:{line}\t{chain}\tMap initialization may have no triggering event. Check the original script before relying on this value.").unwrap();
    }
    for (kind, c) in counts {
        let policy = if c.record {
            "Aggregate"
        } else if c.alias {
            "Alias"
        } else {
            codecs::policy(&kind)
        };
        let origins = catalog
            .get(&kind)
            .map(|values| {
                values
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_else(|| "project".to_owned());
        writeln!(notices,"DataClass\t{kind}\t{policy}\tglobal={} member={} localOrParameter={} sources={origins}",c.globals,c.members,c.locals).unwrap();
    }
    Ok(notices)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_and_deferred_calls() {
        let mut calls = Calls::default();
        let functions = ["InitMap", "Direct", "Callback", "Duplicate", "Duplicate"]
            .map(|name| (0, 0, name.to_owned()));
        calls
            .add(
                "map",
                &functions,
                vec![
                    (0, 1, 0, "Direct".into(), 2),
                    (1, 2, 1, "InitMap".into(), 0),
                    (2, 3, 1, "EventUnit".into(), 0),
                    (3, 4, 0, "TriggerCreate".into(), 1),
                    (4, 5, 2, "EventPlayer".into(), 0),
                    (5, 6, 0, "Duplicate".into(), 0),
                    (6, 7, 3, "EventTimer".into(), 0),
                ],
            )
            .unwrap();
        assert_eq!(
            calls.warnings(),
            [("map", 2, "InitMap -> Direct -> EventUnit".into())]
        );
        calls
            .add("lib", &[(0, 1, "EventUnit".into())], vec![])
            .unwrap();
        assert!(calls.warnings().is_empty());
    }
    #[test]
    fn no_invented_types_or_sites() {
        assert_eq!(
            native_classes(
                r#"{"x":{"editor97563":["void","unit"],"sdk":["unit"]}}"#,
                r#"{"L":{"f":["unit[2]","void"]}}"#
            )
            .unwrap(),
            BTreeMap::from([(
                "unit".to_owned(),
                BTreeSet::from(["editor97563".into(), "library".into(), "sdk".into()])
            )])
        );
        assert!(Calls::default()
            .add("bad", &[], vec![(0, 1, 2, "x".into(), 1)])
            .is_err());
    }
}
