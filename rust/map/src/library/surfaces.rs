//! Prove the initial visibility of authored panels in one descriptor pass.
//! The default is usable only with a unique, literal GameUI frame. Missing,
//! ambiguous or animated descriptors leave the binding partial.
use super::{folded, layout, read_component};
use crate::xml;
use roxmltree::Node;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use ums_galaxy::{
    inventory::stock::Rule,
    transfer::active_captions::{dispatched, Edge},
};

type Names = HashSet<String>;
pub type Candidate = (String, String, String, String, usize, usize);
pub type Change = (usize, String, String, String, i8, String);

#[derive(Default)]
pub struct Evidence {
    pub panels: Vec<Candidate>,
    pub edges: Vec<Edge>,
    pub startup: Names,
    pub permanent: HashMap<String, String>,
    pub includes: Names,
    pub routes: HashMap<String, Vec<Rule>>,
}

fn visible(node: Node<'_, '_>) -> Option<i8> {
    if node.attribute("type") != Some("Frame")
        || node.attribute("template").is_some_and(|s| !s.is_empty())
    {
        return None;
    }
    let mut props = node.children().filter(|n| n.has_tag_name("Visible"));
    let prop = props.next()?;
    if props.next().is_some()
        || prop.attributes().len() != 1
        || prop.children().any(|c| c.is_element())
    {
        return None;
    }
    match prop.attribute("val")?.to_ascii_lowercase().as_str() {
        "true" => Some(1),
        "false" => Some(0),
        _ => None,
    }
}

fn defaults(folder: &Path, keys: &HashMap<String, String>) -> Option<HashMap<String, i8>> {
    let desc = read_component(folder, "Base.SC2Data/UI/Layout/DescIndex.SC2Layout").ok()?;
    let index = xml::parse(&desc, "UI descriptor index").ok()?;
    let root = index.root_element();
    if !root.has_tag_name("Desc")
        || root
            .children()
            .filter(Node::is_element)
            .any(|n| n.attributes().len() != 1)
    {
        return None;
    }
    let mut found = HashMap::new();
    let mut seen = Names::new();
    let mut remaining = super::MAX_SCRIPT;
    for (_, file) in layout::members(&desc).ok()? {
        if !file
            .to_ascii_lowercase()
            .starts_with("base.sc2data\\ui\\layout\\")
        {
            return None;
        }
        let text = read_component(folder, &file).ok()?;
        remaining = remaining.checked_sub(text.len() as u64)?;
        let doc = xml::parse(&text, "UI descriptor").ok()?;
        let root = doc.root_element();
        if !root.has_tag_name("Desc")
            || root.descendants().any(|n| {
                n.has_tag_name("Include")
                    || n.has_tag_name("Animation")
                    || n.tag_name().namespace().is_some()
            })
        {
            return None;
        }
        let mut pending = vec![(root, String::new(), "", 0)];
        while let Some((parent, prefix, origin, depth)) = pending.pop() {
            if depth > 64 {
                return None;
            }
            for node in parent.children().filter(|n| n.has_tag_name("Frame")) {
                let name = format!("{prefix}{}", node.attribute("name").unwrap_or(""));
                let game = node.attribute("file").unwrap_or(origin);
                let key = folded(&name);
                if let Some(target) = keys.get(&key) {
                    if !seen.insert(key) || game != "GameUI" || &name != target {
                        found.remove(target);
                    } else if let Some(initial) = visible(node) {
                        found.insert(name.clone(), initial);
                    }
                }
                pending.push((node, format!("{name}/"), game, depth + 1));
            }
        }
    }
    Some(found)
}

impl Evidence {
    pub fn bind(self, folder: Option<&Path>, report: &[String]) -> Vec<Change> {
        if self.panels.is_empty()
            || [
                "DialogControlSetVisible",
                "DialogControlFadeTransparency",
                "DialogControlSetPosition",
                "DialogControlHookupStandard",
                "DialogControlLastCreated",
                "DialogControlDestroyAll",
                "DialogDestroyAll",
                "PlayerGroupAll",
                "TriggerExecute",
            ]
            .iter()
            .any(|n| self.includes.contains(*n))
        {
            return vec![];
        }
        let once = dispatched(
            self.edges,
            self.startup,
            self.permanent,
            self.includes.clone(),
        );
        let keys = self
            .panels
            .iter()
            .filter(|p| p.2 == "layout")
            .filter_map(|p| {
                let path = p.1.strip_prefix('"')?.strip_suffix('"')?;
                if path.is_empty()
                    || !path
                        .chars()
                        .all(|c| c.is_alphanumeric() || "_/ -".contains(c))
                {
                    return None;
                }
                let key = format!("GameUI/{path}");
                Some((folded(&key), key))
            })
            .collect::<HashMap<_, _>>();
        let initial = folder
            .filter(|_| !keys.is_empty())
            .and_then(|f| defaults(f, &keys))
            .unwrap_or_default();
        let mut changes = vec![];
        let mut seen = Names::new();
        for (field, path, mode, owner, visible, fades) in self.panels {
            if self.includes.contains(&owner)
                || self.includes.contains(field.split('.').next().unwrap())
                || !seen.insert(field.clone())
            {
                continue;
            }
            let Some([(axes, kind, binding)]) = self.routes.get(&field).map(Vec::as_slice) else {
                continue;
            };
            if !axes.is_empty() || kind != "c_triggerControlTypePanel" || binding != &path {
                continue;
            }
            let claim = format!("Partial\tControl\t{field}\tStock layout with 1 binding rules.");
            let mut rows = report
                .iter()
                .enumerate()
                .filter(|(_, r)| r.starts_with(&claim));
            let (Some((index, _)), None) = (rows.next(), rows.next()) else {
                continue;
            };
            let (value, properties) = match mode.as_str() {
                "seeded" if once.contains(&owner) => {
                    (-1, "visibility, placement and fade timeline")
                }
                "layout" if fades == 0 => {
                    let Some(&v) = initial.get(&format!("GameUI/{}", path.trim_matches('"')))
                    else {
                        continue;
                    };
                    (v, "visibility including XML default")
                }
                _ => continue,
            };
            let message=format!("Supported\tControl\t{field}\tAuthored panel {properties}. Single hookup, path, type, per-seat journal and replay checks.");
            let note = format!(
                "PanelSurface50\tControl\t{field}\t{path}\t{value}\t{owner}\t{visible}\t{fades}"
            );
            changes.push((index, message, field, path, value, note));
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn ambiguous_default_cannot_override_a_sibling() {
        let folder = tempfile::tempdir().unwrap();
        let base = folder.path().join("Base.SC2Data/UI/Layout");
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("DescIndex.SC2Layout"),r#"<Desc><Include path="UI/Layout/First.SC2Layout"/><Include path="UI/Layout/Last.SC2Layout"/></Desc>"#).unwrap();
        fs::write(
            base.join("First.SC2Layout"),
            r#"<Desc>
           <Frame name="GameUI/HUD" file="GameUI">
           <Frame name="A" type="Frame"><Visible val="False"/></Frame>
           <Frame name="B" type="Frame"><Visible val="True"/></Frame>
           </Frame></Desc>"#,
        )
        .unwrap();
        let keys = ["GameUI/HUD/A", "GameUI/HUD/B"]
            .into_iter()
            .map(|s| (folded(s), s.to_owned()))
            .collect();
        let read = || defaults(folder.path(), &keys);
        let last = base.join("Last.SC2Layout");
        fs::write(&last, "<Desc/>").unwrap();
        let both = read().unwrap();
        assert_eq!(both["GameUI/HUD/A"], 0);
        assert_eq!(both["GameUI/HUD/B"], 1);
        fs::write(&last,r#"<Desc><Frame name="GameUI/HUD/a" file="GameUI" type="Frame"><Visible val="true"/></Frame></Desc>"#).unwrap();
        assert_eq!(read().unwrap(), HashMap::from([("GameUI/HUD/B".into(), 1)]));
        fs::write(&last, "<Desc><Animation/></Desc>").unwrap();
        assert!(read().is_none());
        fs::write(&last, "<Desc>").unwrap();
        assert!(read().is_none());
    }
}
