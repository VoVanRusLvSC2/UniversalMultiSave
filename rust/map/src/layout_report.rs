//! Index layout frames once per map. Several frames may share a short name,
//! so every alias retains all candidates in source order.
use crate::{components, xml};
use roxmltree::Document;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::{io, path::Path};
use ums_galaxy::audit::interface::{self, Binding};

#[derive(Default)]
pub struct Layouts {
    pub files: BTreeMap<String, Value>,
    pub risks: Vec<String>,
    pub custom_blocks: usize,
    aliases: HashMap<String, Vec<[String; 2]>>,
}

impl Layouts {
    pub fn read(root: &Path) -> io::Result<Self> {
        let mut result = Self::default();
        for (key, file) in components::index(root)? {
            if key == "triggers" {
                let text = xml::read(&file)?;
                let doc = Document::parse(&text)
                    .map_err(|e| components::invalid(format!("Triggers: {e}")))?;
                result.custom_blocks = doc
                    .root_element()
                    .children()
                    .filter(|n| n.has_tag_name("Element"))
                    .flat_map(|n| n.children())
                    .filter(|n| n.has_tag_name("ScriptCode"))
                    .count();
            } else if key.ends_with(".sc2layout") {
                let path = components::relative(root, &file)?;
                let raw = xml::read(&file)?;
                if let Err(e) = result.index(&path, &raw) {
                    result.risks.push(format!("{path} {e}"));
                }
            }
        }
        Ok(result)
    }

    fn index(&mut self, path: &str, text: &str) -> Result<(), roxmltree::Error> {
        // Parse before adding aliases. An invalid document cannot provide a
        // partial match for a script referring to a different file.
        let doc = Document::parse(text)?;
        let stem = Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let mut includes = Vec::new();
        let mut frames = Vec::new();
        let mut parents = HashMap::<_, String>::new();
        for node in doc.root_element().descendants() {
            if node.has_tag_name("Include") {
                includes.push(node.attribute("path"));
            }
            if !node.has_tag_name("Frame") || node == doc.root_element() {
                continue;
            }
            let parent = node
                .ancestors()
                .skip(1)
                .find_map(|p| parents.get(&p.id()))
                .map_or("", String::as_str);
            let name = node.attribute("name").unwrap_or("");
            let full = format!("{parent}/{name}").trim_matches('/').to_owned();
            frames.push(json!({"path":full,"parent":parent,"type":node.attribute("type"),"template":node.attribute("template")}));
            let short = full.rsplit('/').next().unwrap_or_default();
            let qualified = format!("{stem}/{full}");
            for alias in [
                Some(full.as_str()),
                Some(qualified.as_str()),
                (short != full).then_some(short),
            ]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            {
                self.aliases
                    .entry(alias.to_owned())
                    .or_default()
                    .push([path.to_owned(), full.clone()]);
            }
            parents.insert(node.id(), full);
        }
        self.files.insert(
            path.to_owned(),
            json!({"includes":includes,"frames":frames}),
        );
        Ok(())
    }

    pub fn resolve(&self, path: &str, binding: &Binding) -> Value {
        let matches = binding
            .target
            .as_deref()
            .and_then(|name| self.aliases.get(name.trim_start_matches('$')))
            .map_or(&[][..], Vec::as_slice);
        let status = match matches.len() {
            0 => "External or dynamic",
            1 => "Matched",
            _ => "Ambiguous",
        };
        json!({"file":path,"call":binding.call,"matches":matches,"status":status})
    }
}

pub type CallSite = (String, usize);
pub type Function = (String, Vec<CallSite>, Vec<CallSite>);

pub struct Report {
    layouts: Layouts,
    files: BTreeMap<String, Value>,
    external: BTreeMap<String, Vec<String>>,
    bindings: Vec<Value>,
}

impl Report {
    pub fn read(root: &Path) -> io::Result<Self> {
        Ok(Self {
            layouts: Layouts::read(root)?,
            files: BTreeMap::new(),
            external: BTreeMap::new(),
            bindings: Vec::new(),
        })
    }

    pub fn dependency(&mut self, path: String, source: &str) {
        match interface::declarations(source) {
            Ok(names) => {
                self.external.insert(path, names.into_iter().collect());
            }
            Err(error) => self.layouts.risks.push(format!("{path} {error}")),
        }
    }

    pub fn script(
        &mut self,
        path: String,
        source: &str,
        functions: Vec<Function>,
        observers: Vec<String>,
    ) {
        let mut table = BTreeMap::new();
        for (name, sites, waits) in functions {
            let calls: BTreeSet<_> = sites.into_iter().map(|(name, _)| name).collect();
            let count = waits.iter().filter(|(name, _)| name == "Wait").count();
            table.insert(
                name,
                json!({"calls":calls,"waits":count,"suspensions":waits}),
            );
        }
        let mut observed = BTreeMap::new();
        for name in observers {
            *observed.entry(name).or_insert(0usize) += 1;
        }
        let info = interface::inventory(source).unwrap_or_else(|error| {
            self.layouts.risks.push(format!("{path} {error}"));
            interface::Inventory::default()
        });
        let mut calls = Vec::new();
        for binding in info.bindings {
            self.bindings.push(self.layouts.resolve(&path, &binding));
            calls.push(binding.call);
        }
        self.files.insert(path,json!({"functions":table,"observedCalls":observed,"aiCalls":info.ai,"globals":info.globals,"bindings":calls}));
    }

    pub fn as_json(&self) -> Value {
        json!({"files":self.files,"layouts":self.layouts.files,"risks":self.layouts.risks,
           "guiCustomBlocks":self.layouts.custom_blocks,"layoutBindings":self.bindings,"externalDeclarations":self.external})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_short_names_and_missing_frames() {
        let mut index = Layouts::default();
        index.index("UI/Test.SC2Layout",r#"<Desc><Include path="more"/><Frame name="One"><Container><Frame name="Action"/></Container></Frame><Frame name="Two"><Frame name="Action"/></Frame></Desc>"#).unwrap();
        assert_eq!(
            index.files["UI/Test.SC2Layout"]["frames"][1]["parent"],
            "One"
        );
        assert_eq!(index.files["UI/Test.SC2Layout"]["includes"][0], "more");
        assert!(index.index("lost", r#"<Desc><Frame name="One"/>"#).is_err());
        let status = |name| {
            index.resolve(
                "a",
                &Binding {
                    call: "f()".into(),
                    target: Some(String::from(name)),
                },
            )["status"]
                .clone()
        };
        assert_eq!(status("One"), "Matched");
        assert_eq!(status("$Test/Two/Action"), "Matched");
        assert_eq!(status("Action"), "Ambiguous");
        assert_eq!(status(""), "External or dynamic");
        assert_eq!(status("Missing"), "External or dynamic");
    }
}
