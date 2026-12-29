//! Resolve one immutable map-local script inventory. Keep pre-retention bodies
//! for frame classification and original (author) bodies for the call audit.
use crate::{components::relative, sources};
use roxmltree::Document;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use ums_galaxy::{effects::Effects, frames::scroll::Claims, libraries};
use ums_recovery::{
    analysis::{library_observers::Sources, publication::Changes, Analysis},
    Failure,
};

pub struct Inputs {
    pub external: Vec<(String, String)>,
    pub locals: Sources,
    pub labels: Claims,
    pub published: String,
    pub changes: Changes,
}

pub fn collect(
    ast: &Analysis<'_>,
    effects: &Effects,
    folder: &Path,
    xml: &str,
    code: &str,
) -> Result<Inputs, Failure> {
    let io = |e: std::io::Error| Failure::InvalidPlan(e.to_string());
    let mut locals = vec![];
    let mut bodies = vec![];
    for (file, text) in sources::local(folder).map_err(io)?.0 {
        let path = relative(folder, &file).map_err(io)?;
        if path.eq_ignore_ascii_case("MapScript.galaxy") {
            continue;
        }
        locals.push(path);
        bodies.push(text);
    }
    let doc = Document::parse(xml).map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let root = doc.root_element();
    let mut hooks = BTreeSet::new();
    let mut local = HashSet::new();
    for n in root.children() {
        if n.has_tag_name("Library") {
            if let Some(id) = n.attribute("Id").filter(|s| !s.is_empty()) {
                local.insert(id.to_string());
            }
        } else if n.has_tag_name("Element") && n.attribute("Type") == Some("CustomScript") {
            for name in n
                .children()
                .filter(|n| n.has_tag_name("InitFunc"))
                .filter_map(|n| n.text())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                hooks.insert(name);
            }
        }
    }
    if !hooks.is_empty() && !bodies.is_empty() {
        let suspended = ast.suspending_sources(
            effects,
            std::iter::once(code).chain(bodies.iter().map(String::as_str)),
        )?;
        let unsafe_hooks = hooks
            .into_iter()
            .filter(|s| suspended.contains(*s))
            .collect::<Vec<_>>();
        if !unsafe_hooks.is_empty() {
            return Err(Failure::InvalidPlan(format!(
                "Unowned script initializer can suspend: {}",
                unsafe_hooks.join(", ")
            )));
        }
    }
    let used = root
        .descendants()
        .filter_map(|n| n.attribute("Library"))
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let external = libraries::campaign(code, &local, &used).map_err(Failure::InvalidPlan)?;
    let (published, labels) = ast.scroll_publications(code, &bodies, true)?;
    bodies.insert(0, published);
    let changes = ast.retained_controls(&bodies)?;
    let published = bodies.remove(0);
    Ok(Inputs {
        external,
        labels,
        published,
        changes,
        locals: locals.into_iter().zip(bodies).collect(),
    })
}
