//! State effects over the linked Recovery tree. Direct calls propagate waits,
//! a background callback propagates its writes but cannot suspend its caller.
pub mod catalog;
pub mod ledger;

use crate::source::ScalarText;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

pub type Node = (usize, usize, isize, String, isize, usize);
pub type Definition = (usize, usize, String);
pub type Ledger = HashMap<String, String>;
pub struct Unit {
    pub path: String,
    pub source: String,
    pub definitions: Vec<Definition>,
    pub nodes: Vec<Node>,
    pub types: HashMap<usize, String>,
    pub triggers: Vec<Value>,
    pub errors: Vec<Value>,
}

type Labels = BTreeSet<Rc<str>>;

#[derive(Default)]
struct Function {
    key: String,
    file: String,
    name: String,
    start: usize,
    actions: Vec<Value>,
    reads: BTreeSet<String>,
    writes: Vec<Value>,
    edges: BTreeMap<usize, bool>,
    effects: Labels,
    uncertain: bool,
}

#[derive(Default)]
struct Registry {
    names: HashMap<String, Vec<usize>>,
    arities: HashMap<usize, Vec<usize>>,
    callbacks: HashMap<String, BTreeSet<usize>>,
    creations: HashMap<String, usize>,
    events: HashMap<String, Vec<Value>>,
    handles: Vec<(String, Value)>,
}

fn handle(row: &Value) -> &str {
    row["handle"].as_str().unwrap_or_default()
}
fn callback(row: &Value) -> &str {
    row["callback"].as_str().unwrap_or_default()
}

fn register(files: &[Unit]) -> Result<(Registry, Vec<Function>), String> {
    let mut reg = Registry::default();
    let mut functions = vec![];
    for file in files {
        let mut arities = vec![0; file.definitions.len()];
        for (_, _, _, kind, owner, _) in &file.nodes {
            if kind == "ParameterDeclaration" && *owner >= 0 {
                *arities
                    .get_mut(*owner as usize)
                    .ok_or("Unknown parameter owner")? += 1;
            }
        }
        for ((start, _, name), arity) in file.definitions.iter().zip(arities) {
            let id = functions.len();
            reg.arities.entry(arity).or_default().push(id);
            reg.names.entry(name.clone()).or_default().push(id);
            functions.push(Function {
                key: format!("{}#{start}", file.path),
                file: file.path.clone(),
                name: name.clone(),
                start: *start,
                ..Default::default()
            });
        }
    }
    for file in files {
        for event in &file.triggers {
            let h = handle(event);
            if event["name"] == "TriggerCreate" {
                *reg.creations.entry(h.into()).or_default() += 1;
                reg.handles.push((file.path.clone(), event.clone()));
                if !h.is_empty() && !reg.names.contains_key("TriggerCreate") {
                    if let Some(matches) = reg.names.get(callback(event)) {
                        reg.callbacks.entry(h.into()).or_default().extend(matches);
                    }
                }
            } else if !h.is_empty() {
                let mut row = event.clone();
                row["file"] = json!(file.path);
                reg.events.entry(h.into()).or_default().push(row);
            }
        }
    }
    Ok((reg, functions))
}

struct Invocation<'a> {
    name: &'a str,
    arguments: Vec<&'a str>,
    indirect: bool,
    span: (usize, usize, usize),
}

struct Project<'a> {
    reg: Registry,
    catalog: &'a Ledger,
    keys: Vec<String>,
    unresolved: Vec<Value>,
}
fn sorted_keys<'a>(ids: impl IntoIterator<Item = &'a usize>, keys: &[String]) -> Vec<&str> {
    let mut labels = ids
        .into_iter()
        .map(|&id| keys[id].as_str())
        .collect::<Vec<_>>();
    labels.sort_unstable();
    labels
}
impl Project<'_> {
    fn call(&mut self, row: &mut Function, site: Invocation<'_>) {
        let Invocation {
            name,
            arguments,
            indirect,
            span: (start, end, line),
        } = site;
        let targets = if indirect {
            self.reg.arities.get(&arguments.len())
        } else {
            self.reg.names.get(name)
        };
        let targets = targets.map(Vec::as_slice).unwrap_or_default();
        let entry = self.catalog.get(name);
        let local = !targets.is_empty();
        let effect = if local {
            "Local"
        } else {
            entry.map(String::as_str).unwrap_or("Unclassified")
        };
        let resolved = local || entry.is_some();
        let mut action = json!({"start":start,"end":end,"line":line,"name":name,"arguments":arguments,
            "effect":effect,"evidence":catalog::evidence(name,effect,true,resolved&&!indirect)});
        if let Some(spec) = catalog::PROPERTIES
            .get(name)
            .filter(|_| entry.is_some() && !local && !indirect)
        {
            let property = if name.starts_with("PlayerModifyProperty") && arguments.len() > 1 {
                format!("Player.{}", arguments[1])
            } else {
                spec.0.to_owned()
            };
            action["property"] = json!(property);
            row.effects.insert(property.into());
        } else if !local {
            row.effects.insert(format!("{effect} {name}").into());
        }
        for &id in targets {
            row.edges.insert(id, true);
        }
        if indirect || targets.len() > 1 || !resolved {
            let reason = if indirect {
                "indirect (arity superset)"
            } else if local {
                "overlap"
            } else {
                "unknown target"
            };
            action["uncertainty"] = json!(reason);
            action["candidates"] = json!(sorted_keys(targets, &self.keys));
            if indirect {
                action["evidence"]["unsupported"] = Value::Null;
            }
            row.uncertain = true;
            self.unresolved
                .push(json!({"owner":row.key,"line":line,"name":name,"reason":reason}));
        }
        if matches!(name, "TriggerExecute" | "TriggerEvaluate")
            && !arguments.is_empty()
            && !local
            && !indirect
        {
            let h = arguments[0];
            let candidates = self.reg.callbacks.get(h);
            let block = name == "TriggerEvaluate" || arguments.get(2) != Some(&"false");
            let count = if self.reg.names.contains_key("TriggerCreate") {
                0
            } else {
                self.reg.creations.get(h).copied().unwrap_or_default()
            };
            action["dispatch"] = json!({"handle":h,"candidates":sorted_keys(candidates.into_iter().flatten(),&self.keys),
                                      "canBlock":block,"binding":"candidate","creationSites":count});
            let reason = if candidates.is_some() {
                "trigger handle candidates"
            } else {
                "dynamic trigger handle"
            };
            row.uncertain = true;
            self.unresolved
                .push(json!({"owner":row.key,"line":line,"name":name,"reason":reason}));
            for &id in candidates.into_iter().flatten() {
                *row.edges.entry(id).or_default() |= block;
            }
        }
        row.actions.push(action);
    }
}

fn assignment(kind: &str) -> bool {
    matches!(
        kind,
        "EqualsToken"
            | "PlusEqualsToken"
            | "MinusEqualsToken"
            | "AsteriskEqualsToken"
            | "SlashEqualsToken"
            | "PercentEqualsToken"
            | "AmpersandEqualsToken"
            | "BarEqualsToken"
            | "CaretEqualsToken"
            | "LessThanLessThanEqualsToken"
            | "GreaterThanGreaterThanEqualsToken"
    )
}

fn observe(file: &Unit, rows: &mut [Function], project: &mut Project<'_>) -> Result<(), String> {
    let source = ScalarText::new(&file.source);
    let len = file.source.chars().count();
    let nodes = &file.nodes;
    let mut children = vec![vec![]; nodes.len()];
    for (i, (a, b, parent, _, _, _)) in nodes.iter().enumerate() {
        if *a > *b || *b > len {
            return Err(format!("Invalid node range in {} at {a}", file.path));
        }
        if *parent >= 0 {
            children
                .get_mut(*parent as usize)
                .ok_or("Unknown parent")?
                .push(i);
        }
    }
    let kind = |i: usize| nodes[i].3.as_str();
    let spell = |i: usize| source.slice(nodes[i].0, nodes[i].1).trim();
    for (i, &(a, b, parent, _, owner, line)) in nodes.iter().enumerate() {
        if owner < 0 {
            continue;
        }
        let row = rows
            .get_mut(owner as usize)
            .ok_or("Unknown function owner")?;
        let parts = &children[i];
        match kind(i) {
            "BinaryExpression" if parts.len() == 3 && assignment(kind(parts[1])) => {
                let field = spell(parts[0]);
                row.writes
                    .push(json!({"line":line,"field":field,"type":file.types.get(&parts[0])}));
                row.effects.insert(format!("variable {field}").into());
                if kind(parts[1]) != "EqualsToken" {
                    row.reads.insert(field.to_owned());
                }
            }
            "Identifier" | "ElementAccessExpression" | "PropertyAccessExpression"
                if parent >= 0 =>
            {
                let siblings = &children[parent as usize];
                let first = siblings[0] == i;
                match kind(parent as usize) {
                    "VariableDeclaration" | "FunctionDeclaration" | "ParameterDeclaration"
                        if kind(i) == "Identifier"
                            && !siblings.iter().any(|&j| j < i && kind(j) == "EqualsToken") =>
                    {
                        continue
                    }
                    "CallExpression" if first => continue,
                    "BinaryExpression"
                        if first && siblings.len() == 3 && kind(siblings[1]) == "EqualsToken" =>
                    {
                        continue
                    }
                    _ => {
                        row.reads.insert(spell(i).to_owned());
                    }
                }
            }
            "CallExpression" if !parts.is_empty() => {
                project.call(
                    row,
                    Invocation {
                        name: spell(parts[0]),
                        arguments: parts[1..].iter().map(|&j| spell(j)).collect(),
                        indirect: file
                            .types
                            .get(&parts[0])
                            .is_some_and(|s| s.contains("funcref")),
                        span: (a, b, line),
                    },
                );
            }
            _ => {}
        }
    }
    Ok(())
}

// Propagate only the newly added consequences along reverse edges.
// An asynchronous cycle may add an Async label exactly once.
fn close(rows: &mut [Function]) {
    let mut reverse = vec![vec![]; rows.len()];
    for (caller, row) in rows.iter().enumerate() {
        for (&callee, &block) in &row.edges {
            reverse[callee].push((caller, block));
        }
    }
    let mut pending = (0..rows.len()).collect::<VecDeque<_>>();
    let mut scheduled = vec![true; rows.len()];
    let mut additions = rows
        .iter()
        .map(|f| f.effects.iter().cloned().collect::<Vec<_>>())
        .collect::<Vec<_>>();
    while let Some(callee) = pending.pop_front() {
        scheduled[callee] = false;
        let delta = std::mem::take(&mut additions[callee]);
        let uncertain = rows[callee].uncertain;
        for &(caller, block) in &reverse[callee] {
            let row = &mut rows[caller];
            let mut changed = uncertain && !row.uncertain;
            row.uncertain |= uncertain;
            for effect in &delta {
                let next = if !block && effect.starts_with("MayWait ") {
                    Rc::from(format!("Async {effect}"))
                } else {
                    effect.clone()
                };
                if row.effects.insert(next.clone()) {
                    additions[caller].push(next);
                    changed = true;
                }
            }
            if changed && !scheduled[caller] {
                scheduled[caller] = true;
                pending.push_back(caller);
            }
        }
    }
}

fn labels(effects: &Labels) -> Vec<&str> {
    effects.iter().map(AsRef::as_ref).collect()
}

pub fn graph(files: &[Unit], catalog: &Ledger) -> Result<Value, String> {
    let (reg, mut rows) = register(files)?;
    let keys = rows.iter().map(|f| f.key.clone()).collect();
    let mut project = Project {
        reg,
        catalog,
        keys,
        unresolved: vec![],
    };
    let mut base = 0;
    let mut errors = json!({});
    for file in files {
        let end = base + file.definitions.len();
        observe(file, &mut rows[base..end], &mut project)?;
        base = end;
        if !file.errors.is_empty() {
            errors[&file.path] = json!(file.errors);
        }
    }
    close(&mut rows);
    let reg = project.reg;
    let keys = project.keys;
    let mut triggers = vec![];
    for (file, binding) in &reg.handles {
        let h = handle(binding);
        let handlers = reg
            .names
            .get(callback(binding))
            .map(Vec::as_slice)
            .unwrap_or_default();
        let events = reg.events.get(h).map(Vec::as_slice).unwrap_or_default();
        let uncertain = h.is_empty()
            || reg.creations.get(h) != Some(&1)
            || handlers.len() != 1
            || handlers.iter().any(|&i| rows[i].uncertain)
            || events.iter().any(|e| e["file"].as_str() != Some(file));
        let consequences = handlers
            .iter()
            .flat_map(|&i| labels(&rows[i].effects))
            .collect::<BTreeSet<_>>();
        triggers.push(
            json!({"file":file,"line":binding["line"],"handle":binding["handle"],
            "callback":binding["callback"],"handlers":sorted_keys(handlers,&keys),
            "events":events,"uncertain":uncertain,"consequences":consequences}),
        );
    }
    let mut functions = json!({});
    for f in rows {
        let mut row = json!({"file":f.file,"name":f.name,"start":f.start,"actions":null,"reads":f.reads,"writes":null,
            "calls":sorted_keys(f.edges.keys(),&keys),"uncertain":f.uncertain,"consequences":labels(&f.effects),
            "mayWait":f.effects.iter().any(|s|s.starts_with("MayWait "))});
        row["actions"] = Value::Array(f.actions);
        row["writes"] = Value::Array(f.writes);
        functions[&f.key] = row;
    }
    let mut result = json!({"functions":null,"triggers":null,"uncertain":null,"parseErrors":null});
    result["functions"] = functions;
    result["triggers"] = Value::Array(triggers);
    result["uncertain"] = Value::Array(project.unresolved);
    result["parseErrors"] = errors;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycles_propagate_mutations_and_preserve_async_boundaries() {
        let mut rows = (0..4).map(|_| Function::default()).collect::<Vec<_>>();
        rows[0].edges.insert(1, false);
        rows[1].edges.insert(0, true);
        rows[1].edges.insert(2, true);
        rows[2].uncertain = true;
        rows[2].effects.insert("MayWait Wait".into());
        rows[2].effects.insert("Button.Visible".into());
        rows[3].edges.insert(0, true);
        close(&mut rows);
        assert!(rows
            .iter()
            .all(|r| r.uncertain && r.effects.contains("Button.Visible")));
        assert!(rows[1].effects.contains("MayWait Wait"));
        assert_eq!(
            labels(&rows[3].effects),
            ["Async MayWait Wait", "Button.Visible"]
        );
    }
    #[test]
    fn shadowed_and_unresolved_natives_do_not_imply_capture() {
        let name = "DialogControlSetEnabled";
        assert_eq!(catalog::classify(name), "Mutation");
        let local = catalog::evidence(name, "Local", true, true);
        assert!(local["readback"].is_null());
        let external = catalog::evidence(name, "Mutation", true, true);
        assert_eq!(external["readback"], "DialogControlIsEnabled");
        assert!(external["verified"].is_null());
        assert_eq!(
            catalog::evidence(name, "Mutation", true, false)["unsupported"],
            true
        );
    }
}
