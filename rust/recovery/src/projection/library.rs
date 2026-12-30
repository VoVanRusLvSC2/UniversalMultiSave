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
#[derive(Default)]
pub struct Library {
    pub creation: Vec<(String, isize)>,
    pub functions: Vec<String>,
    pub definitions: Vec<Function>,
    pub bodies: BTreeMap<String, Body>,
    pub calls: Vec<Call>,
    pub callers: Vec<Call>,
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
        let mut local: HashSet<_> = declarations(&host)?.into_iter().collect();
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
        let mut definitions = vec![];
        let mut bodies = BTreeMap::new();
        let view = ScalarText::new(library);
        for f in effects
            .functions(library, Some(syntax))
            .map_err(Failure::InvalidPlan)?
        {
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
            functions,
            local,
            definitions,
            bodies,
            calls: select(&tree, &["TriggerEnable", "TimerGetElapsed"])?,
            callers: select(&host, &["TriggerExecute", "TriggerStop"])?,
            natives: self.frontend.core_symbols().map(str::to_owned).collect(),
        }))
    }
}
