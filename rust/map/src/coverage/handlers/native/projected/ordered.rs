//! A late, once-only dialog can own both addressable stock controls and
//! anonymous artwork between them. The generic projection restores the named
//! controls. Preserve the exact birth order and the missing child payloads
//! without ever invoking the author's trigger during rollback.
use super::Projected;
macro_rules! template {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}
use super::super::{Analysis, Hooks, Module, Schedule};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{
    calls::Syntax, keys::binding_key, source::ScalarText, transfer::registry::layout::declaration,
};
mod players;
pub(in super::super) use players::PlayerRows;
mod proof;
#[cfg(test)]
mod tests;

pub(in super::super) struct Ordered(Vec<Layout>, Vec<PlayerRows>);

struct Layout {
    owner: String,
    width: usize,
    // Source getter axis and optional inner repeat counter.
    axis: Option<String>,
    repeat: Option<(String, usize)>,
    children: Vec<Member>,
    markers: Vec<(usize, String)>,
    helper: Option<proof::Helper>,
    seats: Option<ums_galaxy::transfer::seat_windows::Family>,
    in_script: bool,
}

struct Member {
    kind: &'static str,
    path: Option<String>,
    repeated: bool,
    // Both branches publish the same stable key. The second constructor is
    // checked in the lowered code, but only one child is ever materialized.
    alternate: bool,
}

fn address(path: &str, role: &str, axis: &str) -> String {
    let key = binding_key(path, role);
    if path.ends_with("[i0]") {
        format!(r#""{key}"+"_"+IntToString({axis})"#)
    } else {
        format!(r#""{key}""#)
    }
}

impl Projected {
    pub(in super::super) fn ordered(
        &mut self,
        module: &Module,
        ast: &Analysis<'_>,
        schedule: &Schedule,
        existing: &mut super::super::existing::Existing,
    ) -> Result<Ordered, String> {
        let mut result = Ordered(vec![], std::mem::take(&mut self.players));
        if self.windows.is_empty()
            || module.output.runtime.frames.script.is_empty()
            || !self
                .modules
                .iter()
                .any(|m| m.contains("bool UMSF49_SeatRecord("))
        {
            return Ok(result);
        }
        let src = &module.linking.marker_origin;
        let Ok(tree) = ast.project_tree(src) else {
            return Ok(result);
        };
        let w = &tree["widgets"];
        if !tree["errors"].as_array().is_some_and(Vec::is_empty)
            || ["all", "unknownRetirement", "opaqueRetirement"]
                .iter()
                .any(|k| w[*k] != false)
        {
            return Ok(result);
        }
        let source = Syntax::parse(src)?;
        let frames = Syntax::parse(&module.output.runtime.frames.script)?;
        let mut positions = BTreeSet::new();
        let mut script_positions = BTreeSet::new();
        let mut script = None;
        for field in &schedule.fields {
            let path = &field.path;
            if field.kind != "Dialog"
                || !self.pending_window(path)
                || self.retained.contains_key(path)
                || schedule.branches.contains_key(path)
                || module.linking.sparse.contains(path)
            {
                continue;
            }
            let width = match field.axes.as_slice() {
                [] if !path.contains('[') => 1,
                [(axis, n)]
                    if axis == "i0" && path.ends_with("[i0]") && path.matches('[').count() == 1 =>
                {
                    n.parse().unwrap_or(0)
                }
                _ => continue,
            };
            if !(1..=64).contains(&width) {
                continue;
            }
            let mut members = BTreeMap::new();
            for (p, (binding, _)) in &self.controls {
                if binding.parent != *path {
                    continue;
                }
                let Some(kind) = binding.kind.as_deref() else {
                    members.clear();
                    break;
                };
                let approved = self.notes.iter().any(|s| {
                    s.starts_with(&format!(
                        "Supported\tControl\t{p}\tProjected stock control with window factory."
                    ))
                });
                let Some(child) = schedule
                    .fields
                    .iter()
                    .find(|f| f.kind == "Control" && f.path == *p)
                else {
                    members.clear();
                    break;
                };
                let n = match child.axes.as_slice() {
                    [(axis, n)]
                        if axis == "i0" && p.ends_with("[i0]") && p.matches('[').count() == 1 =>
                    {
                        n
                    }
                    [(outer, rows), (inner, n)]
                        if outer == "i0"
                            && inner == "i1"
                            && rows.parse::<usize>().ok() == Some(width)
                            && p.contains("[i0][i1].")
                            && p.matches('[').count() == 2 =>
                    {
                        n
                    }
                    _ => {
                        members.clear();
                        break;
                    }
                };
                if !approved
                    || binding.displaced
                    || !matches!(n.parse::<usize>(), Ok(2..=64))
                    || module.linking.sparse.contains(p)
                    || schedule.branches.contains_key(p)
                {
                    members.clear();
                    break;
                }
                members.insert(p.clone(), (kind.to_owned(), n.parse::<usize>().unwrap()));
            }
            if members.is_empty()
                || self
                    .dependencies
                    .iter()
                    .filter(|(_, parents)| parents.first() == Some(path))
                    .count()
                    != members.len()
            {
                continue;
            }
            let Some(mut layout) = proof::recover(
                &source,
                &tree,
                &module.triggers,
                path,
                width,
                members,
                &module.linking.imports,
            ) else {
                continue;
            };
            let (markers, used) = if let Some(seats) = &layout.seats {
                if script.is_none() {
                    script = Some(Syntax::parse(&module.output.code)?);
                }
                let locate = |s: &Syntax<'_>| {
                    let words = s.items.iter().map(|t| t.text).collect::<Vec<_>>();
                    let pos = seats.publication(&words, true, false)?;
                    Some(vec![(s.items[pos].end, format!("\n{}", seats.marker()))])
                };
                match (script.as_ref().and_then(locate), locate(&frames)) {
                    (Some(m), None) => {
                        layout.in_script = true;
                        (Some(m), &mut script_positions)
                    }
                    (None, Some(m)) => (Some(m), &mut positions),
                    _ => continue,
                }
            } else if let Some(helper) = &layout.helper {
                if script.is_none() {
                    script = Some(Syntax::parse(&module.output.code)?);
                }
                (
                    script
                        .as_ref()
                        .and_then(|s| helper.locate(&layout, s, &frames)),
                    &mut script_positions,
                )
            } else {
                (layout.locate(&frames), &mut positions)
            };
            let Some(markers) = markers else { continue };
            if markers.is_empty() || markers.iter().any(|(p, _)| !used.insert(*p)) {
                continue;
            }
            layout.markers = markers;
            if let Some(list) = layout.choice() {
                if module.linking.sparse.contains(list)
                    || schedule.branches.contains_key(list)
                    || self.controls.contains_key(list)
                    || !schedule
                        .fields
                        .iter()
                        .any(|f| f.kind == "Control" && f.path == list && f.axes == field.axes)
                    || !existing.take_ordinary_control(list)
                {
                    continue;
                }
                self.adopt_choice(list, path);
            }
            let expected = format!("Partial\tDialog\t{path}\tExisting window");
            let index = self
                .notes
                .iter()
                .position(|s| *s == expected)
                .ok_or("Missing ordered dialog verdict")?;
            let scope = if layout.seats.is_some() {
                " Active player slots."
            } else if layout.helper.is_some() {
                " Delegated rows."
            } else {
                ""
            };
            self.notes[index] = if layout.seats.is_some() {
                format!("Supported\tDialog\t{path}\tOrdered stock roster.{scope} Per-slot occupancy, draw order and event lookup checked. Visible orphan prevents transfer.")
            } else {
                format!("Supported\tDialog\t{path}\tOrdered stock roster.{scope} Parent, vacancy, anonymous artwork and projected child assignments checked.")
            };
            result.0.push(layout);
        }
        Ok(result)
    }

    fn adopt_choice(&mut self, list: &str, parent: &str) {
        let kind = "c_triggerControlTypePulldown";
        let owner = super::Owner {
            parent: parent.into(),
            kind: Some(kind.into()),
            profile: true,
            edge: Some(address(parent, "Dialog", "i0")),
            ..Default::default()
        };
        let control = super::surface::Control {
            position: Some(super::surface::Position {
                native: kind.into(),
                owner: parent.into(),
                profile: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        self.controls.insert(list.into(), (owner, control));
        self.dependencies.push((list.into(), vec![parent.into()]));
        self.modules.push(template!("RegisteredList50").into());
        self.modules.push(template!("ChoiceLayers51").into());
        self.notes.extend([
            format!("Supported\tControl\t{list}\tConditional stock list. Checked owner, selection, ordered row mirror and per-player properties."),
            format!("LiveOwnerCheck\tControl\t{list}\t{parent}"),
            format!("LiveControl48\tControl\t{list}\t{parent}\t{kind}"),
            format!("StockPosition\tControl\t{list}"),
            format!("ChoiceLayers51\tControl\t{list}\t{parent}")
        ]);
    }
}

impl Layout {
    fn choice(&self) -> Option<&str> {
        self.children
            .iter()
            .find(|m| m.kind == "Pulldown")?
            .path
            .as_deref()
    }
    fn key(&self) -> String {
        binding_key(&self.owner, "Dialog")
    }

    // Match the exact publication and constructor sequence in the lowered
    // worker. A decoration inserted by the compiler cannot silently move an
    // ordinal. Hooks sample only LastCreated and never repeat an argument.
    fn locate(&self, frames: &Syntax<'_>) -> Option<Vec<(usize, String)>> {
        let tokens = &frames.items;
        let family = declaration(&self.owner);
        let mut getters = frames.calls("DialogLastCreated").filter(|c| {
            c.name == "DialogLastCreated"
                && c.index > 1
                && tokens[c.index - 1].text == "="
                && super::super::live_windows::destination(tokens, c.index - 1).as_deref()
                    == Some(family.as_str())
        });
        let get = getters.next()?;
        if getters.next().is_some() || !get.spans.is_empty() {
            return None;
        }
        let actual = self
            .owner
            .replace("[i0]", &format!("[{}]", self.axis.as_deref().unwrap_or("")));
        let lhs = tokens[..get.index - 1]
            .iter()
            .rev()
            .take_while(|t| !matches!(t.text, ";" | "{" | "}"))
            .map(|t| t.text)
            .collect::<Vec<_>>();
        if lhs.into_iter().rev().collect::<String>() != actual {
            return None;
        }
        let mut children = self.children.iter().enumerate();
        let mut marks = vec![];
        let mut list_calls = None;
        let owner = address(&self.owner, "Dialog", self.axis.as_deref().unwrap_or(""));
        for c in frames.calls("").filter(|c| c.index > get.index) {
            if let Some(flags) = list_calls.as_mut() {
                if c.name == "DialogCreate"
                    || c.name.contains("CreateDialogItem")
                    || c.name.contains("DialogControlCreate")
                {
                    if *flags != 15 {
                        return None;
                    }
                    list_calls = None;
                } else {
                    let bit = match c.name {
                        "UMSX_DialogControlSetSize" => 1,
                        "UMSX_DialogControlSetPosition" => 2,
                        "UMSX_AddItem" => 4,
                        "DialogControlSelectItem" => 8,
                        "DialogControlAddItem"
                        | "DialogControlSetSize"
                        | "DialogControlSetPosition" => return None,
                        _ => 0,
                    };
                    if bit != 0 {
                        if *flags & bit != 0
                            || !tokens
                                .get(c.index + 2..c.index + 6)?
                                .iter()
                                .map(|t| t.text)
                                .eq(["DialogControlLastCreated", "(", ")", ","])
                        {
                            return None;
                        }
                        *flags |= bit;
                    }
                }
            }
            if c.name == "DialogCreate" {
                return children.next().is_none().then_some(marks);
            }
            if !c.name.contains("CreateDialogItem") && !c.name.contains("DialogControlCreate") {
                continue;
            }
            let (index, member) = children.next()?;
            let native = c.name.strip_prefix("UMSX_")?;
            let matched = if member.kind == "Pulldown" {
                list_calls = Some(0_u8);
                native == "DialogControlCreate"
                    && c.spans.len() == 2
                    && tokens.get(c.index + 6)?.text == "c_triggerControlTypePulldown"
            } else {
                proof::kind(native)? == member.kind
            };
            if !matched
                || tokens.get(c.after)?.text != ";"
                || tokens[c.index - 1].text != ";" && tokens[c.index - 1].text != "{"
                || !tokens
                    .get(c.index + 2..c.index + 6)?
                    .iter()
                    .map(|t| t.text)
                    .eq(["DialogLastCreated", "(", ")", ","])
            {
                return None;
            }
            if member.path.is_none() {
                let key = self.private(
                    &owner,
                    index,
                    member,
                    self.repeat.as_ref().map(|r| r.0.as_str()).unwrap_or(""),
                );
                marks.push((
                    tokens[c.after].end,
                    format!(
                        r#" DataTableSetInt(true,"UMS.ordered."+{key},DialogControlLastCreated());"#
                    ),
                ));
            }
        }
        None
    }

    fn private(&self, owner: &str, index: usize, child: &Member, repeat: &str) -> String {
        let mut key = format!(r#"{owner}+"m{index}""#);
        if child.repeated {
            key += &format!(r#"+"_"+IntToString({repeat})"#);
        }
        key
    }

    fn code(&self) -> String {
        let owner = self.owner.replace("[i0]", "[umsOrderedIndex]");
        let mut lines = vec![];
        let mut reset = vec![];
        let repeats = self.repeat.as_ref().map_or(0, |x| x.1);
        for pass in 0..=repeats {
            for (i, c) in self
                .children
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.alternate && c.repeated == (pass != 0))
            {
                let index = if c.repeated {
                    pass.to_string()
                } else {
                    "umsOrderedIndex".to_owned()
                };
                let (key, field) = if let Some(path) = &c.path {
                    if self.helper.is_some() {
                        let base = binding_key(path, "Control");
                        (
                            format!(
                                r#""{base}"+"_"+IntToString(umsOrderedIndex)+"_"+IntToString({index})"#
                            ),
                            path.replace("[i0]", "[umsOrderedIndex]")
                                .replace("[i1]", &format!("[{index}]")),
                        )
                    } else {
                        (
                            address(path, "Control", &index),
                            path.replace("[i0]", &format!("[{index}]")),
                        )
                    }
                } else {
                    (self.private("umsOrderedKey", i, c, &index), "0".to_owned())
                };
                let assign = if c.path.is_some() {
                    format!(
                        r#"if (umsOrderedPass==2) {{ {field}=DataTableGetInt(true,"UMS.ordered."+{key}); }}"#
                    )
                } else {
                    String::new()
                };
                if self.choice().is_some() {
                    let clear = if c.path.is_some() {
                        format!("{field}=c_invalidDialogControlId;")
                    } else {
                        String::new()
                    };
                    reset.push(format!("if (!UMSF51_ClearLayer({owner},{key},{field},{})) {{ return false; }} {clear}",c.path.is_none()));
                }
                let call=format!("if (!UMSF50_OrderedChild(umsOrderedPass,{owner},umsOrderedLive,{key},{field},c_triggerControlType{},{})) {{ return false; }} {assign}",c.kind,c.path.is_none());
                if c.kind == "Pulldown" {
                    lines.push(
                        template!("ChoiceItem51")
                            .replace("@field", &field)
                            .replace("@key", &key)
                            .replace("@call", &call),
                    );
                } else {
                    lines.push(call);
                }
            }
        }
        let (choice, decl) = if let Some(path) = self.choice() {
            (
                template!("ChoiceReset51")
                    .replace("@field", &path.replace("[i0]", "[umsOrderedIndex]"))
                    .replace("@key", &address(path, "Control", "umsOrderedIndex"))
                    .replace("@reset", &reset.join("\n            ")),
                "bool umsChoiceParent; bool umsChoiceHadOwner;",
            )
        } else {
            (String::new(), "")
        };
        // Keep the original line count for ordinary layouts. Bank signatures
        // include the raw helper text, even when a line is blank.
        let setup = self.seats.as_ref().map(|s| s.guard());
        template!("OrderedPanel50")
            .replace("// @setup", setup.as_deref().unwrap_or(decl))
            .replace(
                "@complete",
                if self.seats.is_some() {
                    "true"
                } else {
                    "@width==1 || umsOrderedCount==0 || umsOrderedCount==@width-1"
                },
            )
            .replace(
                "// @choice_seen",
                if self.choice().is_some() {
                    "umsChoiceHadOwner=umsOrderedLive;"
                } else {
                    ""
                },
            )
            .replace("// @choice_reset", &choice)
            .replace("@width", &self.width.to_string())
            .replace("@count", &lines.len().to_string())
            .replace("@key", &self.key())
            .replace("@owner", &owner)
            .replace(
                "@address",
                &address(&self.owner, "Dialog", "umsOrderedIndex"),
            )
            .replace("@children", &lines.join("\n        "))
    }
}

// An ordered layer must exist before phase 18 paints the controls. Both
// the target and the emergency snapshot run phase 17. A public before-load
// handler is too early and runs only once for the entire transaction.
fn link_phases(
    families: &[String],
    lines: &mut Vec<String>,
    checks: &mut Vec<String>,
    hooks: &mut Hooks,
) {
    let guarded = |name: &str, pass: u8| {
        format!(r#"if (!{name}({pass})) {{ return UMSF54_OrderIssue({pass},"{name}"); }}"#)
    };
    let mut prepare = Vec::new();
    for name in families {
        checks.push(format!("    {}", guarded(name, 1)));
        for (slot, pass) in [("capture", 0), ("restore", 3)] {
            hooks
                .entry(slot.into())
                .or_default()
                .insert(0, guarded(name, pass));
        }
        prepare.push(guarded(name, 2));
    }
    prepare.reverse();
    lines.push(template!("OrderedPhases54").replace("@prepare", &prepare.join("\n    ")));
    hooks.entry("install".into()).or_default().insert(
        0,
        r#"UMSX_Bind(17,TriggerCreate("UMSF54_PrepareLayers"));"#.into(),
    );
}

impl Ordered {
    // Helper bodies live in the author's script. Apply their offsets before
    // other passes can move them, independently of lowered worker positions.
    pub(in super::super) fn mark_layouts(
        &self,
        script: &mut String,
        workers: &mut String,
    ) -> Result<(), String> {
        self.mark_source(script, true)?;
        self.mark_source(workers, false)
    }

    fn mark_source(&self, script: &mut String, in_script: bool) -> Result<(), String> {
        let source = ScalarText::new(script);
        let mut edits = self
            .0
            .iter()
            .filter(|l| l.in_script == in_script)
            .flat_map(|l| &l.markers)
            .map(|(p, s)| (source.slice(0, *p).len(), s))
            .collect::<Vec<_>>();
        edits.sort_unstable_by_key(|e| e.0);
        for (byte, mark) in edits.into_iter().rev() {
            if script.as_bytes().get(byte.saturating_sub(1)) != Some(&b';') {
                return Err("Lost ordered control cursor".into());
            }
            script.insert_str(byte, mark);
        }
        Ok(())
    }

    pub(in super::super) fn signatures(&self) -> impl Iterator<Item = String> + '_ {
        self.0
            .iter()
            .map(|layout| layout.code())
            .chain(self.1.iter().map(PlayerRows::code))
    }

    pub(in super::super) fn install(
        &self,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
        hooks: &mut Hooks,
        report: &mut Vec<String>,
        workers: &mut String,
    ) -> Result<(), String> {
        if self.0.is_empty() && self.1.is_empty() {
            return Ok(());
        }
        let source = ScalarText::new(workers);
        let mut edits = vec![];
        lines.push(template!("OrderedWindow50").to_owned());
        let mut families = vec![];
        for layout in &self.0 {
            let name = format!("UMSF50_Ordered{}", layout.key());
            lines.push(layout.code());
            families.push(name);
            if let Some(helper) = &layout.helper {
                report.push(helper.receipt(layout));
            }
            if let Some(seats) = &layout.seats {
                report.push(seats.receipt());
            }
            report.push(format!(
                "OrderedWindow50\tDialog\t{}\t{}\t{}",
                layout.owner,
                layout.width,
                layout.children.iter().filter(|m| !m.alternate).count()
            ));
        }
        // A table can be discovered before audio or other passes edit the
        // workers. Bind against the final tokens, never an old byte offset
        // that might happen to land on an unrelated semicolon.
        let mut table_marks = vec![];
        if !self.1.is_empty() {
            let frames = Syntax::parse(workers)?;
            for table in &self.1 {
                let found = table
                    .locate(&frames)
                    .ok_or_else(|| format!("Changed ordered worker publication {}", table.owner))?;
                table_marks.extend(found);
                families.push(table.install(lines, report));
            }
        }
        for (pos, mark) in &table_marks {
            edits.push((source.slice(0, *pos).len(), mark));
        }
        link_phases(&families, lines, checks, hooks);
        edits.sort_unstable_by_key(|e| e.0);
        for (byte, mark) in edits.into_iter().rev() {
            if workers.as_bytes().get(byte.saturating_sub(1)) != Some(&b';') {
                return Err("Lost ordered worker cursor".into());
            }
            workers.insert_str(byte, mark);
        }
        Ok(())
    }
}
