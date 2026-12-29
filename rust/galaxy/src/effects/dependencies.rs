//! Analyze a dependency set as one call graph. Identical declarations can
//! repeat across exports. Conflicting bodies never authorize specialization.
use super::{suspending, Effects, Function, Recovery, Site, Summary, LIBRARY_WAITS, NATIVE_WAITS};
use crate::{
    inline::{Definition, Names},
    source::ScalarText,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

pub type File = (String, String, Option<Recovery>);
pub type Body = (
    String,
    String,
    String,
    String,
    usize,
    Vec<Site>,
    Vec<Site>,
    usize,
    usize,
    usize,
);
pub type Helpers = Vec<(String, Definition)>;

#[derive(Default)]
pub struct Library {
    pub definitions: Vec<Body>,
    pub waits: Names,
    pub helpers: Helpers,
    pub cinema: Names,
}

fn summary(f: &Function) -> Summary {
    (
        f.name.clone(),
        f.calls.iter().map(|(name, _)| name.clone()).collect(),
        !f.waits.is_empty(),
    )
}

impl Library {
    pub fn collect(engine: &Effects, files: Vec<File>) -> Result<Self, String> {
        let mut definitions = vec![];
        let mut graph = vec![];
        for (path, text, recovery) in files {
            if !text.contains('{') {
                continue;
            }
            let source = ScalarText::new(&text);
            for f in engine
                .functions(&text, recovery)
                .map_err(|e| format!("Cannot analyse dependency {path}: {e}"))?
            {
                graph.push(summary(&f));
                definitions.push((
                    f.name,
                    f.kind,
                    source.slice(f.arguments.0, f.arguments.1).to_owned(),
                    source.slice(f.body.0, f.body.1).to_owned(),
                    f.line,
                    f.calls,
                    f.waits,
                    f.start,
                    f.body.0,
                    f.body.1,
                ));
            }
        }
        let waits = suspending(&graph);
        let mut first = HashMap::new();
        let mut ambiguous = Names::new();
        let mut helpers = Helpers::new();
        let excluded: Names = NATIVE_WAITS.split_whitespace().map(str::to_owned).collect();
        for (name, kind, args, body, ..) in &definitions {
            if !waits.contains(name)
                || excluded.contains(name)
                || name == "TriggerExecute"
                || ["UMS", "libA55E0401_", "ums_"]
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
            {
                continue;
            }
            if let Some(&i) = first.get(name) {
                let (_, prior): &(String, Definition) = &helpers[i];
                if (&prior.0, &prior.1, &prior.2) != (kind, args, body) {
                    ambiguous.insert(name.clone());
                }
            } else {
                first.insert(name, helpers.len());
                helpers.push((name.clone(), (kind.clone(), args.clone(), body.clone())));
            }
        }
        helpers.retain(|(name, _)| !ambiguous.contains(name));
        // Resolve cinematic reachability over the same unambiguous definitions.
        // Include only calls owned by a declaration, never string literals.
        graph.retain(|(name, ..)| first.contains_key(name) && !ambiguous.contains(name));
        for (_, calls, has_movie) in &mut graph {
            *has_movie = calls
                .iter()
                .any(|name| name == "WaitForCutsceneToEnd" || name.starts_with("CutsceneCreate"));
        }
        let cinema = suspending(&graph);
        Ok(Self {
            definitions,
            waits,
            helpers,
            cinema,
        })
    }
}

pub fn reachable(
    engine: &Effects,
    source: &str,
    recovery: Option<Recovery>,
    cinema: &Names,
) -> Result<bool, String> {
    if cinema.is_empty() {
        return Ok(false);
    }
    Ok(engine
        .functions(source, recovery)?
        .iter()
        .any(|f| f.calls.iter().any(|(name, _)| cinema.contains(name))))
}

pub fn report(
    engine: &Effects,
    source: &str,
    recovery: Option<Recovery>,
    external: &Names,
) -> Result<String, String> {
    let stock: Names = LIBRARY_WAITS
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut counts = BTreeMap::new();
    for f in engine.functions(source, recovery)? {
        if f.name.starts_with("ums_") || f.name.starts_with("libA55E0401_") {
            continue;
        }
        for (name, _) in f.waits {
            if external.contains(&name) || stock.contains(&name) {
                *counts.entry(name).or_insert(0usize) += 1;
            }
        }
    }
    let mut text = String::new();
    for (name, count) in counts {
        let origin = if external.contains(&name) {
            "dependency"
        } else {
            "SC2"
        };
        writeln!(
            text,
            "LibraryEffect\t{count}\t{name}\tPossible suspension via {origin}"
        )
        .unwrap();
    }
    Ok(text)
}

pub fn describe(engine: &Effects, files: Vec<File>) -> Result<Value, String> {
    describe_with(engine, files, |_, _, _| {})
}

/// Reuse the same resolved bodies for the action ledger and the wait graph.
pub fn describe_with(
    engine: &Effects,
    files: Vec<File>,
    mut collect: impl FnMut(String, String, Vec<Function>),
) -> Result<Value, String> {
    let mut graph = vec![];
    let mut result = json!({});
    for (path, source, recovery) in files {
        let functions = if source.contains('{') {
            engine.functions(&source, recovery)?
        } else {
            Vec::new()
        };
        for f in &functions {
            graph.push(summary(f));
            result[format!("{path}:{}:{}", f.line, f.name)] = json!({
                "name":f.name,
                "calls":f.calls.iter().map(|c|&c.0).collect::<BTreeSet<_>>(),
                "waitLines":f.waits.iter().map(|c|c.1).collect::<Vec<_>>()
            });
        }
        collect(path, source, functions);
    }
    let waits = suspending(&graph);
    for row in result.as_object_mut().unwrap().values_mut() {
        row["canSuspend"] = Value::Bool(waits.contains(row["name"].as_str().unwrap()));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(code: &str) -> File {
        ("lib".into(), code.into(), None)
    }

    #[test]
    fn cinema_follows_calls_and_ignores_literals() {
        let engine = Effects::catalog();
        let lib = Library::collect(
            &engine,
            vec![
                file("void Outer(){Inner();} void Inner(){Wait(1,c_timeGame);CutsceneCreate(1);}"),
                file("void Text(){Print(\"CutsceneCreate(1)\"); Wait(2,c_timeGame);}"),
            ],
        )
        .unwrap();
        assert_eq!(lib.cinema, Names::from(["Inner".into(), "Outer".into()]));
        assert!(reachable(&engine, "void Run(){Outer();}", None, &lib.cinema).unwrap());
        assert!(!reachable(
            &engine,
            "void Run(){Print(\"Outer()\");}",
            None,
            &lib.cinema
        )
        .unwrap());
    }

    #[test]
    fn ambiguous_dependency_keeps_the_wait_without_borrowing_a_body() {
        let engine = Effects::catalog();
        let a = "void Shared(){Wait(1,c_timeGame);} void Caller(){Shared();}";
        let b = "void Shared(){Wait(2,c_timeGame);}";
        for files in [vec![file(a), file(b)], vec![file(b), file(a)]] {
            let lib = Library::collect(&engine, files).unwrap();
            assert!(lib.waits.contains("Shared") && lib.waits.contains("Caller"));
            assert_eq!(lib.helpers.len(), 1);
            assert_eq!(lib.helpers[0].0, "Caller");
        }
    }
    #[test]
    fn reports_resolve_across_files_in_either_order() {
        let engine = Effects::catalog();
        let info = describe(
            &engine,
            vec![
                file("void A(){B();B();}"),
                file("void B(){Wait(1.0, c_timeGame);}"),
            ],
        )
        .unwrap();
        assert_eq!(info["lib:1:A"]["calls"], json!(["B"]));
        assert_eq!(info["lib:1:A"]["canSuspend"], true);
        assert_eq!(info["lib:1:B"]["waitLines"], json!([1]));
    }
}
