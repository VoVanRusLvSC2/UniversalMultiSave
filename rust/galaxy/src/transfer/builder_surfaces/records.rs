//! Proof for a record-backed window whose entire child roster is published
//! in one straight-line segment of a lowered function. A recipe by itself
//! is insufficient: lowering can move a child beyond a Wait or a branch.
use super::{published_members, Candidate, Graph, Origin};
use crate::{calls::Syntax, observers::TARGETS, Kind};
use std::collections::{HashMap, HashSet};

pub mod captions;
pub mod forms;
pub mod indexed;
pub mod lists;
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
                if let Some((name, _)) = crate::transfer::art_order::constructor_call(t.text, true)
                {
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
    cleared_pair: bool,
) -> Option<usize> {
    let start = words.iter().position(|&w| w == "DialogCreate")?;

    let mut current = None;
    let mut anonymous_allowed = false;
    let mut image = false;
    let mut list = false;
    let mut anonymous_fade = false;
    let mut edit_setup: &[&str] = &[];
    let mut locals = HashSet::new();
    let mut claimed = 0;
    let mut parent_claim = false;
    let mut pos = start;
    let mut calls = tree.calls("").filter(|c| c.index >= start).peekable();
    while pos < words.len() {
        let end = pos + words[pos..].iter().position(|&w| w == ";")?;
        let statement = &words[pos..end];
        let edit_setter = !edit_setup.is_empty();
        if let Some((required, rest)) = edit_setup.split_first() {
            if statement.first() != Some(required)
                || !statement.get(1..)?.starts_with(&[
                    "(",
                    "DialogControlLastCreated",
                    "(",
                    ")",
                    ",",
                ])
            {
                return None;
            }
            match *required {
                "libNtve_gf_SetDialogItemEditorValue" | "libNtve_gf_SetDialogItemImage"
                    if tree.items[pos + 6].kind == Kind::String
                        && statement.get(7..)? == [",", "PlayerGroupAll", "(", ")", ")"] => {}
                "DialogControlSetSize" | "DialogControlSetPosition"
                    if statement
                        .get(6..)?
                        .starts_with(&["PlayerGroupAll", "(", ")", ","]) => {}
                _ => return None,
            }
            edit_setup = rest;
        }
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
        let mut active_group = false;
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
            if name == "DialogLastCreated"
                && !parent_claim
                && field.concat() == parent
                && current != Some(claimed)
                && edit_setup.is_empty()
            {
                parent_claim = true;
            } else if name == "DialogControlLastCreated"
                && !anonymous_fade
                && edit_setup.is_empty()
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
            // Before the field is bound, the uninterrupted constructor
            // still owns the cursor. Stock image creation changes the
            // control cursor alone. The first such owner read must carry
            // the handoff so all previous child IDs are still intact.
            let early_image = source_prefix.is_some()
                && !parent_claim
                && !parent.contains('.')
                && a == "DialogLastCreated()"
                && name == "libNtve_gf_CreateDialogItemImage"
                && op.spans.len() == 12
                && current != Some(claimed);
            let before_binding = source_prefix.is_some()
                && !parent_claim
                && current.is_none()
                && a == "DialogLastCreated()";
            let child = current.is_some_and(|id| {
                a == "DialogControlLastCreated()" || (id < claimed && members.get(id) == Some(&a))
            });
            // Only seat-scoped setters may refer to active players. The
            // parent replays visibility and each sampled child verifies its
            // saved color against the mapped seat after replay.
            let sampled = child && graph.active_images.contains(&a);
            // A constant, instantaneous fade on a decorative image is
            // reproduced by the factory for the current active seats. The
            // next constructor must consume the cursor without publishing
            // that image as a field.
            let backdrop = cleared_pair
                && child
                && image
                && current == Some(claimed)
                && anonymous_allowed
                && name == "UMSX_Fade"
                && matches!(statement, ["UMSX_Fade", "(", "DialogControlLastCreated",
                    "(", ")", ",", "PlayerGroupActive", "(", ")", ",", "0" | "0.0", ",", value, ")"]
                    if value.parse::<f64>().is_ok_and(|v| (0.0..=100.0).contains(&v)));
            anonymous_fade |= backdrop;
            active_group = source_prefix.is_some()
                && (backdrop
                    || owner
                        && name == "DialogSetVisible"
                        && (members.iter().any(|m| graph.active_images.contains(m))
                            || cleared_pair
                                && statement.ends_with(&[
                                    "PlayerGroupActive",
                                    "(",
                                    ")",
                                    ",",
                                    "false",
                                    ")",
                                ]))
                    || sampled
                        && matches!(
                            name,
                            "libNtve_gf_SetDialogItemDesaturated"
                                | "libNtve_gf_SetDialogItemDesaturationColor"
                        ));
            match name {
                "DialogCreate" if pos == start && op.spans.len() == 6 => {}
                "DialogControlCreate"
                    if owner
                        && current.is_none()
                        && members.len() == 1
                        && source_prefix.is_some()
                        && op.spans.len() == 2
                        && graph.direct_lists.get(&members[0]).is_some_and(|plan| {
                            statement.ends_with(&[",", plan.kind.as_str(), ")"])
                        }) =>
                {
                    current = Some(0);
                    list = true;
                    edit_setup = &["DialogControlSetPosition", "DialogControlSetSize"];
                }
                "DialogControlCreate"
                    if owner
                        && source_prefix.is_some()
                        && current != Some(claimed)
                        && statement.ends_with(&[",", "c_triggerControlTypeImage", ")"])
                        && op.spans.len() == 2 =>
                {
                    current = Some(claimed);
                    image = true;
                    anonymous_allowed = false;
                    anonymous_fade = false;
                    edit_setup = &[
                        "DialogControlSetSize",
                        "libNtve_gf_SetDialogItemImage",
                        "DialogControlSetPosition",
                    ];
                }
                "DialogControlCreate"
                    if owner
                        && source_prefix.is_some()
                        && (current != Some(claimed) || anonymous_allowed)
                        && statement.ends_with(&[",", "c_triggerControlTypeEditBox", ")"])
                        && graph.direct_edits.contains(members.get(claimed)?)
                        && op.spans.len() == 2 =>
                {
                    current = Some(claimed);
                    image = false;
                    anonymous_allowed = false;
                    anonymous_fade = false;
                    edit_setup = &[
                        "libNtve_gf_SetDialogItemEditorValue",
                        "DialogControlSetSize",
                        "DialogControlSetPosition",
                    ];
                }
                "libNtve_gf_SetDialogItemEditorValue"
                | "libNtve_gf_SetDialogItemImage"
                | "DialogControlSetSize"
                | "DialogControlSetPosition"
                    if edit_setter
                        && child
                        && current == Some(claimed)
                        && !anonymous_allowed
                        && (image
                            || list
                            || graph.direct_edits.contains(members.get(claimed)?))
                        && op.spans.len()
                            == match name {
                                "DialogControlSetSize" => 4,
                                "DialogControlSetPosition" => 5,
                                _ => 3,
                            } => {}
                "libNtve_gf_CreateDialogItemLabel"
                | "libNtve_gf_CreateDialogItemButton"
                | "libNtve_gf_CreateDialogItemCheckBox"
                | "libNtve_gf_CreateDialogItemImage"
                    if early_image || owner && (current != Some(claimed) || anonymous_allowed) =>
                {
                    // A decorative label or image may have no field. It must
                    // lose the implicit cursor to another constructor inside
                    // this same segment. Buttons and checkboxes always bind.
                    anonymous_allowed = !early_image
                        && source_prefix.is_some()
                        && matches!(
                            name,
                            "libNtve_gf_CreateDialogItemLabel" | "libNtve_gf_CreateDialogItemImage"
                        );
                    current = Some(claimed);
                    image = name == "libNtve_gf_CreateDialogItemImage";
                    anonymous_fade = false;
                }
                "DialogSetVisible" | "DialogSetImageVisible" | "DialogSetFullscreen" if owner => {}
                "DialogSetImageVisible" | "DialogSetRenderPriority" | "DialogSetFullscreen"
                    if before_binding && op.spans.len() == 2 => {}
                "DialogSetVisible"
                    if before_binding
                        && matches!(
                            statement,
                            [
                                "DialogSetVisible",
                                "(",
                                "DialogLastCreated",
                                "(",
                                ")",
                                ",",
                                "PlayerGroupAll",
                                "(",
                                ")",
                                ",",
                                "true" | "false",
                                ")"
                            ]
                        ) => {}
                "libNtve_gf_SetDialogItemRenderPriority"
                    if child
                        && current.is_some_and(|id| id < claimed)
                        && op.spans.len() == 3
                        && source_prefix.is_some() => {}
                "libNtve_gf_SetDialogItemDesaturated"
                | "libNtve_gf_SetDialogItemDesaturationColor"
                    if sampled && active_group => {}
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
                                || active_group && v == "PlayerGroupActive"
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
                || !(stable(f)
                    || matches!(f, "DialogLastCreated" | "DialogControlLastCreated")
                    || active_group && f == "PlayerGroupActive" && c.spans.is_empty())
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

    // Match the definition at its indexed body, including the signature.
    // A reference to a similarly named map helper proves nothing about
    // retention and must not turn a destroy into a harmless visibility edit.
    fn definition(&self, name: &str, template: &str) -> bool {
        let mut defs = self.functions.iter().filter(|f| f.2 == name);
        let Some(&(_, close, _)) = defs.next() else {
            return false;
        };
        let Ok(tree) = Syntax::parse(template) else {
            return false;
        };
        defs.next().is_none() && self.words[..=close].ends_with(&normalized(&tree))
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
        self.owned_with_resets(path, parent, &[seg], graph, &[])
    }

    // A round reset can retire several windows together. Accept only the
    // uninterrupted sequence of hides followed by a complete pair of
    // sentinel writes. A yield, an alias, or a partial clear stays unknown.
    fn retired_pair(&self, parent: &str, members: &[String], graph: &Graph) -> Vec<usize> {
        let [child] = members else { return vec![] };
        if let Some(clear) = graph
            .retiring_captions
            .get(parent)
            .filter(|r| r.child == *child)
        {
            return match clear.mode {
                captions::Mode::Clear { token, .. } => vec![token],
                captions::Mode::Clock { .. } => vec![],
            };
        }
        let w = &self.words;
        if !parent.contains('.')
            || !child.contains('.')
            || [
                "UMSL47_HideDialog",
                "c_invalidDialogId",
                "c_invalidDialogControlId",
            ]
            .iter()
            .any(|s| graph.imports.contains(*s))
        {
            return vec![];
        }
        let mut resets = Vec::new();
        for &i in self.uses.get("UMSL47_HideDialog").into_iter().flatten() {
            if i == 0 || !matches!(w[i - 1], "{" | ";" | "}") || self.owner(i).is_none() {
                continue;
            }
            let mut j = i;
            while let Some(["UMSL47_HideDialog", "(", _, ".", _, ")", ";", ..]) = w.get(j..) {
                if j == i && w[j + 2..j + 5].concat() != parent {
                    break;
                }
                j += 7;
            }
            if j > i
                && matches!(
                    w.get(j..),
                    Some([
                        _,
                        ".",
                        _,
                        "=",
                        "c_invalidDialogControlId",
                        ";",
                        _,
                        ".",
                        _,
                        "=",
                        "c_invalidDialogId",
                        ";",
                        ..
                    ])
                )
                && w[j..j + 3].concat() == *child
                && w[j + 6..j + 9].concat() == parent
            {
                resets.extend([j, j + 6]);
            }
        }
        resets
    }

    // A freshly created sibling may borrow the root as its layout anchor.
    // This reads the root without publishing another handle to it. Only
    // the root is certified here. The sibling still needs its own proof.
    fn anchor_read(&self, i: usize, end: usize, start: usize, graph: &Graph) -> bool {
        let w = &self.words;
        if end != i + 3 || i < start + 8 || self.owner(i) != self.owner(start) {
            return false;
        }
        let [.., ";", "DialogSetPositionRelative", "(", "DialogLastCreated", "(", ")", ",", anchor, ","] =
            &w[start..i]
        else {
            return false;
        };
        let [",", other, ",", rest @ ..] = &w[end..] else {
            return false;
        };
        let offset = |s: &[&str]| -> Option<usize> {
            let sign = usize::from(s.first() == Some(&"-"));
            s.get(sign)?.parse::<i32>().ok()?;
            Some(sign + 1)
        };
        let Some(x) = offset(rest) else { return false };
        let Some([",", rest @ ..]) = rest.get(x..) else {
            return false;
        };
        let Some(y) = offset(rest) else { return false };
        let Some(
            [")", ";", "DialogSetVisible", "(", "DialogLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", "false", ")", ";", root, ".", member, "=", "DialogLastCreated", "(", ")", ";", ..],
        ) = rest.get(y..)
        else {
            return false;
        };
        if *root != w[i]
            || *member == w[i + 2]
            || !anchor.starts_with("c_anchor")
            || !other.starts_with("c_anchor")
        {
            return false;
        }
        let before = &w[start..i - 8];
        let before = before
            .strip_suffix(&[
                "DialogSetImageVisible",
                "(",
                "DialogLastCreated",
                "(",
                ")",
                ",",
                "false",
                ")",
                ";",
            ])
            .unwrap_or(before);
        let [.., "DialogCreate", "(", width, ",", height, ",", point, ",", "0", ",", "0", ",", "true", ")", ";"] =
            before
        else {
            return false;
        };
        width.parse::<u32>().is_ok()
            && height.parse::<u32>().is_ok()
            && point.starts_with("c_anchor")
            && [
                "DialogSetPositionRelative",
                "DialogCreate",
                "DialogSetVisible",
                "DialogSetImageVisible",
                "DialogLastCreated",
                "PlayerGroupAll",
                anchor,
                other,
                point,
            ]
            .iter()
            .all(|n| !graph.imports.contains(*n) && !self.functions.iter().any(|f| f.2 == *n))
    }

    fn owned_with_resets(
        &self,
        path: &str,
        parent: &str,
        segments: &[std::ops::Range<usize>],
        graph: &Graph,
        resets: &[usize],
    ) -> bool {
        let w = &self.words;
        let window = path == parent;
        let sentinel = if window {
            "c_invalidDialogId"
        } else {
            "c_invalidDialogControlId"
        };
        let mut clears = 0;
        let mut claims = 0;
        let mut declarations = 0;
        let Some(refs) = self.references(path) else {
            return false;
        };
        for (i, end) in refs {
            if resets.contains(&i) && w[end..].starts_with(&["=", sentinel, ";"]) {
                continue;
            }
            if !path.contains('.') && w[i - 1] == "int" {
                if self.owner(i).is_some() {
                    return false;
                }
                declarations += 1;
                // Lifted scroll labels can be initialized at declaration.
                // Count both facts, and still reject any second clear.
                if w[end..].starts_with(&["=", sentinel, ";"]) {
                    clears += 1;
                } else if w[end] != ";" {
                    return false;
                }
                continue;
            }
            if segments.iter().any(|seg| seg.contains(&i)) {
                if w[end] == "=" {
                    claims += 1;
                }
                continue;
            }
            if w[end..].starts_with(&["=", sentinel, ";"])
                && self.owner(i).is_some_and(|(_, _, f)| f == "InitGlobals")
            {
                clears += 1;
                continue;
            }
            if !window && self.event_read(i) {
                continue;
            }
            if window
                && w[..i].ends_with(&[
                    "(",
                    "DialogControlGetDialog",
                    "(",
                    "EventDialogControl",
                    "(",
                    ")",
                    ")",
                    "==",
                ])
                && w[end] == ")"
                && ["DialogControlGetDialog", "EventDialogControl"]
                    .iter()
                    .all(|n| {
                        !graph.imports.contains(*n) && !self.functions.iter().any(|f| f.2 == *n)
                    })
            {
                continue;
            }
            if !window
                && graph.direct_edits.contains(path)
                && w[i - 1] == "("
                && w[end..].starts_with(&["==", "EventDialogControl", "(", ")", ")"])
                && !graph.imports.contains("EventDialogControl")
            {
                continue;
            }
            // A sentinel test observes presence, not the numerical handle.
            // Only admit the exact parenthesized comparison. A stored ID or
            // comparison with another widget still requires alias tracking.
            if window
                && w[i - 1] == "("
                && matches!(w[end], "==" | "!=")
                && w[end + 1..].starts_with(&[sentinel, ")"])
                && !graph.imports.contains(sentinel)
            {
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
            if window && segments.len() == 1 && self.anchor_read(i, end, segments[0].end, graph) {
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
                "UMSL47_HideDialogControl"
                | "libNtve_gf_SetDialogItemColor"
                | "libNtve_gf_SetDialogItemStyle"
                    if !window
                        && graph.retiring_captions.get(parent).is_some_and(|r| {
                            r.child == path
                                && match r.mode {
                                    captions::Mode::Clear { token, .. } => resets == [token],
                                    captions::Mode::Clock { .. } => resets.is_empty(),
                                }
                        }) => {}
                "DialogSetPosition" | "UMSX_DialogSetPosition"
                    if window
                        && graph
                            .retiring_captions
                            .get(parent)
                            .is_some_and(|r| r.clear_at().is_none()) => {}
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
                // Raw48 checks visibility on every mapped seat, including
                // instances retained before this handle was rebound.
                "DialogControlSetVisible"
                    if !window
                        && graph.projected_kinds.contains_key(path)
                        && !self
                            .functions
                            .iter()
                            .any(|f| f.2 == "DialogControlSetVisible") => {}
                // A named image can be rotated after either publication.
                // The observer records the angle separately for each seat.
                "libNtve_gf_SetDialogItemRotation"
                    if !window
                        && segments.len() == 2
                        && graph.positioned.contains(path)
                        && self.tree.items[i - 2].text
                            == "UMSX_libNtve_gf_SetDialogItemRotation" => {}
                "libNtve_gf_SetDialogItemImage"
                    if !window
                        && (segments.len() == 2 || graph.positioned.contains(path))
                        && self.tree.items[i - 2].text == "UMSX_libNtve_gf_SetDialogItemImage" => {}
                // Stock controls with a layout record read back the current
                // dimensions for every seat. A resize of all seats does not
                // require the active-seat projection.
                "DialogControlSetSize"
                    if !window
                        && graph.positioned.contains(path)
                        && w[end..].starts_with(&[",", "PlayerGroupAll", "(", ")", ","])
                        && !graph.imports.contains("PlayerGroupAll")
                        && !self.functions.iter().any(|(_, _, name)| {
                            matches!(*name, "PlayerGroupAll" | "DialogControlSetSize")
                        }) => {}
                "DialogControlSetPosition"
                    if !window
                        && graph.positioned.contains(path)
                        && self.tree.items[i - 2].text == "UMSX_DialogControlSetPosition" => {}
                "DialogControlSetSize" | "libNtve_gf_SetDialogItemDesaturationColor"
                    if !window && graph.active_images.contains(path) => {}
                // The observer pass can run after this proof. Reject
                // shadowed setters now and require the journal wrapper
                // in the final, packed script (journals::family).
                "libNtve_gf_SetDialogItemEditorValue"
                    if !window
                        && graph.direct_edits.contains(path)
                        && !self.functions.iter().any(|(_, _, name)| *name == w[i - 2]) => {}
                _ => return false,
            }
        }
        clears == 1 && claims == segments.len() && (path.contains('.') || declarations == 1)
    }

    /// A frame split, unclaimed anonymous child or an escaping implicit ID
    /// makes this constructor unsuitable for atomic replay.
    pub fn candidate(&self, parent: &str, recipe: &str, graph: &Graph) -> Option<Candidate> {
        let (site, duplicate) = self.family_candidate(parent, recipe, graph)?;
        duplicate.is_none().then_some(site)
    }

    /// Lowering can leave both an ordinary function and a resumable worker.
    /// Never assume either is dead. The caller must instrument both sites.
    pub fn family_candidate(
        &self,
        parent: &str,
        recipe: &str,
        graph: &Graph,
    ) -> Option<(Candidate, Option<(String, String)>)> {
        if parent.contains('[')
            || graph.imports.contains(parent.split('.').next()?)
            || self
                .words
                .iter()
                .any(|w| matches!(*w, "DialogDestroyAll" | "UMSX_DialogDestroyAll"))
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
        let parent_uses = self.references(parent)?;
        let mut sites = parent_uses
            .iter()
            .copied()
            .filter(|&(_, end)| w[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"]));
        let (publication, _) = sites.next()?;
        let second = sites.next();
        if second.is_some() && crate::transfer::art_order::early_owner(&words, parent).is_some() {
            return None;
        }
        if sites.next().is_some() {
            return None;
        }
        let (lo, hi, callback) = self.owner(publication)?;
        if !parent.contains('.')
            && ((!callback.starts_with("UMSW_Run") && second.is_none())
                || graph.imports.contains(callback)
                || members
                    .iter()
                    .any(|child| graph.projected_kinds.contains_key(child)))
        {
            return None;
        }
        let from = lo
            + w[lo..publication]
                .iter()
                .rposition(|&s| s == "DialogCreate")?;
        if !matches!(w[from - 1], "{" | "}" | ";") {
            return None;
        }
        let resets = self.retired_pair(parent, &members, graph);
        // A named caption write after the last publication belongs to
        // the seat journal. It does not use either creation cursor. Keep
        // comparing it in both copies, but end the creation fingerprint
        // at the last assignment, as the packed verifier does.
        let all_words = words.as_slice();
        if all_words.contains(&"UMSX_Fade")
            && (graph.imports.contains("DialogControlFadeTransparency")
                || self.functions.iter().any(|(_, _, name)| {
                    matches!(*name, "DialogControlFadeTransparency" | "UMSX_Fade")
                }))
        {
            return None;
        }
        let words = if second.is_some() {
            match all_words {
                [prefix @ .., "libNtve_gf_SetDialogItemText", "(", label, ",", "StringExternal", "(", text, ")", ",", "PlayerGroupActive", "(", ")", ")", ";"]
                    if members.iter().any(|id| id == label)
                        && text.starts_with('"')
                        && [
                            "StringExternal",
                            "PlayerGroupActive",
                            "libNtve_gf_SetDialogItemText",
                        ]
                        .iter()
                        .all(|n| !graph.imports.contains(*n)) =>
                {
                    prefix
                }
                _ => all_words,
            }
        } else {
            all_words
        };
        let start = valid_recipe(
            &tree,
            &words,
            parent,
            &members,
            graph,
            Some(&w[lo + 1..from]),
            !resets.is_empty(),
        )?;
        let mut at = from;
        let mut new_control = false;
        let mut skipped_draw = false;
        let mut clock = graph
            .retiring_captions
            .get(parent)
            .and_then(|r| match r.mode {
                captions::Mode::Clock { argument } => Some(argument),
                captions::Mode::Clear { .. } => None,
            });
        let mut expected = words[start..].iter();
        while let Some(&token) = expected.next() {
            // Only the recorded argument of this exact label may be
            // replaced with an empty seed. Compare every other token.
            if clock == Some(at) {
                if token != "StringToText" || !expected.as_slice().starts_with(&["(", "\"\"", ")"])
                {
                    return None;
                }
                expected.nth(2)?;
                at += 9;
                clock = None;
                continue;
            }
            if new_control && !skipped_draw && token == "libNtve_gf_CreateDialogItemLabel" {
                if let [dest, "=", "RandomInt", "(", low, ",", high, ")", ";", ..] =
                    w.get(at..hi)?
                {
                    if graph.imports.contains("RandomInt")
                        || graph.imports.contains(*dest)
                        || low.parse::<i32>().ok()? > high.parse::<i32>().ok()?
                        || words.contains(dest)
                        || w[at - 1] != ";"
                        || !self.uses.get(dest)?.iter().any(|&p| {
                            p > 0
                                && self.owner(p).is_none()
                                && w[p - 1] == "int"
                                && w.get(p + 1) == Some(&";")
                        })
                    {
                        return None;
                    }
                    skipped_draw = true;
                    at += 9;
                }
            }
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
        if clock.is_some() {
            return None;
        }
        let mut segments = vec![from..at];
        let mut worker = callback;
        let mut duplicate = None;
        if let Some((other, _)) = second {
            let (left, right, name) = self.owner(other)?;
            let (primary, other_name) = crate::transfer::art_order::factory_pair(callback, name)?;
            if other_name.starts_with("UMSW_Run")
                && parent_uses
                    .iter()
                    .any(|&(i, _)| i >= 2 && w[i - 2] == "UMSL47_HideDialog")
                && !self.definition("UMSL47_HideDialog", galaxy!("RetainDialog"))
            {
                return None;
            }
            if graph.imports.contains(name)
                || graph.imports.contains(callback)
                || !resets.is_empty()
                || valid_recipe(&tree, &words, parent, &members, graph, Some(&[]), false)? != start
                || !words.ends_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
                || at - from != words.len() - start
            {
                return None;
            }
            let begin = other.checked_sub(publication - from)?;
            let stop = begin.checked_add(at - from)?;
            let suffix = &all_words[words.len()..];
            if begin <= left
                || stop > right
                || !w.get(at..hi)?.starts_with(suffix)
                || !w.get(stop..right)?.starts_with(suffix)
                || !matches!(w[begin - 1], "{" | "}" | ";")
                || w[from..at] != w[begin..stop]
                || !self.closed_cursor(stop, right)
            {
                return None;
            }
            segments.push(begin..stop);
            let digest = crate::transfer::art_order::fingerprint(&w[from..at]);
            // The worker is instrumented before the map function. Compare
            // normalized calls between sites, but require a consistent
            // observer phase within each copy. Packed verification later
            // requires both copies to have completed instrumentation.
            for segment in &segments {
                let raw: Vec<_> = self.tree.items[segment.clone()]
                    .iter()
                    .map(|t| t.text)
                    .collect();
                if !crate::transfer::art_order::repeated_matches(&raw, &digest, false) {
                    return None;
                }
            }
            worker = primary;
            duplicate = Some((other_name.to_owned(), digest));
        }
        if let [member] = members.as_slice() {
            if let Some(plan) = graph.direct_lists.get(member) {
                if second.is_some()
                    || !worker.starts_with("UMSW_Run")
                    || [
                        "DialogControlAddItem",
                        "UMSX_AddItem",
                        "StringExternal",
                        "PlayerGroupAll",
                        "DialogControlSelectItem",
                    ]
                    .iter()
                    .any(|op| graph.imports.contains(*op))
                {
                    return None;
                }
                at = plan.end(&w[..hi], at)?;
            }
        }
        if !self.closed_cursor(at, hi)
            || !self.owned_with_resets(parent, parent, &segments, graph, &resets)
            || members
                .iter()
                .any(|m| !self.owned_with_resets(m, parent, &segments, graph, &resets))
        {
            return None;
        }
        Some((
            Candidate {
                callback: worker.into(),
                members,
                origin: Origin::Retained {
                    count: segments.len(),
                    presence: false,
                },
            },
            duplicate,
        ))
    }

    fn closed_cursor(&self, at: usize, hi: usize) -> bool {
        let w = &self.words;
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
                return false;
            }
            if w[i] == "DialogControlLastCreated"
                && control
                && !(w[i - 1] == "("
                    && matches!(w[i - 2], "UMSX_Fade" | "libNtve_gf_SetDialogItemStyle"))
            {
                return false;
            }
        }
        true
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
    fn visibility_needs_per_seat_evidence_on_the_same_child() {
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.buy".into(), "panel.win".into());
        let check = |setter: &str, graph: &Graph| {
            let source = format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.buy=c_invalidDialogControlId;}} bool Build(){{ {RECIPE} {setter}(panel.buy,PlayerGroupAll(),false); return true; }}");
            Index::parse(&source)
                .unwrap()
                .candidate("panel.win", RECIPE, graph)
                .is_some()
        };
        let action = "DialogControlSetVisible";
        assert!(!check(action, &graph));
        graph
            .projected_kinds
            .insert("panel.other".into(), "c_triggerControlTypeButton".into());
        assert!(!check(action, &graph));
        graph
            .projected_kinds
            .insert("panel.buy".into(), "c_triggerControlTypeButton".into());
        assert!(check(action, &graph));
        assert!(check("UMSX_DialogControlSetVisible", &graph));
        assert!(!check("Forward", &graph));
        graph.imports.insert(action.into());
        assert!(!check(action, &graph));
    }

    #[test]
    fn relative_sibling_borrows_a_published_root_only() {
        let link = "DialogCreate(200,40,c_anchorTop,0,0,true);
            DialogSetImageVisible(DialogLastCreated(),false);
            DialogSetPositionRelative(DialogLastCreated(),c_anchorTop,panel.win,c_anchorBottom,-2,4);
            DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
            panel.meter=DialogLastCreated();";
        let check = |s: &str| accepts("", &format!("{RECIPE}{s}"), RECIPE);
        assert!(check(link));
        for bad in [
            link.replace("panel.meter", "panel.win"),
            link.replace("DialogSetPositionRelative", "unknown"),
            link.replace(
                "DialogSetPositionRelative",
                "Wait(1,c_timeGame);DialogSetPositionRelative",
            ),
            link.replace("c_anchorBottom,-2", "c_anchorBottom,other"),
            link.replace("DialogCreate(", "other("),
            link.replace("panel.win,", "panel.win+1,"),
        ] {
            assert!(!check(&bad), "{bad}");
        }
    }

    #[test]
    fn archived_choices_require_the_declared_labels_and_selection_in_order() {
        let recipe = r#"DialogCreate(50,60,c_anchorTop,0,0,true);
            panel.win=DialogLastCreated();
            DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
            DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
            DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
            DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),16,20);
            panel.buy=DialogControlLastCreated();"#;
        let tail = r#"UMSX_AddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("one"));
            UMSX_AddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("two"));
            DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);"#;
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.buy".into(), "panel.win".into());
        let row =
            "BuilderRows50\tControl\tpanel.buy\t1\t[\"\\\"one\\\"\",\"\\\"two\\\"\"]\t0".to_owned();
        let plan = lists::StaticList::from_rows(
            &[row.clone()],
            "panel.buy",
            "c_triggerControlTypePulldown",
        )
        .unwrap();
        graph.direct_lists.insert("panel.buy".into(), plan);
        let accept = |body: &str| {
            let source=format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.buy=c_invalidDialogControlId;}}
                bool UMSW_Run1(){{{recipe}{body}return true;}}");
            Index::parse(&source)
                .unwrap()
                .candidate("panel.win", recipe, &graph)
                .is_some()
        };
        assert!(accept(tail));
        for bad in [
            tail.replace("one", "two"),
            tail.replace(",1);", ",2);"),
            tail.replace("UMSX_AddItem", "DialogControlAddItem"),
            tail.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
            format!("Wait(1,c_timeGame);{tail}"),
            format!("{tail}Escape(DialogControlLastCreated());"),
        ] {
            assert!(!accept(&bad));
        }
        assert!(lists::StaticList::from_rows(
            &[row.clone(), row],
            "panel.buy",
            "c_triggerControlTypePulldown"
        )
        .is_none());
    }

    #[test]
    fn stock_image_and_raw_image_use_distinct_cursors() {
        let recipe = r#"DialogCreate(50,60,c_anchorTop,0,0,true);
            DialogSetFullscreen(DialogLastCreated(),true);
            libNtve_gf_CreateDialogItemImage(DialogLastCreated(),10,10,c_anchorCenter,0,0,StringToText(""),"a.tga",c_triggerImageTypeNormal,true,Color(10,20,30),c_triggerBlendModeNormal);
            pic=DialogControlLastCreated();
            DialogControlSetFullDialog(DialogControlLastCreated(),PlayerGroupAll(),true);
            win=DialogLastCreated();
            DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
            DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),16,20);
            libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"a.tga",PlayerGroupAll());
            DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
            icon=DialogControlLastCreated();"#;
        let mut graph = Graph::default();
        for id in ["pic", "icon"] {
            graph.children.insert(id.into(), "win".into());
        }
        let accept = |body: &str| {
            let source=format!("int win; int pic; int icon; void InitGlobals(){{win=c_invalidDialogId;pic=c_invalidDialogControlId;icon=c_invalidDialogControlId;}}
                bool UMSW_Run1(){{{body}return true;}}");
            Index::parse(&source)
                .unwrap()
                .candidate("win", body, &graph)
                .is_some()
        };
        assert!(accept(recipe));
        for bad in [
            recipe.replace("win=", "Wait(1,c_timeGame);win="),
            recipe.replace("pic=", "Escape();pic="),
            recipe.replace("Image(DialogLastCreated(),10", "Image(win,10"),
            recipe.replace("TypeImage", "TypeLabel"),
            recipe.replace("16,20", "x,20"),
            recipe.replace("a.tga\",PlayerGroupAll()", "a.tga\",PlayerGroupActive()"),
            recipe.replace("pic=DialogControlLastCreated();", ""),
        ] {
            assert!(!accept(&bad), "{bad}");
        }
    }

    #[test]
    fn scalar_window_preserves_sentinel_guards_and_rejects_aliases() {
        let recipe = RECIPE
            .replace("panel.win", "menu")
            .replace("panel.buy", "buy");
        let src = format!("int menu; int buy; void InitGlobals(){{menu=c_invalidDialogId;buy=c_invalidDialogControlId;}}
            bool UMSW_Run8(){{if(uwPc==0){{{recipe}}}return true;}}
            void finish(){{if ((menu!=c_invalidDialogId)){{UMSL47_HideDialog(menu);}}}}");
        let mut graph = Graph::default();
        graph.children.insert("buy".into(), "menu".into());
        let accept = |code: &str| {
            Index::parse(code)
                .unwrap()
                .candidate("menu", &recipe, &graph)
                .is_some()
        };
        assert!(accept(&src));
        for bad in [
            src.replace("menu!=", "buy!="),
            src.replace("menu!=", "menu+1!="),
            src.replace("menu!=", "menu!=other && other!="),
            src.replace("int menu;", "int menu; int menu;"),
            src.replace("int buy;", "int foreign;"),
            src.replace("finish(){", "finish(){int menu;"),
            src.replace("finish(){", "finish(){DialogDestroyAll();"),
            src.replace("finish(){", "finish(){int x=buy;"),
            src.replace("finish(){", "finish(){menu=c_invalidDialogId;"),
            src.replace("UMSW_Run8", "unverified"),
        ] {
            assert!(!accept(&bad), "{bad}");
        }
    }

    #[test]
    fn inline_sentinel_is_both_declaration_and_initialization() {
        let recipe = RECIPE.replace("panel.buy", "caption");
        let src = format!(
            "State panel; int caption=c_invalidDialogControlId;
            void InitGlobals(){{panel.win=c_invalidDialogId;}}
            bool UMSW_Run8(){{{recipe} return true;}}"
        );
        let mut graph = Graph::default();
        graph.children.insert("caption".into(), "panel.win".into());
        let accept = |code: &str| {
            Index::parse(code)
                .unwrap()
                .candidate("panel.win", &recipe, &graph)
                .is_some()
        };
        assert!(accept(&src));
        for bad in [
            src.replace("c_invalidDialogControlId", "other"),
            src.replace(
                "InitGlobals(){",
                "InitGlobals(){caption=c_invalidDialogControlId;",
            ),
            src.replace("int caption=", "int caption; int caption="),
            src.replace(
                "UMSW_Run8(){",
                "UMSW_Run8(){int caption=c_invalidDialogControlId;",
            ),
        ] {
            assert!(!accept(&bad), "{bad}");
        }
    }

    #[test]
    fn both_copies_of_a_lowered_window_must_agree() {
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.buy".into(), "panel.win".into());
        let run = |first: &str, second: &str, suffix: &str| {
            let source = format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.buy=c_invalidDialogControlId;}}
              void Make(){{{first}}} bool UMSW_Run3(){{{second}}} {suffix}");
            let index = Index::parse(&source).unwrap();
            assert!(index.candidate("panel.win", RECIPE, &graph).is_none());
            index.family_candidate("panel.win", RECIPE, &graph)
        };
        let (site, duplicate) = run(RECIPE, RECIPE, "").unwrap();
        assert_eq!(site.callback, "UMSW_Run3");
        assert_eq!(duplicate.unwrap().0, "Make");
        let observed = RECIPE.replace(
            "libNtve_gf_CreateDialogItemButton(",
            "UMSX_libNtve_gf_CreateDialogItemButton(",
        );
        assert!(run(RECIPE, &observed, "").is_some());
        assert!(run(&observed, RECIPE, "").is_some());
        assert!(run(RECIPE, &observed.replace("UMSX_", "Other_"), "").is_none());
        assert!(run(RECIPE, &RECIPE.replace("caption", "different"), "").is_none());
        assert!(run(
            &format!("{RECIPE} Leak(DialogControlLastCreated());"),
            RECIPE,
            ""
        )
        .is_none());
        assert!(run(RECIPE, RECIPE, &format!("void Extra(){{{RECIPE}}}")).is_none());
        assert!(run(RECIPE, RECIPE, "void Copy(){other=panel.win;}").is_none());
    }

    #[test]
    fn paired_scalars_keep_the_observed_fade_and_named_caption() {
        let mut graph = Graph::default();
        graph.children.insert("buy".into(), "win".into());
        let recipe = RECIPE
            .replace("panel.", "")
            .replace(
                "win=DialogLastCreated",
                "DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);win=DialogLastCreated",
            )
            .replace(
                "buy=DialogControl",
                "UMSX_Fade(DialogControlLastCreated(),PlayerGroupAll(),0.0,90.0);buy=DialogControl",
            )
            + r#"libNtve_gf_SetDialogItemText(buy,StringExternal("action"),PlayerGroupActive());"#;
        let map = recipe.replace("UMSX_Fade", "DialogControlFadeTransparency");
        let worker = recipe.replace("libNtve_gf_", "UMSX_libNtve_gf_");
        let check = |source: &str, other: &str| {
            let script=format!("int win; int buy; void InitGlobals(){{win=c_invalidDialogId;buy=c_invalidDialogControlId;}} void Setup(){{{source}}} bool UMSW_Run9(){{{other}}}");
            let index = Index::parse(&script).unwrap();
            index.family_candidate("win", &recipe, &graph).is_some()
        };
        assert!(check(&map, &worker));
        for bad in [
            worker.replace("UMSX_Fade", "DialogControlFadeTransparency"),
            worker.replace("90.0", "95.0"),
            worker.replace("action", "other"),
            worker.replace("PlayerGroupActive()", "Players()"),
            worker.replace("buy=DialogControl", "Wait(1,c_timeGame);buy=DialogControl"),
        ] {
            assert!(!check(&map, &bad));
        }
    }

    #[test]
    fn edit_box_has_a_literal_seed_then_layout_before_publication() {
        let recipe = r#"DialogCreate(50,5,c_anchorCenter,0,0,true);
            panel.win=DialogLastCreated();
            DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
            libNtve_gf_SetDialogItemEditorValue(DialogControlLastCreated(),"text",PlayerGroupAll());
            DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),40,4);
            DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
            panel.entry=DialogControlLastCreated();"#;
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.entry".into(), "panel.win".into());
        let accept = |body: &str, g: &Graph| {
            let source=format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.entry=c_invalidDialogControlId;}}
                void Make(){{{body}}} void Input(){{if((panel.entry==EventDialogControl())){{ UMSX_libNtve_gf_SetDialogItemEditorValue(panel.entry,\"new\",PlayerGroupSingle(EventPlayer())); }}}}");
            Index::parse(&source)
                .unwrap()
                .candidate("panel.win", body, g)
                .is_some()
        };
        assert!(!accept(recipe, &graph));
        graph.direct_edits.insert("panel.entry".into());
        assert!(accept(recipe, &graph));
        let valid = format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.entry=c_invalidDialogControlId;}}
          void Make(){{{recipe}}} void Input(){{libNtve_gf_SetDialogItemEditorValue(panel.entry,\"new\",PlayerGroupSingle(EventPlayer()));}}");
        let can_build = |s: &str| {
            Index::parse(s)
                .unwrap()
                .candidate("panel.win", recipe, &graph)
                .is_some()
        };
        assert!(can_build(&valid));
        assert!(!can_build(&format!(
            "{valid} void libNtve_gf_SetDialogItemEditorValue(){{}}"
        )));
        for bad in [
            recipe.replace("EditBox", "Label"),
            recipe.replace("\"text\"", "CurrentText()"),
            recipe.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
            recipe.replace(
                "DialogControlLastCreated(),PlayerGroupAll(),40",
                "panel.entry,PlayerGroupAll(),40",
            ),
            recipe.replace(
                "DialogControlSetPosition",
                "DialogControlSetPositionRelative",
            ),
        ] {
            assert!(!accept(&bad, &graph), "{bad}");
        }
    }

    #[test]
    fn reset_must_hide_and_clear_both_handles_without_interruption() {
        let body = r#"DialogCreate(50,5,c_anchorCenter,0,0,true);
            DialogSetImageVisible(DialogLastCreated(),false);
            panel.win=DialogLastCreated();
            libNtve_gf_CreateDialogItemImage(DialogLastCreated(),50,5,c_anchorCenter,0,0,StringToText(""),"frame",c_triggerImageTypeNormal,false,Color(10,20,30),c_triggerBlendModeNormal);
            UMSX_Fade(DialogControlLastCreated(),PlayerGroupActive(),0.0,50.0);
            DialogSetVisible(DialogLastCreated(),PlayerGroupActive(),false);
            libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),50,5,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,2.0);
            panel.title=DialogControlLastCreated();"#;
        let clear="UMSL47_HideDialog(panel.win);UMSL47_HideDialog(panel.other);panel.title=c_invalidDialogControlId;panel.win=c_invalidDialogId;";
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.title".into(), "panel.win".into());
        let accept = |recipe: &str, cleanup: &str| {
            let src=format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.title=c_invalidDialogControlId;}}
                bool UMSW_Run3(){{{recipe} return true;}}
                void Reset(){{{cleanup}}}");
            Index::parse(&src)
                .unwrap()
                .candidate("panel.win", recipe, &graph)
                .is_some()
        };
        assert!(accept(body, clear));
        for bad in [
            clear.replace("panel.win);", "panel.other);"),
            clear.replace("panel.title=", "Wait(1,c_timeGame);panel.title="),
            clear.replace("panel.title=", "panel.wrong="),
            clear.replace("panel.win=c_invalidDialogId;", ""),
            clear.replace("panel.win=", "Remember(panel.win);panel.win="),
        ] {
            assert!(!accept(body, &bad));
        }
        assert!(!accept(&body.replace("0.0,50.0", "1.0,50.0"), clear));
        assert!(!accept(
            &body.replace(
                ",false);\n            libNtve_gf_CreateDialogItemLabel",
                ",true);\n            libNtve_gf_CreateDialogItemLabel"
            ),
            clear
        ));
    }

    #[test]
    fn cursor_priority_before_binding_needs_the_same_window_and_observed_layout() {
        let recipe = r#"DialogCreate(50,5,c_anchorCenter,0,0,true);
            DialogSetRenderPriority(DialogLastCreated(),10);
            panel.win=DialogLastCreated();
            libNtve_gf_CreateDialogItemImage(DialogLastCreated(),0,5,c_anchorCenter,0,0,StringToText(""),"frame",c_triggerImageTypeNormal,false,Color(10,20,30),c_triggerBlendModeNormal);
            panel.grid=DialogControlLastCreated();
            libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),-20,PlayerGroupAll());"#;
        let source = format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.grid=c_invalidDialogControlId;}}
            bool UMSW_Run8(){{{recipe} return true;}}
            void Move(){{UMSX_DialogControlSetPosition(panel.grid,PlayerGroupActive(),c_anchorTop,x,0);}}");
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.grid".into(), "panel.win".into());
        let verify = |code: &str, body: &str, g: &Graph| {
            Index::parse(code)
                .unwrap()
                .candidate("panel.win", body, g)
                .is_some()
        };
        assert!(!verify(&source, recipe, &graph));
        graph.positioned.insert("panel.grid".into());
        assert!(verify(&source, recipe, &graph));
        assert!(!verify(&source.replace("UMSX_", ""), recipe, &graph));
        for bad in [
            recipe.replace("DialogLastCreated(),10", "panel.win,10"),
            recipe.replace("DialogLastCreated(),10", "DialogLastCreated(),adjust()"),
            recipe.replace(
                "panel.win=",
                "DialogCreate(5,5,c_anchorTop,0,0,false);panel.win=",
            ),
            recipe.replace("DialogControlLastCreated(),-20", "other,-20"),
        ] {
            assert!(!verify(&source.replace(recipe, &bad), &bad, &graph));
        }
        graph.imports.insert("DialogSetRenderPriority".into());
        assert!(!verify(&source, recipe, &graph));
    }

    #[test]
    fn active_visibility_requires_a_verified_child_and_exact_seat_scope() {
        let src = r#"DialogCreate(50,5,c_anchorCenter,0,0,true);
            panel.win=DialogLastCreated();
            DialogSetVisible(panel.win,PlayerGroupActive(),false);
            libNtve_gf_CreateDialogItemImage(panel.win,0,5,c_anchorCenter,0,0,StringToText(""),"frame",c_triggerImageTypeNormal,false,Color(10,20,30),c_triggerBlendModeNormal);
            panel.bar=DialogControlLastCreated();
            libNtve_gf_SetDialogItemDesaturated(panel.bar,true,PlayerGroupActive());
            libNtve_gf_SetDialogItemDesaturationColor(panel.bar,Color(20,30,40),PlayerGroupActive());"#;
        let mut graph = Graph::default();
        graph
            .children
            .insert("panel.bar".into(), "panel.win".into());
        let check = |recipe: &str, graph: &Graph| {
            let full=format!("State panel; void InitGlobals(){{panel.win=c_invalidDialogId;panel.bar=c_invalidDialogControlId;}}
                bool UMSW_Run3(){{{recipe} return true;}}
                void Update(){{UMSX_DialogControlSetSize(panel.bar,PlayerGroupSingle(p),n,5);}}");
            Index::parse(&full)
                .unwrap()
                .candidate("panel.win", recipe, graph)
                .is_some()
        };
        assert!(!check(src, &graph));
        graph.active_images.insert("panel.bar".into());
        assert!(check(src, &graph));
        assert!(!check(
            &src.replace("PlayerGroupActive()", "PlayerGroupSingle(2)"),
            &graph
        ));
        assert!(!check(
            &src.replace("Desaturated(panel.bar", "Desaturated(panel.other"),
            &graph
        ));
        graph.imports.insert("PlayerGroupActive".into());
        assert!(!check(src, &graph));
    }

    #[test]
    fn a_gameplay_draw_is_preserved_in_the_worker_only() {
        let label = r#"libNtve_gf_CreateDialogItemLabel(menu,30,10,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,2.0);"#;
        let start = "DialogCreate(48,22,c_anchorTop,0,0,true);menu=DialogLastCreated();";
        let end = "caption=DialogControlLastCreated();";
        let recipe = format!("{start}{label}{label}{end}");
        let mut graph = Graph::default();
        graph.children.insert("caption".into(), "menu".into());
        let accepts = |gap: &str, graph: &Graph| {
            let source=format!("int roll; int menu; int caption; void InitGlobals(){{menu=c_invalidDialogId;caption=c_invalidDialogControlId;}}
                bool UMSW_Run3(){{{start}{label}{gap}{label}{end} return true;}}");
            Index::parse(&source)
                .unwrap()
                .candidate("menu", &recipe, graph)
                .is_some()
        };
        assert!(accepts("roll=RandomInt(2,8);", &graph));
        for bad in [
            "roll=Other(2,8);",
            "roll=RandomInt(n,8);",
            "menu=RandomInt(2,8);",
            "roll=RandomInt(2,8);Wait(0,c_timeGame);",
            "roll=RandomInt(8,2);",
            "roll=RandomInt(1,2);roll=RandomInt(3,4);",
        ] {
            assert!(!accepts(bad, &graph), "{bad}");
        }
        graph.imports.insert("RandomInt".into());
        assert!(!accepts("roll=RandomInt(2,8);", &graph));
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
