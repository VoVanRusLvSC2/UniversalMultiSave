//! Project the original Recovery tree once per source. Plan every replacement
//! against the same immutable include set before publishing any changed body.
use super::{Analysis, Failure, Session};
use crate::parse::decode;
use serde_json::Value;
use ums_galaxy::inventory::retention::{self, Counts, Target};
use ums_galaxy::{
    frames::scroll::{self, Claims, Function},
    inventory::publication::{self, Anchor, Caption, Evidence, Group},
};

fn invalid(name: &str) -> Failure {
    Failure::Query(format!("Invalid Recovery publication field: {name}"))
}

fn list<'a>(tree: &'a Value, name: &str) -> Result<&'a [Value], Failure> {
    match tree.get(name) {
        None => Ok(&[]),
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(invalid(name)),
    }
}

fn label(value: &Value) -> Result<String, Failure> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(i) => Ok(i.to_string()),
        _ => Err(invalid("ordinal")),
    }
}

// Recovery normalizes positions to Unicode scalar offsets in Session::tree.
// Deserialize just the requested typed columns, leaving unrelated facts alone.
macro_rules! field {
    ($value:expr) => {
        serde_json::from_value($value.clone()).map_err(|_| invalid(stringify!($value)))?
    };
}

pub fn evidence(w: &Value) -> Result<Evidence, Failure> {
    if !w.is_object() {
        return Err(invalid("widgets"));
    }
    let mut facts = Evidence::default();
    for row in list(w, "startupCaptions")? {
        let reset = if row.get("reset").is_some() {
            Some((field!(row["parent"]), field!(row["reset"])))
        } else {
            None
        };
        let dependencies = if row.get("dependencies").is_some() {
            field!(row["dependencies"])
        } else {
            vec![]
        };
        facts.captions.push(Caption {
            chain: field!(row["chain"]),
            ordinal: label(&row["ordinal"])?,
            decl: field!(row["decl"]),
            stop: field!(row["stop"]),
            image: row.get("image").and_then(Value::as_bool).unwrap_or(false),
            reset,
            dependencies,
        });
    }
    for row in list(w, "startupAnchors")? {
        facts.anchors.push(Anchor {
            chain: field!(row[0]),
            local: field!(row[1]),
            decl: field!(row[2]),
            positions: field!(row[3]),
            repeated: if row.get(4).is_some() {
                Some(field!(row[4]))
            } else {
                None
            },
        })
    }
    for row in list(w, "literalCells")? {
        facts.cells.push((
            field!(row[0]),
            label(&row[1])?,
            field!(row[2]),
            field!(row[3]),
            field!(row[4]),
        ));
    }
    for row in list(w, "layoutGroups")? {
        facts.groups.push(Group {
            chain: field!(row["chain"]),
            decl: field!(row["decl"]),
            stop: field!(row["stop"]),
            parts: field!(row["parts"]),
        });
    }
    for row in list(w, "loopPublications")? {
        facts.columns.push(field!(row))
    }
    for row in list(w, "overwrittenClaims")? {
        facts.overwritten.push(field!(row))
    }
    Ok(facts)
}

fn definitions(tree: &Value) -> Result<Vec<Function>, Failure> {
    list(tree, "functions")?
        .iter()
        .map(|row| Ok((field!(row[0]), field!(row[1]), field!(row[2]))))
        .collect()
}

pub type Changes = Vec<(usize, String)>;
impl Analysis<'_> {
    fn tree_for_publication(
        &self,
        vm: &mut Session,
        source: &str,
    ) -> Result<Option<Value>, Failure> {
        let raw = vm.tree(self.cache, self.policy, source.to_owned())?;
        let tree = decode(&raw)?;
        if !tree["errors"]
            .as_array()
            .ok_or_else(|| invalid("errors"))?
            .is_empty()
        {
            return Ok(None);
        }
        Ok(Some(tree))
    }

    /// Lifetime edits are paired with GUI edits. Never accept a damaged
    /// syntax tree or publish just one half of the dialog/control pair.
    pub fn guard_lifetimes(
        &self,
        source: &str,
        checks: &[(Target, Counts)],
        libraries: &[String],
    ) -> Result<String, Failure> {
        let Some((first, _)) = checks.first() else {
            return Ok(source.to_owned());
        };
        let mut vm = self.project_session()?;
        let raw = vm.tree(self.cache, self.policy, source.to_owned())?;
        let tree = decode(&raw)?;
        if let Some(error) = tree["errors"]
            .as_array()
            .ok_or_else(|| invalid("errors"))?
            .first()
        {
            return Err(Failure::InvalidPlan(format!(
                "Cannot verify retained {} lifetime: {error}",
                first.name()
            )));
        }
        let functions = definitions(&tree)?;
        let mut calls = Vec::new();
        for row in tree["calls"].as_array().ok_or_else(|| invalid("calls"))? {
            let name = row[3].as_str().ok_or_else(|| invalid("callee"))?;
            if name == "CutsceneGetTriggerControl"
                || checks.iter().any(|(target, _)| target.native() == name)
            {
                calls.push((
                    field!(row[0]),
                    field!(row[1]),
                    name.to_owned(),
                    field!(row[4]),
                ));
            }
        }
        retention::guard_all(source, checks, libraries, &functions, &calls)
            .map_err(Failure::InvalidPlan)
    }

    pub fn scroll_publications(
        &self,
        source: &str,
        libraries: &[String],
        tracked: bool,
    ) -> Result<(String, Claims), Failure> {
        let unchanged = || Ok((source.to_owned(), Claims::new()));
        if !scroll::relevant(source) {
            return unchanged();
        }
        let mut vm = self.project_session()?;
        let Some(tree) = self.tree_for_publication(&mut vm, source)? else {
            return unchanged();
        };
        let functions = definitions(&tree)?;
        drop(tree);
        for library in libraries.iter().filter(|s| scroll::inspect_library(s)) {
            let Some(tree) = self.tree_for_publication(&mut vm, library)? else {
                return unchanged();
            };
            if scroll::shadowed(&definitions(&tree)?) {
                return unchanged();
            }
        }
        self.publish_labels(source, libraries, &functions, tracked)
    }

    pub fn retained_controls(&self, sources: &[String]) -> Result<Changes, Failure> {
        let mut vm = self.project_session()?;
        let mut changes = vec![];
        for (index, source) in sources.iter().enumerate() {
            if !publication::relevant(source) {
                continue;
            }
            let Some(tree) = self.tree_for_publication(&mut vm, source)? else {
                continue;
            };
            let facts = evidence(&tree["widgets"])?;
            drop(tree);
            if let Some(output) =
                publication::retain(sources, index, &facts).map_err(Failure::InvalidPlan)?
            {
                changes.push((index, output));
            }
        }
        Ok(changes)
    }
}
