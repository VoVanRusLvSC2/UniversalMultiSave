//! Project callback ownership, prologues and call edges from the same
//! scalar-offset tree. Keep file order intact because it assigns worker IDs.
use super::{name, number, project, rows, Analysis, Failure, Value};
use crate::{analysis::callbacks::Callbacks, parse::decode};
use std::collections::HashMap;
use ums_galaxy::{
    effects::Effects,
    frames::{
        barriers::Constants,
        editor,
        registrations::{local, Names},
    },
    triggers::{self, Registration},
};

fn valid(tree: &Value) -> Result<bool, Failure> {
    Ok(rows(tree, "errors")?.is_empty())
}

fn preambles(tree: &Value) -> Result<Vec<local::Preamble>, Failure> {
    if !valid(tree)? {
        return Ok(vec![]);
    }
    rows(tree, "preambles")?
        .iter()
        .map(|row| {
            Ok((
                number(&row[0])?,
                number(&row[1])?,
                number(&row[2])?,
                number(&row[3])?,
                number(&row[4])?,
            ))
        })
        .collect()
}

fn editor_spans(tree: &Value) -> Result<Vec<editor::Preamble>, Failure> {
    preambles(tree)?
        .into_iter()
        .map(|(start, cond, guard, end, owner)| {
            let function = rows(tree, "functions")?
                .get(owner)
                .ok_or_else(|| Failure::Query("Unknown callback owner".into()))?;
            Ok((name(&function[2])?, start, cond, guard, end))
        })
        .collect()
}

fn registrations(tree: &Value) -> Result<Option<Vec<Registration>>, Failure> {
    if !valid(tree)? {
        return Ok(None);
    }
    let mut result = Vec::new();
    for row in rows(tree, "triggers")? {
        let Some(callback) = row["callback"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let handle = match row.get("handle") {
            Some(Value::Null) => None,
            Some(handle) => Some(name(handle)?),
            None => return Err(Failure::Query("Missing callback handle".into())),
        };
        result.push((handle, callback.to_owned(), number(&row["line"])?));
    }
    Ok(Some(result))
}

fn bindings(tree: &Value) -> Result<(HashMap<String, String>, Constants), Failure> {
    let mut lazy = HashMap::new();
    let mut constants = Constants::new();
    if valid(tree)? {
        for row in rows(tree, "lazy")? {
            lazy.insert(name(&row[0])?, name(&row[1])?);
        }
        // Keep the existing nine-digit bound for expressions folded into guards.
        for row in rows(tree, "intConstants")? {
            let text = name(&row[1])?;
            if !text.is_empty() && text.len() <= 9 && text.bytes().all(|c| c.is_ascii_digit()) {
                constants.insert(
                    name(&row[0])?,
                    text.parse()
                        .map_err(|_| Failure::Query("Invalid guard integer".into()))?,
                );
            }
        }
    }
    Ok((lazy, constants))
}

impl Analysis<'_> {
    pub(super) fn callback_tree(&mut self, source: &str) -> Result<Value, Failure> {
        decode(
            &self
                .worker
                .tree(self.cache, self.policy, source.to_owned())?,
        )
    }

    pub fn callback_entries(
        &mut self,
        source: &str,
        suspenders: &Names,
    ) -> Result<Vec<Registration>, Failure> {
        let events = registrations(&self.callback_tree(source)?)?;
        triggers::entries(source, suspenders, events).map_err(Failure::InvalidPlan)
    }

    pub fn editor_preambles(&mut self, source: &str) -> Result<Vec<editor::Preamble>, Failure> {
        editor_spans(&self.callback_tree(source)?)
    }

    pub fn local_callbacks(
        &mut self,
        effects: &Effects,
        files: Vec<(String, bool)>,
        entries: Vec<Registration>,
        source: &str,
        helpers: Names,
    ) -> Result<Callbacks, Failure> {
        let mut sources = Vec::with_capacity(files.len());
        for (text, private) in files {
            let tree = self.callback_tree(&text)?;
            let syntax = if text.contains('{') {
                project(&tree)?
            } else {
                None
            };
            sources.push((text, syntax, preambles(&tree)?, private));
        }
        let (lazy, constants) = bindings(&self.callback_tree(source)?)?;
        let targets =
            local::collect(effects, sources, entries, lazy).map_err(Failure::InvalidPlan)?;
        Ok(Callbacks {
            targets,
            constants,
            helpers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn ambiguous_syntax_cannot_authorize_callback_rewrites() {
        let tree = json!({"errors":[1]});
        assert_eq!(registrations(&tree).unwrap(), None);
        assert!(editor_spans(&tree).unwrap().is_empty());
        assert_eq!(bindings(&tree).unwrap(), Default::default());
    }
    #[test]
    fn callbacks_preserve_indices_nullable_handles_and_guard_bounds() {
        let mut tree = json!({"errors":[], "functions":[[0,2,"A"],[11,53,"B"]],
            "preambles":[[15,18,21,30,1]],"triggers":[{"handle":null,"callback":"B","line":2},
            {"callback":null},{"handle":"job","callback":"A","line":3}],
            "lazy":[["A","job"]],"intConstants":[["N","123456789"],["Z","0"],["L","1000000000"],["X","1+1"]]});
        assert_eq!(
            editor_spans(&tree).unwrap(),
            vec![("B".into(), 15, 18, 21, 30)]
        );
        assert_eq!(
            registrations(&tree).unwrap().unwrap(),
            vec![(None, "B".into(), 2), (Some("job".into()), "A".into(), 3)]
        );
        let (lazy, constants) = bindings(&tree).unwrap();
        assert_eq!(lazy["A"], "job");
        assert_eq!(
            constants,
            HashMap::from([("N".into(), 123456789), ("Z".into(), 0)])
        );
        tree["preambles"][0][4] = json!(2);
        assert!(editor_spans(&tree).is_err());
    }
}

type DispatchCall = (usize, usize, isize, String, usize);
impl Analysis<'_> {
    pub fn dispatch_calls(&mut self, source: &str) -> Result<Option<Vec<DispatchCall>>, Failure> {
        let tree = self.callback_tree(source)?;
        if !valid(&tree)? {
            return Ok(None);
        }
        let mut calls = vec![];
        for row in rows(&tree, "calls")? {
            if matches!(row[3].as_str(), Some("TriggerExecute" | "TriggerStop")) {
                calls.push(
                    serde_json::from_value(row.clone())
                        .map_err(|e| Failure::Query(e.to_string()))?,
                );
            }
        }
        Ok(Some(calls))
    }
}
