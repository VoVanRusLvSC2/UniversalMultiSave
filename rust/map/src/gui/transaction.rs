//! Edits use child ordinals in the original document, never generated names.
//! Resolve all addresses before modifying the caller's document. A later
//! collision must leave earlier handlers and library scopes untouched.
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

pub type Patch = (Vec<usize>, Vec<usize>, Option<usize>, String);

#[derive(Clone, Default)]
pub struct Transaction {
    edits: BTreeMap<Vec<usize>, (Vec<usize>, Option<usize>, String)>,
}

pub(super) fn children<'a, 's: 'a>(n: Node<'a, 's>) -> impl Iterator<Item = Node<'a, 's>> {
    n.children().filter(|n| n.is_element())
}

impl Transaction {
    pub(super) fn append(&mut self, path: &[usize], fragment: &str) {
        self.edits
            .entry(path.to_vec())
            .or_default()
            .2
            .push_str(fragment);
    }
    pub(super) fn change(
        &mut self,
        path: &[usize],
        remove: Vec<usize>,
        before: Option<usize>,
        fragment: String,
    ) -> Result<(), String> {
        if self
            .edits
            .insert(path.to_vec(), (remove, before, fragment))
            .is_some()
        {
            return Err("Multiple writes to the same editor element".into());
        }
        Ok(())
    }
    /// The transitional host mutates its existing tree to retain node identity.
    /// Skip reparsing unchanged XML between compiler passes on large maps.
    pub(super) fn stage(self, xml: &mut String) -> Result<Vec<Patch>, String> {
        if self.edits.is_empty() {
            return Ok(vec![]);
        }
        *xml = self.clone().apply(xml)?;
        Ok(self.patches())
    }

    pub fn patches(self) -> Vec<Patch> {
        self.edits
            .into_iter()
            .map(|(path, (drop, before, xml))| (path, drop, before, xml))
            .collect()
    }
    /// Native builds splice only the affected child ranges. Author comments,
    /// whitespace, unknown tags and attributes outside those ranges survive.
    pub fn apply(self, source: &str) -> Result<String, String> {
        if self.edits.is_empty() {
            return Ok(source.into());
        }
        let doc = Document::parse(source).map_err(|e| e.to_string())?;
        let root = doc.root_element();
        let top: Vec<_> = children(root).collect();
        let mut scopes = BTreeMap::new();
        let mut changes = Vec::new();
        for (path, (remove, before, fragment)) in self.edits {
            let parent = match path.as_slice() {
                [] => root,
                [i] => *top.get(*i).ok_or("Missing editor node")?,
                [lib, i] => {
                    let scope = *top.get(*lib).ok_or("Missing library")?;
                    let entries = scopes
                        .entry(*lib)
                        .or_insert_with(|| children(scope).collect::<Vec<_>>());
                    *entries.get(*i).ok_or("Missing library node")?
                }
                _ => return Err("Invalid editor path".into()),
            };
            let items: Vec<_> = children(parent).collect();
            for i in remove {
                changes.push((
                    items.get(i).ok_or("Missing editor child")?.range(),
                    String::new(),
                ));
            }
            let range = parent.range();
            if let Some(i) = before {
                let pos = items.get(i).ok_or("Missing insertion point")?.range().start;
                changes.push((pos..pos, fragment));
            } else if source[range.clone()].ends_with("/>") {
                changes.push((
                    range.end - 2..range.end,
                    format!(">{fragment}</{}>", parent.tag_name().name()),
                ));
            } else {
                let pos = range.start
                    + source[range]
                        .rfind("</")
                        .ok_or("Missing editor closing tag")?;
                changes.push((pos..pos, fragment));
            }
        }
        splice(source, changes)
    }
}

pub(super) type Edits = Vec<(std::ops::Range<usize>, String)>;

pub(super) fn splice(source: &str, mut changes: Edits) -> Result<String, String> {
    changes.sort_by_key(|(r, _)| (r.start, r.end));
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    for (range, content) in changes {
        if range.start < cursor {
            return Err("Overlapping editor changes".into());
        }
        output.push_str(&source[cursor..range.start]);
        output.push_str(&content);
        cursor = range.end;
    }
    output.push_str(&source[cursor..]);
    Document::parse(&output).map_err(|e| e.to_string())?;
    Ok(output)
}
