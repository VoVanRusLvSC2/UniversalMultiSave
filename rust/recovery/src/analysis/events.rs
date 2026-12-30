//! Pair the same Recovery session with the native event compiler. Query
//! failures stay distinct from a negative eligibility result.
use super::Analysis;
use crate::Failure;
use std::collections::HashSet;
use ums_galaxy::{
    events::{self, clocks, EditedScripts, Output},
    recovery::Error,
};

impl Analysis<'_> {
    pub fn bind_events(
        &mut self,
        source: &str,
        actions: Vec<String>,
    ) -> Result<(Output, EditedScripts), Failure> {
        let mut snippets = Vec::with_capacity(actions.len());
        let mut active = false;
        for text in actions {
            let sites = self.binding_sites(&text, true)?;
            active |= !sites.is_empty();
            snippets.push((text, sites));
        }
        let sites = if active {
            self.binding_sites(source, false)?
        } else {
            vec![]
        };
        events::bindings(source, &sites, &snippets).map_err(Failure::Query)
    }

    pub fn bind_clocks(
        &mut self,
        source: &str,
        tree: &clocks::Tree,
        editor: clocks::Editor,
        entry: Option<String>,
    ) -> Result<clocks::Plan, Failure> {
        let startup: Option<HashSet<String>> = if let Some(name) = entry {
            Some(self.startup_chain(source, name)?)
        } else {
            None
        };
        clocks::plan(
            source,
            tree,
            editor,
            startup.as_ref(),
            |body, target, method| self.periodic_site(body, target, method),
        )
        .map_err(|error| match error {
            Error::Host(e) => e,
            Error::Invalid(s) => Failure::Query(s),
        })
    }
}

/// Project the same owner ordinals used by Recovery, including functions
/// with no registrations. Renumbering here would change indirect callers.
fn clock_tree(index: &serde_json::Value) -> Result<clocks::Tree, Failure> {
    let bad = || Failure::Query("Malformed Recovery clock inventory".into());
    let rows = |key: &str| index[key].as_array().ok_or_else(bad);
    let offset = |n: &serde_json::Value| {
        n.as_u64()
            .and_then(|v| usize::try_from(v).ok())
            .ok_or_else(bad)
    };
    let text = |n: &serde_json::Value| n.as_str().map(str::to_owned).ok_or_else(bad);
    let optional = |n: &serde_json::Value| {
        if n.is_null() {
            Ok(None)
        } else {
            text(n).map(Some)
        }
    };
    let mut tree = clocks::Tree::default();
    for row in rows("functions")? {
        tree.functions
            .push((offset(&row[0])?, offset(&row[1])?, text(&row[2])?));
    }
    let owner = |n: &serde_json::Value| {
        if n.as_i64().is_some_and(|id| id < 0) {
            return Ok(None);
        }
        let id = offset(n)?;
        if id >= tree.functions.len() {
            return Err(bad());
        }
        Ok(Some(id))
    };
    for row in rows("calls")? {
        if let Some(id) = owner(&row[2])? {
            tree.calls.push((id, text(&row[3])?));
        }
    }
    for row in rows("triggers")? {
        let Some(id) = owner(&row["owner"])? else {
            continue;
        };
        let method = text(&row["name"])?;
        if !matches!(
            method.as_str(),
            clocks::PERIODIC | clocks::ELAPSED | "TriggerCreate"
        ) {
            continue;
        }
        tree.registrations.push(clocks::Registration {
            owner: id,
            method,
            handle: optional(&row["handle"])?,
            callback: optional(&row["callback"])?,
            args: row["args"]
                .as_array()
                .ok_or_else(bad)?
                .iter()
                .map(text)
                .collect::<Result<_, _>>()?,
            line: offset(&row["line"])?,
        });
    }
    Ok(tree)
}
impl Analysis<'_> {
    pub fn project_clocks(
        &mut self,
        source: &str,
        editor: clocks::Editor,
        entry: Option<String>,
    ) -> Result<clocks::Plan, Failure> {
        let index = self.project_tree(source)?;
        let tree = clock_tree(&index)?;
        self.bind_clocks(source, &tree, editor, entry)
    }
}
