//! Retain both the physical call spans and logical owners from the same
//! Recovery tree. Combining independently parsed owner tables can attribute
//! an elapsed-time read to the wrong handler.
use super::{name, project, rows, Analysis, Failure, Value};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::{
    effects::{Effects, Function},
    source::ScalarText,
};

pub type Call = (usize, usize, isize, String, usize);
pub type Body = (String, String, String);
pub type Routine = (String, (usize, usize), (usize, usize));

/// Recover data referenced only by a continuation or one of its non-yielding
/// callees. The host need not mention a provider's intermediate decision flags.
/// The caller still applies the same type and lifetime rules as host globals.
pub fn worker_state(
    tree: &Value,
    library: &str,
    selected: &HashSet<String>,
    fields: &HashSet<String>,
) -> Result<HashSet<String>, Failure> {
    let mut pending = rows(tree, "triggers")?
        .iter()
        .filter_map(|row| {
            let handle = row["handle"].as_str()?;
            (row["name"] == "TriggerCreate" && selected.contains(handle))
                .then(|| row["callback"].as_str())
                .flatten()
        })
        .collect::<Vec<_>>();
    if pending.is_empty() || fields.is_empty() {
        return Ok(HashSet::new());
    }
    let Some(syntax) = project(tree)? else {
        return Ok(HashSet::new());
    };
    let functions = Effects::catalog()
        .functions(library, Some(syntax))
        .map_err(Failure::InvalidPlan)?;
    let edges = functions
        .iter()
        .map(|f| {
            (
                f.name.clone(),
                f.calls.iter().map(|(name, _)| name.clone()).collect(),
                !f.waits.is_empty(),
            )
        })
        .collect::<Vec<_>>();
    let workers = ums_galaxy::effects::suspending(&edges);
    pending.retain(|name| workers.contains(*name));
    let declarations = functions
        .iter()
        .map(|f| (f.name.as_str(), f))
        .collect::<BTreeMap<_, _>>();
    let view = ScalarText::new(library);
    let mut inspected = HashSet::new();
    let mut required = HashSet::new();
    while let Some(name) = pending.pop() {
        let Some(f) = declarations.get(name) else {
            continue;
        };
        if !inspected.insert(name) {
            continue;
        }
        pending.extend(f.calls.iter().map(|(callee, _)| callee.as_str()));
        for token in ums_galaxy::tokens(view.slice(f.body.0, f.body.1)) {
            let token = token.map_err(|e| Failure::InvalidPlan(e.to_string()))?;
            if fields.contains(token.text) {
                required.insert(token.text.to_owned());
            }
        }
    }
    Ok(required)
}
#[derive(Default)]
pub struct Library {
    pub creation: Vec<(String, isize)>,
    pub functions: Vec<String>,
    pub definitions: Vec<Function>,
    pub bodies: BTreeMap<String, Body>,
    pub calls: Vec<Call>,
    pub callers: Vec<Call>,
    pub registrations: Vec<Call>,
    pub host_registrations: Vec<Call>,
    pub control_writes: HashSet<usize>,
    pub int_arrays: HashSet<String>,
    /// Globals and call boundaries remain tied to this exact include closure.
    pub globals: BTreeMap<String, (String, usize)>,
    pub procedures: Vec<Routine>,
    pub opaque: HashSet<String>,
    /// Calls in these functions execute before the map's startup handoff.
    pub initializing: HashSet<String>,
    pub host_functions: Vec<String>,
    pub local: HashSet<String>,
    pub natives: HashSet<String>,
}

fn select(tree: &Value, names: &[&str]) -> Result<Vec<Call>, Failure> {
    rows(tree, "calls")?
        .iter()
        .filter(|row| row[3].as_str().is_some_and(|s| names.contains(&s)))
        .map(|row| serde_json::from_value(row.clone()).map_err(|e| Failure::Query(e.to_string())))
        .collect()
}

fn declarations(tree: &Value) -> Result<Vec<String>, Failure> {
    rows(tree, "functions")?
        .iter()
        .map(|row| name(&row[2]))
        .collect()
}

fn initialization(files: [(&Value, &[String]); 2]) -> Result<HashSet<String>, Failure> {
    let mut edges = BTreeMap::<&str, Vec<&str>>::new();
    for (tree, names) in files {
        for row in rows(tree, "calls")? {
            let Some(owner) = row[2].as_u64().and_then(|i| names.get(i as usize)) else {
                continue;
            };
            let callee = row[3]
                .as_str()
                .ok_or_else(|| Failure::Query("Missing startup call".into()))?;
            edges.entry(owner).or_default().push(callee);
        }
    }
    let mut pending = vec!["InitMap"];
    let mut seen = HashSet::new();
    while let Some(function) = pending.pop() {
        if !seen.insert(function.to_owned()) {
            continue;
        }
        if let Some(children) = edges.get(function) {
            pending.extend(children.iter().copied());
        }
    }
    Ok(seen)
}

impl Analysis<'_> {
    pub fn dispatch_calls(&mut self, source: &str) -> Result<Option<Vec<Call>>, Failure> {
        let tree = self.callback_tree(source)?;
        if !rows(&tree, "errors")?.is_empty() {
            return Ok(None);
        }
        select(&tree, &["TriggerExecute", "TriggerStop"]).map(Some)
    }

    pub fn library_dispatch(
        &mut self,
        effects: &Effects,
        library: &str,
        source: &str,
        selected: &BTreeMap<String, String>,
    ) -> Result<Option<Library>, Failure> {
        if selected.is_empty() {
            return Ok(None);
        }
        let tree = self.callback_tree(library)?;
        let Some(syntax) = project(&tree)? else {
            return Ok(None);
        };
        let host = self.callback_tree(source)?;
        if !rows(&host, "errors")?.is_empty() {
            return Ok(None);
        }
        let functions = declarations(&tree)?;
        let host_functions = declarations(&host)?;
        let initializing = initialization([(&tree, &functions), (&host, &host_functions)])?;
        let mut local: HashSet<_> = host_functions.iter().cloned().collect();
        local.extend(functions.iter().cloned());
        let mut creation = vec![];
        for row in rows(&tree, "triggers")? {
            if row["name"] != "TriggerCreate" {
                continue;
            }
            let Some(h) = row["handle"].as_str().filter(|h| selected.contains_key(*h)) else {
                continue;
            };
            let owner = serde_json::from_value(row["owner"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
            creation.push((h.to_owned(), owner));
        }
        let requested: HashSet<_> = selected.values().collect();
        let globals = tree["state"]["globals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                Some((
                    row[0].as_str()?.to_owned(),
                    (row[1].as_str()?.to_owned(), row[2].as_array()?.len()),
                ))
            })
            .collect();
        let int_arrays = tree["state"]["globals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row[1] == "int" && row[2].as_array().is_some_and(|dims| dims.len() == 1))
            .filter_map(|row| row[0].as_str().map(str::to_owned))
            .collect();
        let lifecycle = [
            "TriggerCreate",
            "TriggerExecute",
            "TriggerStop",
            "TriggerEnable",
            "TriggerIsEnabled",
            "TriggerAddEventDialogControl",
            "TriggerAddEventUnitClick",
        ];
        let mut definitions = vec![];
        let mut bodies = BTreeMap::new();
        let view = ScalarText::new(library);
        let natives = self
            .frontend
            .core_symbols()
            .map(str::to_owned)
            .collect::<HashSet<_>>();
        let names = functions.iter().map(String::as_str).collect::<HashSet<_>>();
        let mut edges = vec![];
        let mut procedures = vec![];
        for f in effects
            .functions(library, Some(syntax))
            .map_err(Failure::InvalidPlan)?
        {
            if f.kind == "void" {
                procedures.push((f.name.clone(), f.arguments, f.body));
            }
            let unresolved = f.calls.iter().any(|(callee, _)| {
                !names.contains(callee.as_str())
                    && (!natives.contains(callee) || local.contains(callee))
            });
            edges.push((
                f.name.clone(),
                f.calls.iter().map(|(callee, _)| callee.clone()).collect(),
                unresolved,
            ));
            if !requested.contains(&f.name) {
                continue;
            }
            let body = (
                f.kind.clone(),
                view.slice(f.arguments.0, f.arguments.1).into(),
                view.slice(f.body.0, f.body.1).into(),
            );
            bodies.insert(f.name.clone(), body);
            definitions.push(f);
        }
        Ok(Some(Library {
            creation,
            initializing,
            host_functions,
            functions,
            local,
            definitions,
            bodies,
            calls: select(&tree, &["TriggerEnable", "TimerGetElapsed"])?,
            callers: select(&host, &["TriggerExecute", "TriggerStop"])?,
            registrations: select(&tree, &lifecycle)?,
            host_registrations: select(&host, &lifecycle)?,
            control_writes: select(&tree, &["DialogControlLastCreated"])?
                .into_iter()
                .filter(|row| row.2 >= 0 && row.4 == 0)
                .map(|row| row.0)
                .collect(),
            int_arrays,
            globals,
            procedures,
            opaque: ums_galaxy::effects::suspending(&edges),
            natives,
        }))
    }
}
