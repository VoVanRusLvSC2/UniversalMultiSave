//! Proof for a record-backed window whose entire child roster is published
//! in one straight-line segment of a lowered function. A recipe by itself
//! is insufficient: lowering can move a child beyond a Wait or a branch.
use super::{published_members, Candidate, Graph, Origin};
use crate::{calls::Syntax, observers::TARGETS, Kind};
use std::collections::{HashMap, HashSet};

pub mod forms;
pub mod indexed;
pub mod stages;

impl Graph {
    /// A concrete worker family, regardless of how its member list was
    /// proved, has exactly one retirement path and journal publication.
    fn attach_worker(
        &mut self,
        parent: &str,
        worker: &str,
        children: Vec<String>,
        keys: &crate::transfer::Routes,
        guards: Vec<String>,
        out: &mut super::Output,
    ) -> Option<()> {
        let slot = *self.pending.get(parent)?;
        if self.private.contains(parent)
            || self.reserved.contains(parent)
            || self.surfaces.contains(parent)
            || !self.builders.contains(parent)
            || children.is_empty()
            || children.len() != guards.len()
        {
            return None;
        }
        let removed = crate::transfer::dialogs::retirement(
            vec![(parent.into(), children.clone())],
            &children.iter().cloned().collect(),
            &self.imports,
            keys,
            false,
        );
        if !removed.owners.contains(parent) {
            return None;
        }
        out.code.extend(removed.code);
        out.notes.extend(removed.notes);
        self.surface(parent, out);
        self.private.insert(parent.into());
        for template in [galaxy!("ConditionalChild50"), galaxy!("ConditionalRaw57")] {
            if !out.code.iter().any(|s| s == template) {
                out.code.push(template.into());
            }
        }
        for guard in guards {
            out.checks
                .push(format!("    if (!{guard}) {{ return false; }}"));
        }
        out.notes.push(format!(
            "RetainedWindow50\tDialog\t{parent}\t{worker}\t1\t{}",
            children.join(",")
        ));
        out.edits.push((
            slot,
            format!("Partial\tDialog\t{parent}\tRetained dialog. Generation history pending."),
        ));
        Some(())
    }
}

pub struct Index<'s> {
    tree: Syntax<'s>,
    words: Vec<&'s str>,
    uses: HashMap<&'s str, Vec<usize>>,
    functions: Vec<(usize, usize, &'s str)>,
}

fn normalized<'s>(tree: &Syntax<'s>) -> Vec<&'s str> {
    tree.items
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if tree.items.get(i + 1).is_some_and(|p| p.text == "(") {
                if let Some(name) = t.text.strip_prefix("UMSX_").filter(|n| TARGETS.contains(n)) {
                    return name;
                }
            }
            t.text
        })
        .collect()
}

// Resume workers restore all locals on entry. Only the fresh event arm of
// the generated dispatch can compare a choice; resumed arms branch by PC.
fn frame_read(rhs: &[&str]) -> bool {
    let [cell, "[", "uwSlot", "]", ";", ..] = rhs else {
        return false;
    };
    ["uwDataint", "uwDatacontrol"].iter().any(|prefix| {
        cell.strip_prefix(prefix)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    })
}

fn stable(name: &str) -> bool {
    matches!(
        name,
        "Color" | "ColorWithAlpha" | "StringToText" | "StringExternal" | "PlayerGroupAll"
    )
}

// Generated colour channels often use integer literals such as 149*100/255.
fn literal_ratio(tree: &Syntax<'_>, offset: usize) -> bool {
    let i = tree.items.partition_point(|t| t.start < offset);
    i > 0
        && tree.items[i - 1].kind == Kind::Number
        && tree
            .items
            .get(i + 1)
            .is_some_and(|t| t.kind == Kind::Number && t.text.parse::<u32>().is_ok_and(|n| n != 0))
}

// Position temporaries are safe only if local in both functions and assigned
// a signed literal in the uninterrupted segment. Keep the actual assignments
// in the byte-for-byte comparison, including changes between two children.
fn local_int(prefix: &[&str], name: &str) -> bool {
    prefix.windows(3).enumerate().any(|(i, part)| {
        part == ["int", name, ";"]
            && (i == 0 || prefix[i - 1] == ";")
            && !prefix[..i].iter().any(|v| matches!(*v, "{" | "}"))
    })
}

// Unlike evaluating a constructor twice, comparing the original tokens
// preserves localized literals, argument order and the actual parent.
fn valid_recipe(
    tree: &Syntax<'_>,
    words: &[&str],
    parent: &str,
    members: &[String],
    graph: &Graph,
    source_prefix: Option<&[&str]>,
) -> Option<usize> {
    let start = words.iter().position(|&w| w == "DialogCreate")?;

    let mut current = None;
    let mut anonymous_allowed = false;
    let mut locals = HashSet::new();
    let mut claimed = 0;
    let mut parent_claim = false;
    let mut pos = start;
    let mut calls = tree.calls("").filter(|c| c.index >= start).peekable();
    while pos < words.len() {
        let end = pos + words[pos..].iter().position(|&w| w == ";")?;
        let statement = &words[pos..end];
        if let [name, "=", value @ ..] = statement {
            if !matches!(
                value,
                ["DialogLastCreated" | "DialogControlLastCreated", "(", ")"]
            ) {
                let prefix = source_prefix?;
                let literal = match value {
                    ["-", n] | [n] => n,
                    _ => return None,
                };
                if literal.parse::<u32>().is_err()
                    || !local_int(prefix, name)
                    || !local_int(&words[..start], name)
                    || graph.imports.contains(*name)
                {
                    return None;
                }
                locals.insert(*name);
                pos = end + 1;
                continue;
            }
        }
        let op = calls.next()?;
        let name = words[op.index];
        if graph.imports.contains(name) || op.after != end {
            return None;
        }
        if op.index != pos {
            let (eq, id) = statement.split_at_checked(op.index - pos)?;
            let (&"=", field) = eq.split_last()? else {
                return None;
            };
            if id != [name, "(", ")"] {
                return None;
            }
            if name == "DialogLastCreated" && !parent_claim && field.concat() == parent {
                parent_claim = true;
            } else if name == "DialogControlLastCreated"
                && current == Some(claimed)
                && members.get(claimed)? == &field.concat()
            {
                claimed += 1;
            } else {
                return None;
            }
        } else {
            let first = op.spans.first()?;
            let a = tree.items[op.index + 2..op.after - 1]
                .iter()
                .take_while(|t| t.start < first.1)
                .map(|t| t.text)
                .collect::<String>();
            let owner = parent_claim && (a == parent || a == "DialogLastCreated()");
            let child = current.is_some_and(|id| {
                a == "DialogControlLastCreated()" || (id < claimed && members.get(id) == Some(&a))
            });
            match name {
                "DialogCreate" if pos == start && op.spans.len() == 6 => {}
                "libNtve_gf_CreateDialogItemLabel"
                | "libNtve_gf_CreateDialogItemButton"
                | "libNtve_gf_CreateDialogItemCheckBox"
                | "libNtve_gf_CreateDialogItemImage"
                    if owner && (current != Some(claimed) || anonymous_allowed) =>
                {
                    // A decorative label or image may have no field. It must
                    // lose the implicit cursor to another constructor inside
                    // this same segment. Buttons and checkboxes always bind.
                    anonymous_allowed = source_prefix.is_some()
                        && matches!(
                            name,
                            "libNtve_gf_CreateDialogItemLabel" | "libNtve_gf_CreateDialogItemImage"
                        );
                    current = Some(claimed);
                }
                "DialogSetVisible" | "DialogSetImageVisible" | "DialogSetFullscreen" if owner => {}
                "UMSX_Fade"
                | "DialogControlSetFullDialog"
                | "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImageType"
                | "libNtve_gf_SetDialogItemStyle"
                    if child => {}
                _ => return None,
            }
            // Only symbolic SDK constants and pure literal constructors may
            // influence the reconstruction. A global or helper can have changed.
            for token in &tree.items[pos + 2..end - 1] {
                if name != "DialogCreate" && token.start < first.1 {
                    continue;
                }
                let v = token.text;
                if graph.imports.contains(v)
                    || match token.kind {
                        Kind::Name => {
                            !(matches!(v, "true" | "false")
                                || stable(v)
                                || locals.contains(v)
                                || v.starts_with("c_anchor")
                                || v.starts_with("c_trigger"))
                        }
                        Kind::Operator => {
                            !matches!(v, "," | "(" | ")" | "-")
                                && !(source_prefix.is_some()
                                    && matches!(v, "*" | "/")
                                    && literal_ratio(tree, token.start))
                        }
                        _ => false,
                    }
                {
                    return None;
                }
            }
        }
        while let Some(c) = calls.next_if(|c| c.index < end) {
            let f = words[c.index];
            if graph.imports.contains(f)
                || !(stable(f) || matches!(f, "DialogLastCreated" | "DialogControlLastCreated"))
            {
                return None;
            }
        }
        pos = end + 1;
    }
    (parent_claim && current != Some(claimed) && claimed == members.len()).then_some(start)
}

impl<'s> Index<'s> {
    pub fn parse(source: &'s str) -> Result<Self, String> {
        let tree = Syntax::parse(source)?;
        let words = normalized(&tree);
        let mut uses = HashMap::<_, Vec<_>>::new();
        for (i, t) in tree.items.iter().enumerate() {
            if t.kind == Kind::Name {
                uses.entry(t.text).or_default().push(i);
            }
        }
        let functions = tree
            .calls("")
            .filter(|c| {
                words.get(c.after) == Some(&"{")
                    && c.index > 0
                    && matches!(words[c.index - 1], "bool" | "void" | "int")
            })
            .map(|c| (c.after, tree.closes[c.after], c.name))
            .collect();
        Ok(Self {
            tree,
            words,
            uses,
            functions,
        })
    }

    fn owner(&self, pos: usize) -> Option<(usize, usize, &'s str)> {
        let f = *self.functions.get(
            self.functions
                .partition_point(|f| f.0 < pos)
                .checked_sub(1)?,
        )?;
        (pos < f.1).then_some(f)
    }

    fn references(&self, path: &str) -> Option<Vec<(usize, usize)>> {
        let mut positions = vec![];
        let mut parts = path.split('.');
        let root = parts.next()?;
        let members = parts.collect::<Vec<_>>();
        let mut decl = 0;
        for &i in self.uses.get(root)? {
            if i == 0 || self.words[i - 1] == "." {
                return None;
            }
            let mut j = i + 1;
            let mut hit = true;
            for &part in &members {
                if self.words.get(j) != Some(&".") {
                    // A whole-record copy could hide an unobserved alias or
                    // overwrite the family, even if the leaf has one writer.
                    if j == i + 1
                        && self.owner(i).is_none()
                        && self.words.get(j) == Some(&";")
                        && self.tree.items[i - 1].kind == Kind::Name
                    {
                        decl += 1;
                        hit = false;
                        break;
                    }
                    return None;
                }
                if self.words.get(j + 1) != Some(&part) {
                    hit = false;
                    break;
                }
                j += 2;
            }
            if hit {
                positions.push((i, j));
            }
        }
        (members.is_empty() || decl == 1).then_some(positions)
    }

    fn event_read(&self, before: usize) -> bool {
        let w = &self.words;
        if !matches!(w[before - 1], "==" | "!=") {
            return false;
        }
        let left = &w[..before - 1];
        if left.ends_with(&["EventDialogControl", "(", ")"])
            || left.ends_with(&["uwEventDialogControl"])
        {
            return true;
        }
        let Some(&temp) = left.last() else {
            return false;
        };
        let Some((lo, hi, _)) = self.owner(before) else {
            return false;
        };
        let guarded = left.ends_with(&["uwPc", "==", "0", "&&", "(", temp]);
        let mut writes = (lo..hi).filter(|&i| w[i] == temp && w[i + 1] == "=");
        let Some(mut i) = writes.next() else {
            return false;
        };
        if guarded && frame_read(&w[i + 2..]) {
            let Some(fresh) = writes.next() else {
                return false;
            };
            i = fresh;
        }
        if i >= before || writes.next().is_some() {
            return false;
        }
        let rhs = &w[i + 2..];
        if rhs.starts_with(&["uwEventDialogControl", ";"])
            || rhs.starts_with(&["EventDialogControl", "(", ")", ";"])
        {
            return true;
        }
        let [base, ".", member, ";", ..] = rhs else {
            return false;
        };
        let Some(sites) = self.references(&format!("{base}.{member}")) else {
            return false;
        };
        let mut events = 0;
        for (p, end) in sites {
            if p == i + 2 {
                continue;
            }
            if w[end..].starts_with(&["=", "EventDialogControl", "(", ")", ";"]) {
                events += 1;
            } else if !w[end..].starts_with(&["=", "c_invalidDialogControlId", ";"]) {
                return false;
            }
        }
        events == 1
    }

    fn owned(&self, path: &str, parent: &str, seg: std::ops::Range<usize>, graph: &Graph) -> bool {
        let w = &self.words;
        let window = path == parent;
        let sentinel = if window {
            "c_invalidDialogId"
        } else {
            "c_invalidDialogControlId"
        };
        let mut clears = 0;
        let mut claims = 0;
        let Some(refs) = self.references(path) else {
            return false;
        };
        for (i, end) in refs {
            if seg.contains(&i) {
                if w[end] == "=" {
                    claims += 1;
                }
                continue;
            }
            if w[end..].starts_with(&["=", sentinel, ";"])
                && (self.owner(i).is_some_and(|(_, _, f)| f == "InitGlobals")
                    || (!window && w[i - 1] == "int" && self.owner(i).is_none()))
            {
                clears += 1;
                continue;
            }
            if !window && self.event_read(i) {
                continue;
            }
            if !window
                && graph
                    .scroll
                    .get(path)
                    .is_some_and(|(owner, _)| owner == parent)
                && i >= 2
                && w[i - 1] == "="
                && w[end] == ";"
                && graph
                    .scroll_locals
                    .get(path)
                    .is_some_and(|local| local == w[i - 2])
            {
                continue;
            }
            if i < 2
                || w[i - 1] != "("
                || !matches!(w[end], "," | ")")
                || graph.imports.contains(w[i - 2])
            {
                return false;
            }
            match w[i - 2] {
                "DialogSetVisible"
                | "DialogSetImageVisible"
                | "DialogIsVisible"
                | "UMSL47_HideDialog"
                | "DialogGetOffsetX"
                | "DialogGetOffsetY"
                | "DialogGetTransparency"
                    if window => {}
                "UMSX_Fade" | "DialogControlSetEnabled" | "libNtve_gf_SetDialogItemText"
                    if !window => {}
                _ => return false,
            }
        }
        clears == 1 && claims == 1
    }

    /// A frame split, unclaimed anonymous child or an escaping implicit ID
    /// makes this constructor unsuitable for atomic replay.
    pub fn candidate(&self, parent: &str, recipe: &str, graph: &Graph) -> Option<Candidate> {
        if !parent.contains('.')
            || parent.contains('[')
            || graph.imports.contains(parent.split('.').next()?)
        {
            return None;
        }
        let tree = Syntax::parse(recipe).ok()?;
        let words = normalized(&tree);
        let members = published_members(&words)?;
        if members.is_empty()
            || members.iter().collect::<HashSet<_>>().len() != members.len()
            || members
                .iter()
                .any(|id| graph.children.get(id).is_none_or(|p| p != parent))
        {
            return None;
        }

        let w = &self.words;
        let mut sites = self
            .references(parent)?
            .into_iter()
            .filter(|&(_, end)| w[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"]));
        let (publication, _) = sites.next()?;
        if sites.next().is_some() {
            return None;
        }
        let (lo, hi, callback) = self.owner(publication)?;
        let from = lo
            + w[lo..publication]
                .iter()
                .rposition(|&s| s == "DialogCreate")?;
        if !matches!(w[from - 1], "{" | "}" | ";") {
            return None;
        }
        let start = valid_recipe(
            &tree,
            &words,
            parent,
            &members,
            graph,
            Some(&w[lo + 1..from]),
        )?;
        let mut at = from;
        let mut new_control = false;
        for &token in &words[start..] {
            // A fade on the previous cursor before the first child is unrelated
            // to this constructor. Its own journal restores the visual state.
            if !new_control && w[at] != token && w[at] == "UMSX_Fade" {
                let args = &w[at..];
                if !args.starts_with(&[
                    "UMSX_Fade",
                    "(",
                    "DialogControlLastCreated",
                    "(",
                    ")",
                    ",",
                    "PlayerGroupAll",
                    "(",
                    ")",
                    ",",
                ]) || args.get(11) != Some(&",")
                    || args.get(13..15) != Some(&[")", ";"][..])
                    || [10, 12]
                        .iter()
                        .any(|idx| self.tree.items[at + idx].kind != Kind::Number)
                    || graph.imports.contains("UMSX_Fade")
                {
                    return None;
                }
                at += 15;
            }
            if at >= hi || w.get(at) != Some(&token) {
                return None;
            }
            new_control |= token.starts_with("libNtve_gf_CreateDialogItem");
            at += 1;
        }
        let mut dialog = true;
        let mut control = true;
        for i in at..hi {
            if w[i] == "DialogCreate" {
                dialog = false;
            }
            if w[i].starts_with("libNtve_gf_CreateDialogItem")
                || matches!(w[i], "DialogControlCreate" | "DialogControlHookupStandard")
            {
                control = false;
            }
            if !control && !dialog {
                break;
            }
            if w[i] == "DialogLastCreated"
                && dialog
                && !(w[i - 1] == "("
                    && matches!(
                        w[i - 2],
                        "DialogSetVisible" | "DialogGetOffsetX" | "DialogGetOffsetY"
                    ))
            {
                return None;
            }
            if w[i] == "DialogControlLastCreated"
                && control
                && !(w[i - 1] == "("
                    && matches!(w[i - 2], "UMSX_Fade" | "libNtve_gf_SetDialogItemStyle"))
            {
                return None;
            }
        }
        if !self.owned(parent, parent, from..at, graph)
            || members
                .iter()
                .any(|m| !self.owned(m, parent, from..at, graph))
        {
            return None;
        }
        Some(Candidate {
            callback: callback.into(),
            members,
            origin: Origin::Retained {
                count: 1,
                presence: false,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RECIPE: &str = r#"DialogCreate(32,32,c_anchorTop,0,0,true);
        panel.win=DialogLastCreated();
        libNtve_gf_CreateDialogItemButton(panel.win,10,20,c_anchorTop,0,0,StringToText(""),StringExternal("caption"),"");
        panel.buy=DialogControlLastCreated();"#;

    fn accepts(init: &str, body: &str, recipe: &str) -> bool {
        let source=format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.buy=c_invalidDialogControlId; {init}}} bool Build(){{ {body} return true; }}");
        let index = Index::parse(&source).unwrap();
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.buy".into(), "panel.win".into());
        index.candidate("panel.win", recipe, &graph).is_some()
    }

    #[test]
    fn static_decoration_and_literal_offsets_preserve_publication_order() {
        let recipe = format!("int x; {}", RECIPE.replace(
            "libNtve_gf_CreateDialogItemButton(panel.win,10,20,c_anchorTop,0,0",
            r#"libNtve_gf_CreateDialogItemLabel(panel.win,30,10,c_anchorTop,0,0,StringExternal("a"),Color(149*100/255,0,0),false,2.0);
            libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"style",PlayerGroupAll());
            x=-20;
            libNtve_gf_CreateDialogItemButton(panel.win,10,20,c_anchorTop,x,0"#));
        assert!(accepts("", &recipe, &recipe));
        for change in [
            recipe.replace("int x;", ""),
            recipe.replace("x=-20;", "x=amount;"),
            recipe.replace("x=-20;", "x=Other();"),
            recipe.replace("x=-20;", "x=-20; Alias(DialogControlLastCreated());"),
            recipe.replace("ItemLabel", "ItemCheckBox"),
            recipe.replace("/255", "/0"),
            recipe.replace("panel.win,30", "peer.win,30"),
        ] {
            assert!(!accepts("", &change, &change), "{change}");
        }
        assert!(!accepts("", &recipe.replace("int x;", ""), &recipe));
        assert!(!accepts("", &recipe.replace("x=-20;", "x=-19;"), &recipe));
    }

    #[test]
    fn event_alias_must_come_from_the_fresh_arm() {
        let body=format!("{RECIPE} int choice; choice=uwDatacontrol2[uwSlot]; choice=uwEventDialogControl; if(uwPc==0 && (choice==panel.buy)) {{ Buy(); }}");
        assert!(accepts("", &body, RECIPE));
        for change in [
            body.replace("uwPc==0", "uwPc==1"),
            body.replace("uwEventDialogControl", "peer"),
            body.replace("uwDatacontrol2", "arbitrary"),
            body.replace("if(", "choice=0; if("),
        ] {
            assert!(!accepts("", &change, RECIPE));
        }
    }

    #[test]
    fn exact_record_owner_and_order_survive_linking() {
        let observed = RECIPE.replace("libNtve_", "UMSX_libNtve_");
        assert!(accepts("", &observed, RECIPE));
        for change in [
            "panel=copy;",
            "Read(panel);",
            "After(panel.win);",
            "panel.buy=0;",
            "Alias(panel.buy);",
            "x=DialogLastCreated();",
            "Sink(DialogControlLastCreated());",
        ] {
            assert!(
                !accepts("", &(RECIPE.to_owned() + change), RECIPE),
                "{change}"
            );
        }
        for change in ["Wait(1.0, c_timeGame);", "if (x) ", "PanelHook();"] {
            let code = RECIPE.replace("panel.buy=", &format!("{change} panel.buy="));
            assert!(!accepts("", &code, RECIPE));
        }
        let dynamic = RECIPE.replace("10,20", "price,20");
        assert!(!accepts("", &dynamic, &dynamic));
        let peer = RECIPE.replace("Button(panel.win", "Button(other.win");
        assert!(!accepts("", &peer, &peer));
    }
}
