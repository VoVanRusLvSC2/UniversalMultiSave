//! Keep editor node references on the host. A GUI change carries its
//! trigger name and the ordinal of the original Event child, never a new ID.
use pyo3::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::events::clocks::{self, Editor, EventRef, Registration, Tree};

pub type RefFacts = HashMap<String, Vec<(String, bool, usize, bool)>>;
pub type RewindResult = (String, String, Vec<String>, Vec<String>, Vec<String>);
pub type ClockResult = (
    String,
    String,
    String,
    Vec<clocks::GuiChange>,
    BTreeMap<String, String>,
);

pub fn editor(refs: RefFacts, params: HashSet<String>) -> Editor {
    let triggers = refs
        .into_iter()
        .map(|(name, events)| {
            let rows = events
                .into_iter()
                .map(|(native, unique, parameter_count, imported)| EventRef {
                    native,
                    unique,
                    parameter_count,
                    imported,
                })
                .collect();
            (name, rows)
        })
        .collect();
    Editor { triggers, params }
}

pub fn tree(index: &Bound<'_, PyAny>) -> PyResult<Tree> {
    let mut tree = Tree::default();
    for entry in index.get_item("functions")?.try_iter()? {
        let row = entry?;
        tree.functions.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
        ));
    }
    for entry in index.get_item("calls")?.try_iter()? {
        let row = entry?;
        let owner = row.get_item(2)?.extract::<isize>()?;
        if owner >= 0 {
            tree.calls
                .push((owner as usize, row.get_item(3)?.extract()?))
        }
    }
    for entry in index.get_item("triggers")?.try_iter()? {
        let row = entry?;
        let owner = row.get_item("owner")?.extract::<isize>()?;
        let method: String = row.get_item("name")?.extract()?;
        if owner < 0
            || !matches!(
                method.as_str(),
                clocks::PERIODIC | clocks::ELAPSED | "TriggerCreate"
            )
        {
            continue;
        }
        tree.registrations.push(Registration {
            owner: owner as usize,
            method,
            handle: row.get_item("handle")?.extract()?,
            callback: row.get_item("callback")?.extract()?,
            args: row.get_item("args")?.extract()?,
            line: row.get_item("line")?.extract()?,
        });
    }
    Ok(tree)
}
