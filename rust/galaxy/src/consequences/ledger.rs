//! Build the SDK and source audit in one pass per function body. Warnings
//! about map-owned calls are advisory and never cause a source rewrite.
use super::catalog::{classify, evidence};
use crate::{
    calls::Syntax,
    effects::{self, Site, Summary},
    observers::catalog::GUI,
    source::ScalarText,
    Kind,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};

pub type Body = (String, usize, usize, Vec<Site>, bool);
pub type Source = (String, String, Vec<Body>);

fn entries(editor: &str, extra: &str) -> Result<Value, String> {
    let parse = |text: &str| serde_json::from_str::<Value>(text).map_err(|e| e.to_string());
    let mut catalog = parse(editor)?;
    let table = catalog
        .as_object_mut()
        .ok_or("Expected editor signatures")?;
    let sdk = parse(extra)?;
    for (source, rows) in sdk.as_object().ok_or("Expected SDK sources")? {
        for (name, signature) in rows.as_object().ok_or("Expected SDK signatures")? {
            if signature.is_array() && !table.contains_key(name) {
                table.insert(name.clone(), json!({"sdk":signature,"sources":[source]}));
            }
        }
    }
    let mut conflicts = vec![];
    let mut differences = vec![];
    let adapters: HashSet<_> = GUI.iter().map(|x| x.0).collect();
    for (name, item) in table {
        if !item.is_object() {
            return Err(format!("Invalid editor entry {name}"));
        }
        let flags = item["guiFlags"].as_array();
        let category = ["Event", "Action", "Condition", "Call", "Operator"]
            .into_iter()
            .find(|f| flags.is_some_and(|fs| fs.iter().any(|v| v == f)))
            .unwrap_or("Declaration");
        let effect = classify(name);
        item["category"] = json!(category);
        item["effect"] = json!(effect);
        item["adapter"] = json!(adapters.contains(name.as_str()));
        item["recorded"] = Value::Null;
        item["verified"] = Value::Null;
        item["evidence"] = evidence(name, effect, false, true);
        if let (Some(a), Some(b)) = (item["editor97563"].as_array(), item["sdk"].as_array()) {
            if a == b {
                continue;
            }
            let reason = if a.get(1..) == b.get(1..) {
                "return type"
            } else if a.get(1).and_then(Value::as_str) == Some("trigger")
                && a.get(2..) == b.get(1..)
            {
                "event trigger parameter"
            } else {
                "parameters"
            };
            conflicts.push(name.clone());
            differences.push(
                json!({"name":name,"editor":a,"sdk":b,"reason":reason,"confirmedInGame":false}),
            );
        }
    }
    let mut result =
        json!({"catalog":null,"conflicts":conflicts,"signatureDifferences":differences});
    result["catalog"] = catalog;
    Ok(result)
}

// Record just a predecessor. Only materialize a chain for sites with a warning.
fn parents(graph: &[Summary]) -> HashMap<&str, &str> {
    let mut edges = HashMap::new();
    let mut incoming = HashSet::new();
    let mut order = vec![];
    for (name, calls, _) in graph {
        if edges.insert(name.as_str(), calls).is_none() {
            order.push(name.as_str());
        }
    }
    for calls in edges.values() {
        incoming.extend(calls.iter().map(String::as_str));
    }
    let mut queue = order
        .into_iter()
        .filter(|n| !incoming.contains(n) || n.ends_with("_Func"))
        .collect::<VecDeque<_>>();
    let mut visited = queue.iter().copied().collect::<HashSet<_>>();
    let mut parent = HashMap::new();
    while let Some(caller) = queue.pop_front() {
        for next in edges[caller] {
            let child = next.as_str();
            if edges.contains_key(child) && visited.insert(child) {
                parent.insert(child, caller);
                queue.push_back(child);
            }
        }
    }
    parent
}

struct Audit<'a> {
    catalog: &'a mut Value,
    conflicts: HashSet<String>,
    local: HashSet<&'a str>,
    waiting: HashSet<String>,
    parents: HashMap<&'a str, &'a str>,
    sites: Vec<Value>,
}
fn checked(name: &str) -> usize {
    match name {
        "RegionContainsPoint" => 2,
        "UnitGetPosition" | "RegionGetCenter" | "UnitGetOwner" | "PointGetX" | "PointGetY"
        | "PointGetHeight" => 1,
        _ => 0,
    }
}

impl Audit<'_> {
    fn body(
        &mut self,
        path: &str,
        owner: &str,
        body: &str,
        start: usize,
        line: usize,
    ) -> Result<(), String> {
        let syntax = Syntax::parse(body)?;
        let text = ScalarText::new(body);
        let mut stale = HashMap::new();
        let mut pending = HashMap::new();
        let mut calls = syntax.calls("").peekable();
        for (i, t) in syntax.items.iter().enumerate() {
            match t.text {
                "{" | "}" | "else" | "case" | "default" => {
                    stale.clear();
                    pending.clear();
                }
                ";" => stale.extend(pending.drain()),
                _ => {}
            }
            if t.kind != Kind::Name {
                continue;
            }
            if i + 2 < syntax.items.len() && syntax.items[i + 1].text == "=" {
                stale.remove(t.text);
                if syntax.items[i + 2].text == "null" {
                    pending.insert(t.text, "assigned null".to_owned());
                }
            }
            let Some(call) = calls.next_if(|c| c.index == i) else {
                continue;
            };
            let name = call.name;
            if matches!(name, "if" | "for" | "switch" | "while" | "return") {
                continue;
            }
            let args = call.spans.iter().map(|&(a, b)| text.slice(a, b));
            if matches!(name, "UnitRemove" | "RegionRemove" | "RegionDestroy") {
                if let Some(first) = args.clone().next() {
                    pending.insert(first, format!("passed to {name}"));
                }
            }
            let local = self.local.contains(name);
            let effect = if local { "Local" } else { classify(name) };
            let entry = self.catalog.get_mut(name);
            let adapter = entry.as_ref().is_some_and(|x| x["adapter"] == true);
            let mut row = json!({"file":path,"owner":owner,"line":line+call.line,"start":start+call.start,"end":start+call.end,
                "name":name,"arity":call.spans.len(),"effect":effect,"adapter":adapter});
            // Only completed statements in the same block establish a stale argument.
            for (j, arg) in args.take(checked(name)).enumerate() {
                let n = j + 1;
                let warning = if arg == "null" {
                    format!("Argument {n} is null")
                } else if let Some(reason) = stale.get(arg) {
                    format!("Check argument {n}. {arg} was {reason} earlier in this block")
                } else {
                    continue;
                };
                let mut chain = vec![owner];
                let mut cursor = owner;
                while let Some(parent) = self.parents.get(cursor) {
                    chain.push(parent);
                    cursor = parent;
                }
                chain.reverse();
                row["reason"] = json!(warning);
                row["origin"] = json!("Map");
                row["callChain"] = json!(chain);
            }
            if self.conflicts.contains(name) {
                row["signatureConflict"] = json!(true);
            }
            if self.waiting.contains(name) {
                row["mayWait"] = json!(true);
            }
            if let Some(item) = entry {
                item["evidence"]["parsed"] = json!(true);
            } else if effect == "Unclassified" {
                row["reason"] = json!("No declaration or implementation available");
            }
            self.sites.push(row);
        }
        Ok(())
    }
}

pub fn audit(editor: &str, extra: &str, files: &[Source]) -> Result<Value, String> {
    let mut result = entries(editor, extra)?;
    let graph = files
        .iter()
        .flat_map(|(_, _, bodies)| bodies)
        .map(|(name, _, _, calls, wait)| {
            (
                name.clone(),
                calls.iter().map(|(n, _)| n.clone()).collect(),
                *wait,
            )
        })
        .collect::<Vec<Summary>>();
    let mut pass = Audit {
        local: graph.iter().map(|s| s.0.as_str()).collect(),
        waiting: effects::suspending(&graph),
        parents: parents(&graph),
        conflicts: serde_json::from_value(result["conflicts"].clone())
            .map_err(|e| e.to_string())?,
        catalog: &mut result["catalog"],
        sites: vec![],
    };
    for (path, source, bodies) in files {
        let text = ScalarText::new(source);
        let size = source.chars().count();
        let lines = source
            .match_indices('\n')
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        for (name, start, end, _, _) in bodies {
            if start > end || *end > size {
                return Err(format!("Invalid function span at {path}#{start}"));
            }
            let base = text.byte(*start);
            let line = lines.partition_point(|&pos| pos < base);
            pass.body(path, name, text.slice(*start, *end), *start, line)?;
        }
    }
    let mut waiting = pass.waiting.into_iter().collect::<Vec<_>>();
    waiting.sort_unstable();
    result["sites"] = Value::Array(pass.sites);
    result["functions"] = json!(graph.len());
    result["waitingFunctions"] = json!(waiting);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_counts_lines_and_only_warns_after_completed_removal() {
        let text = "// 🟢\nUnitRemove(u); UnitGetPosition(u); {UnitGetPosition(u);}";
        let body = ("Check".into(), 5, text.chars().count(), vec![], false);
        let result = audit(
            r#"{"UnitGetPosition":{"sdk":["point","unit"]}}"#,
            "{}",
            &[("a".into(), text.into(), vec![body])],
        )
        .unwrap();
        let sites = &result["sites"];
        assert_eq!(sites[1]["origin"], "Map");
        assert_eq!(sites[1]["line"], 2);
        assert!(sites[2].get("origin").is_none());
    }
    #[test]
    fn sdk_conflicts_are_distinct_from_runtime_checks() {
        let entries = entries(
            r#"{"Foo":{"sdk":["bool"],"editor97563":["int"]},
            "Event":{"sdk":["void","int"],"editor97563":["void","trigger","int"]}}"#,
            "{}",
        )
        .unwrap();
        assert_eq!(entries["signatureDifferences"][0]["reason"], "return type");
        assert_eq!(
            entries["signatureDifferences"][1]["reason"],
            "event trigger parameter"
        );
        assert_eq!(entries["signatureDifferences"][1]["confirmedInGame"], false);
    }
}
