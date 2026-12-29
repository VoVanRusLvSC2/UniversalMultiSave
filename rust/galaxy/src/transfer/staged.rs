//! Bind unique creation edges to the same callback and dialog from Recovery.
use super::{Names, Routes};
use std::collections::HashMap;
pub(crate) const IMAGE: &str = "DialogControlCreate";
pub(crate) const LABEL: &str = "libNtve_gf_CreateDialogItemLabel";
pub(crate) const BUTTON: &str = "libNtve_gf_CreateDialogItemButton";

pub(crate) fn native(maker: &str) -> Result<&'static str, String> {
    match maker {
        IMAGE => Ok("c_triggerControlTypeImage"),
        LABEL => Ok("c_triggerControlTypeLabel"),
        BUTTON => Ok("c_triggerControlTypeButton"),
        _ => Err(format!("Unknown staged child constructor {maker}")),
    }
}
pub type Edge = (String, String, String, String);
pub type Candidate = (usize, String, String, String, Vec<String>);
pub type Route = (String, String, String, String, String);
pub type Selected = (usize, String, Route);

/// Recovery provides construction sites and the compiler provides frame
/// edges. An edge occurring twice has no unique execution to bind to.
pub fn select(
    facts: Vec<Candidate>,
    edges: Vec<Edge>,
    parents: &Routes,
    triggers: &Routes,
    mut occupied: Names,
) -> Vec<Selected> {
    let mut by_child = HashMap::new();
    for (field, owner, trigger, step) in edges {
        by_child
            .entry(field)
            .and_modify(|v| *v = None)
            .or_insert(Some((owner, trigger, step)));
    }
    // Multiple constructors for a single execution edge cannot be
    // disambiguated by their order in the syntax tree.
    let mut seen = Names::new();
    for (_, _, _, child, _) in &facts {
        if !seen.insert(child.clone()) {
            occupied.insert(child.clone());
        }
    }
    let mut result = Vec::new();
    for (i, callback, parent, child, makers) in facts {
        let [maker] = makers.as_slice() else { continue };
        let Ok(kind) = native(maker) else { continue };
        let Some(Some((owner, trigger, step))) = by_child.get(&child) else {
            continue;
        };
        if parents.get(&child) != Some(&parent)
            || triggers.get(trigger) != Some(&callback)
            || !occupied.insert(child)
        {
            continue;
        }
        result.push((
            i,
            kind.into(),
            (
                parent,
                trigger.clone(),
                owner.clone(),
                step.clone(),
                maker.clone(),
            ),
        ))
    }
    result
}
