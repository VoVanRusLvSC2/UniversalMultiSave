//! Stage editable callbacks and dynamic trigger observation against a single
//! editor snapshot. A failed observer installation must not publish the
//! already compiled include or leave XML ahead of the runnable export.
use super::{children, script_code, Transaction};
use crate::gui::{dispatch::sources::Files, transaction::splice};
use roxmltree::Document;
use std::collections::BTreeSet;
use ums_galaxy::frames::registrations::Names;
use ums_recovery::{analysis::Analysis, dynamic_plan::Updates, Failure};

pub const WATCH_ID: &str = "AB17D001";
pub type TextEdit = (usize, usize, String, String);

pub struct Scripts {
    files: Vec<(String, String)>,
    snippets: Vec<String>,
    addresses: Vec<(usize, usize)>,
    custom: Vec<(String, usize)>,
    root: Option<(usize, bool)>,
    collision: bool,
}

pub struct Changes {
    pub code: String,
    pub observed: bool,
    pub files: Updates,
    pub text: Vec<TextEdit>,
    pub edits: Transaction,
    pub notes: Vec<String>,
}

impl Scripts {
    pub fn read(xml: &str, files: Vec<(String, String)>) -> Result<Self, String> {
        let doc = Document::parse(xml).map_err(|e| e.to_string())?;
        let mut result = Self {
            files,
            snippets: vec![],
            addresses: vec![],
            custom: vec![],
            root: None,
            collision: false,
        };
        for (i, node) in children(doc.root_element()).enumerate() {
            if node.has_tag_name("Root") {
                result
                    .root
                    .get_or_insert((i, children(node).next().is_some()));
            }
            if !node.has_tag_name("Element") {
                continue;
            }
            let id = node.attribute("Id").unwrap_or_default();
            result.collision |= id == WATCH_ID;
            let mut custom = node.attribute("Type") == Some("CustomScript");
            for (j, script) in children(node)
                .enumerate()
                .filter(|(_, n)| n.has_tag_name("ScriptCode"))
            {
                let text = script.text().unwrap_or_default();
                if !text.is_empty() {
                    if custom {
                        result.custom.push((id.into(), result.snippets.len()));
                    }
                    result.addresses.push((i, j));
                    result.snippets.push(text.to_owned());
                }
                custom = false;
            }
        }
        Ok(result)
    }

    pub fn sources(&self) -> Files {
        Files {
            includes: self
                .files
                .iter()
                .map(|(path, text)| (path.replace('\\', "/"), text.clone()))
                .collect(),
            scripts: self
                .custom
                .iter()
                .map(|(id, index)| (id.clone(), self.snippets[*index].clone()))
                .collect(),
        }
    }

    fn install(&self, edits: &mut Transaction, definition: &str) -> Result<(), String> {
        if self.collision {
            return Err("Dynamic trigger guard ID collision".into());
        }
        let (root, has_items) = self
            .root
            .ok_or("Missing editor root for dynamic trigger guards")?;
        edits.change(
            &[root],
            vec![],
            has_items.then_some(0),
            format!(r#"<Item Type="CustomScript" Id="{WATCH_ID}" />"#),
        )?;
        edits.append(
            &[],
            &format!(
                r#"<Element Type="CustomScript" Id="{WATCH_ID}">{}</Element>"#,
                script_code(definition)
            ),
        );
        Ok(())
    }

    pub fn finish(
        mut self,
        ast: &mut Analysis<'_>,
        mut code: String,
        local_files: Updates,
        local_scripts: Updates,
        unstable: Names,
    ) -> Result<Changes, Failure> {
        let mut changed = BTreeSet::new();
        let mut original = std::collections::BTreeMap::new();
        for (index, text) in local_files {
            let row = self
                .files
                .get_mut(index)
                .ok_or_else(|| Failure::InvalidPlan("Unknown callback include".into()))?;
            if !changed.insert(index) {
                return Err(Failure::InvalidPlan(
                    "Duplicate callback include edit".into(),
                ));
            }
            row.1 = text;
        }
        for (ordinal, body) in local_scripts {
            let &(_, index) = self
                .custom
                .get(ordinal)
                .ok_or_else(|| Failure::InvalidPlan("Unknown custom script".into()))?;
            let text = super::script_text(&body);
            if original
                .insert(index, std::mem::replace(&mut self.snippets[index], text))
                .is_some()
            {
                return Err(Failure::InvalidPlan("Duplicate custom script edit".into()));
            }
        }
        let mut edits = Transaction::default();
        let mut notes = vec![];
        let plan = ast.dynamic_plan(&code, &self.files, &self.snippets, unstable)?;
        let observed = plan.is_some();
        if let Some((updated, definition, files, scripts, report)) = plan {
            self.install(&mut edits, &definition)
                .map_err(Failure::InvalidPlan)?;
            for (index, text) in files {
                changed.insert(index);
                self.files[index].1 = text;
            }
            for (index, text) in scripts {
                original
                    .entry(index)
                    .or_insert_with(|| std::mem::take(&mut self.snippets[index]));
                self.snippets[index] = text;
            }
            code = updated;
            notes = report;
        }
        let files = changed
            .into_iter()
            .map(|i| (i, std::mem::take(&mut self.files[i].1)))
            .collect();
        let text = original
            .into_iter()
            .map(|(i, before)| {
                let (parent, child) = self.addresses[i];
                (parent, child, before, std::mem::take(&mut self.snippets[i]))
            })
            .collect();
        Ok(Changes {
            code,
            observed,
            files,
            text,
            edits,
            notes,
        })
    }
}

impl Changes {
    /// Preserve attributes, comments and siblings by replacing only leaf text.
    pub fn editor_xml(&self, xml: &str) -> Result<String, String> {
        if self.text.is_empty() {
            return self.edits.clone().apply(xml);
        }
        let doc = Document::parse(xml).map_err(|e| e.to_string())?;
        let top = children(doc.root_element()).collect::<Vec<_>>();
        let mut writes = vec![];
        for &(i, j, ref before, ref after) in &self.text {
            let node = top
                .get(i)
                .and_then(|n| children(*n).nth(j))
                .ok_or("Missing editor script")?;
            if !node.has_tag_name("ScriptCode")
                || node.text() != Some(before.as_str())
                || node.children().count() != 1
            {
                return Err("Stale or non-leaf editor script".into());
            }
            let value = node.first_child().ok_or("Missing editor script text")?;
            writes.push((value.range(), crate::xml::escape(after)));
        }
        self.edits.clone().apply(&splice(xml, writes)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ums_recovery::query::{Cache, Policy, Session};

    #[test]
    fn observer_sees_compiled_sources_and_preserves_unrelated_xml() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut session = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut session,
            cache: &cache,
            policy: Policy::Memory,
        };
        let xml = r#"<T><!--author--><Root><Item Type="Category" Id="C"/></Root>
            <Element Type="FunctionCall" Id="K"><ScriptCode>TriggerDestroy(old);</ScriptCode></Element>
            <Element Type="CustomScript" Id="S"><ScriptCode note="keep">if (a &lt; b) { Previous(); }</ScriptCode></Element>
            <Library Id="L"><Element><ScriptCode>TriggerDestroy(other);</ScriptCode></Element></Library></T>"#;
        let script = "void Start() { if (a < b) { TriggerCreate(Select()); } }";
        let build = |ast: &mut Analysis<'_>| {
            let scripts = Scripts::read(xml, vec![("lib.galaxy".into(), "Old();".into())]).unwrap();
            assert_eq!(scripts.sources().scripts.len(), 1);
            scripts
                .finish(
                    ast,
                    script.into(),
                    vec![(0, "void Stop(){TriggerDestroy(old);}".into())],
                    vec![(0, script.into())],
                    Names::new(),
                )
                .unwrap()
        };
        let changes = build(&mut ast);
        assert!(changes.observed);
        assert_eq!(changes.notes.len(), 1);
        assert!(changes.files[0].1.contains("UMSW_WatchDestroy(old);"));
        assert!(changes.code.contains("UMSW_WatchCreate(Select())"));
        let output = changes.editor_xml(xml).unwrap();
        assert!(output.contains("<!--author-->"));
        assert!(output
            .contains(r#"<Root><Item Type="CustomScript" Id="AB17D001" /><Item Type="Category""#));
        assert!(output.contains(r#"<ScriptCode note="keep">"#));
        assert!(output.contains("a &lt; b"));
        assert!(output.contains("UMSW_WatchCreate(Select())"));
        assert!(output.contains("UMSW_WatchDestroy(old);"));
        assert!(output.contains("<ScriptCode>TriggerDestroy(other);</ScriptCode>"));
        assert!(!output.contains("Previous();"));
        assert!(build(&mut ast)
            .editor_xml(&xml.replace("Previous", "Changed"))
            .is_err());
    }
}
