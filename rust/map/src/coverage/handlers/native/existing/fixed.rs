//! Persistent startup dialogs already have a factory: the map executes it
//! once before the first checkpoint in every session. Keep those live
//! instances, children, draw order and event registrations. Replaying a
//! trigger here would duplicate children and run unrelated map actions.
use super::super::{builders::Builders, dialog_proofs::Dialogs, Schedule};
use super::{surface, Analysis, Existing, Module, Output, Phase, Plan, Row};
use std::collections::BTreeMap;
use ums_galaxy::transfer::{
    pipeline::{Pipeline, Program},
    registry::layout::declaration,
    router::Router,
};

mod active;
pub(super) use active::Active;
mod grid;
mod roster;
pub(super) use grid::GridCell;
pub(super) use roster::Roster;
mod proof;
mod static_child;
pub(super) use static_child::StaticChild;

pub(in super::super) struct Window {
    // Assignment sites are a sparse set of literal cells. The bank still
    // captures every row, including empty cells outside that set.
    slots: BTreeMap<Vec<usize>, usize>,
    anchor: Option<String>,
}

impl Window {
    pub(in super::super) fn anchored(&self) -> bool {
        self.anchor.is_some()
    }

    pub(in super::super) fn anchored_cells(&self) -> bool {
        self.anchored() && self.slots.keys().any(|slot| !slot.is_empty())
    }

    fn relative(&self, row: &Row, phase: u8) -> Option<String> {
        let id = &row.field;
        let parent = self.anchor.as_ref()?;
        if parent.contains('[') {
            let helper = ums_galaxy::transfer::window_slots::page_name(&row.path);
            return Some(format!("{helper}(k,{id},{phase})"));
        }
        let key = ums_galaxy::keys::binding_key(parent, "Dialog");
        if self.anchored_cells() {
            let mask = self.occupied(row);
            return Some(format!(
                r#"UMSF67_AnchoredCell(k,{id},"{key}",{parent},{phase},{mask})"#
            ));
        }
        Some(format!(
            r#"UMSF50_Relative(k,{id},"{key}",{parent},{phase})"#
        ))
    }

    fn occupied(&self, row: &Row) -> String {
        if row.axes.is_empty() {
            return "true".into();
        }
        let terms = self
            .slots
            .keys()
            .map(|slot| {
                let expr = row
                    .axes
                    .iter()
                    .zip(slot)
                    .map(|((axis, _), n)| format!("{axis}=={n}"))
                    .collect::<Vec<_>>()
                    .join(" && ");
                format!("({expr})")
            })
            .collect::<Vec<_>>();
        format!("({})", terms.join(" || "))
    }

    pub(in super::super) fn capture(&self, row: &Row, out: &mut Output) -> Result<(), String> {
        let expected = self.occupied(row);
        let id = &row.field;
        out.code.insert_str(
            0,
            &format!("if (!UMSF50_StartupPresence(k,{id},{expected})) {{ return; }} "),
        );
        out.checks.extend(row.begin());
        let check = self
            .relative(row, 1)
            .unwrap_or_else(|| format!("UMSF49_FixedCell(k,{id},{expected},true)"));
        out.checks
            .extend(row.finish(&format!("if (!{check}) {{ return false; }}"))?);
        if let Some(parent) = &self.anchor {
            let capture = self.relative(row, 0).unwrap();
            out.code += &format!(" if (!{capture}) {{ return; }}");
            let tag = if parent.contains('[') {
                "StartupPages68"
            } else if self.anchored_cells() {
                "StartupGrid67"
            } else {
                "StartupRelative50"
            };
            out.report
                .push(format!("{tag}\tDialog\t{}\t{parent}", row.path));
        }
        let sites = self
            .slots
            .values()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        out.report.push(format!(
            "StartupPresence50\tDialog\t{}\t{expected}",
            row.path
        ));
        out.report.push(format!(
            "Supported\tDialog\t{}\tPersistent startup dialog, checked occupancy and surface (lines {sites})",row.path
        ));
        Ok(())
    }

    pub(in super::super) fn restore(&self, row: &Row) -> String {
        let id = &row.field;
        let expected = self.occupied(row);
        let check = self
            .relative(row, 2)
            .unwrap_or_else(|| format!("UMSF49_FixedCell(k,{id},{expected},false)"));
        format!("if (!UMSF49_VerifyWindow(k,{id}) || !{check}) {{ return; }}")
    }

    // Keep the original conditional factory for a missing instance. The
    // freshly bound child controls still use their own constructors and
    // event route. The bank representation remains the builder's Live bit.
    pub(super) fn builder(&self, plan: &Plan, row: &Row) -> Result<Output, String> {
        let mut out = surface::Dialog {
            builder: true,
            ..Default::default()
        }
        .emit(plan, row)?;
        match row.phase {
            Phase::Save => self.capture(row, &mut out)?,
            Phase::Restore => out.code = self.restore(row),
            Phase::Refresh | Phase::Prepare => {}
        }
        Ok(out)
    }
}

impl Existing {
    pub(in super::super) fn bind_startup(
        &mut self,
        module: &Module,
        ast: &Analysis<'_>,
        builders: &mut Builders,
        projected: &mut super::super::projected::Projected,
        dialogs: &Dialogs,
        schedule: &Schedule,
    ) -> Result<(), String> {
        // Only claim an unresolved ordinary builder. Journals, staged
        // branches and specialized dialog proofs retain precedence.
        let fields = schedule
            .fields
            .iter()
            .filter(|f| {
                f.kind == "Dialog"
                    && (self.kind(&f.path) == Some("Dialog")
                        || projected.pending_window(&f.path)
                        || (f.axes.is_empty()
                            && builders.kind(&f.path) == Some("Dialog")
                            && builders.verdicts().iter().any(|line| {
                                line == &format!(
                                    "Partial\tDialog\t{}\tUI-only builder and live controls",
                                    f.path
                                )
                            })))
                    && dialogs.get(&f.path).is_none()
                    && !module.direct_widget(&f.path)
                    && !schedule.branches.contains_key(&f.path)
                    && !module.linking.sparse.contains(&f.path)
                    && module.empty_ui["external"]
                        .get(declaration(&f.path))
                        .is_none()
            })
            .collect::<Vec<_>>();
        let pending = !fields.is_empty()
            || schedule.fields.iter().any(|field| {
                field.kind == "Control"
                    && projected
                        .persistent_parent(&field.path)
                        .is_some_and(|parent| projected.fixed_loop_owner(parent))
            });
        // A setter may have prevented a live link from being inferred.
        // Look only at ordinary fallback rows with a fixed startup owner
        // available, even when every window already has a verdict.
        let mut captions = Vec::new();
        if schedule
            .fields
            .iter()
            .any(|f| f.kind == "Dialog" && projected.fixed_loop_owner(&f.path))
        {
            for field in &schedule.fields {
                let path = &field.path;
                let [(axis, n)] = field.axes.as_slice() else {
                    continue;
                };
                if field.kind == "Control"
                    && axis == "i0"
                    && self.kind(path) == Some("Control")
                    && projected.kind(path).is_none()
                    && dialogs.get(path).is_none()
                    && !schedule.branches.contains_key(path)
                    && !module.linking.sparse.contains(path)
                    && module.empty_ui["external"].get(declaration(path)).is_none()
                {
                    captions.push((path, n));
                }
            }
        }
        if !pending && captions.is_empty() {
            return Ok(());
        }
        let source = &module.linking.marker_origin;
        let Ok(tree) = ast.project_tree(source) else {
            return Ok(());
        };
        let Some(mut facts) = proof::Index::new(source, &tree, &module.triggers["initializers"])
        else {
            return Ok(());
        };
        facts.menu_handler = module.linking.menu.as_ref().map(|m| m.handler.as_str());
        for (path, width) in captions {
            let Some((parent, slots)) = facts.caption_loop(
                path,
                width.parse().unwrap_or(0),
                &module.inventory.dialogs["live"]["startup"],
                &module.linking.imports,
                &module.triggers,
            ) else {
                continue;
            };
            if projected.fixed_loop_owner(&parent) {
                projected.adopt_aligned(path, &parent, slots)?;
                self.handles.remove(path);
            }
        }
        if !pending {
            return Ok(());
        }
        let mut fixed = BTreeMap::new();
        for field in &fields {
            let Some(sizes) = field
                .axes
                .iter()
                .map(|(_, size)| size.parse().ok())
                .collect::<Option<Vec<usize>>>()
            else {
                continue;
            };
            if let Some((window, aliases)) =
                facts.classify(&field.path, &sizes, &module.linking.imports)
            {
                if !aliases.is_empty() {
                    if projected.pending_window(&field.path)
                        && projected.menu_edges(&field.path, window.slots.keys())
                    {
                        self.mixed.insert(field.path.clone(), (window, aliases));
                    }
                    continue;
                }
                if !projected.pending_window(&field.path)
                    && builders.kind(&field.path) == Some("Dialog")
                {
                    builders.release_window(&field.path)?;
                    self.builders.insert(field.path.clone());
                    self.handles.insert(field.path.clone(), "Dialog");
                }
                fixed.insert(field.path.clone(), window);
            }
        }
        // A delayed player table has no physical window until its startup
        // worker wakes. Claim every column and the parent together.
        if module.includes.is_empty() && module.linking.imports.is_empty() {
            for field in &fields {
                let owner = &field.path;
                if !field.axes.is_empty()
                    || self.kind(owner) != Some("Dialog")
                    || fixed.contains_key(owner)
                    || self.builders.contains(owner)
                    || projected.kind(owner).is_some()
                {
                    continue;
                }
                let frames = &module.output.runtime.frames;
                let Some(table) = facts.player_rows(owner, &module.triggers, &frames.workers)
                else {
                    continue;
                };
                if !table.columns.iter().all(|path| {
                    self.kind(path) == Some("Control")
                        && projected.kind(path).is_none()
                        && dialogs.get(path).is_none()
                        && !schedule.branches.contains_key(path)
                        && !module.linking.sparse.contains(path)
                        && module.empty_ui["external"].get(declaration(path)).is_none()
                        && schedule.fields.iter().any(|f| {
                            f.kind == "Control"
                                && f.path == *path
                                && f.axes == [("i0".into(), table.width.to_string())]
                        })
                }) {
                    continue;
                }
                let members = table.columns.clone();
                if projected.bind_player_rows(table, &frames.script)? {
                    self.handles.remove(owner);
                    for path in members {
                        self.handles.remove(&path);
                    }
                }
            }
        }
        // Resolve anchors after direct roots regardless of declaration order.
        // This path uses the projected graph's own live child registrations.
        for field in &fields {
            if projected.pending_window(&field.path) && !fixed.contains_key(&field.path) {
                let proof = if field.axes.is_empty() {
                    facts.relative(&field.path, &fixed, &module.linking.imports)
                } else {
                    let selected = &module.inventory.dialogs["live"]["selected"]["report"];
                    facts.anchored_grid(
                        &field.path,
                        &field.axes,
                        &fixed,
                        &module.linking.imports,
                        selected,
                    )
                };
                if let Some(window) = proof {
                    fixed.insert(field.path.clone(), window);
                }
            }
        }
        // A movable child can only reference an already proven page family.
        for field in fields {
            if field.axes.is_empty()
                && projected.pending_window(&field.path)
                && !fixed.contains_key(&field.path)
            {
                let selected = &module.inventory.dialogs["live"]["selected"]["report"];
                if let Some((window, pages)) =
                    facts.page_follower(&field.path, &fixed, &module.linking.imports, selected)
                {
                    let slots = fixed[&pages].slots.keys().cloned().collect::<Vec<_>>();
                    projected.page_helper(&field.path, &pages, &slots);
                    fixed.insert(field.path.clone(), window);
                }
            }
        }
        for field in &schedule.fields {
            if field.kind != "Control" {
                continue;
            }
            let [(axis, width)] = field.axes.as_slice() else {
                continue;
            };
            if axis != "i0" {
                continue;
            }
            let Ok(size) = width.parse() else {
                continue;
            };
            if let Some(parent) = projected.persistent_parent(&field.path) {
                if let Some(kinds) = facts.children(
                    &field.path,
                    size,
                    parent,
                    &fixed,
                    &module.linking.imports,
                    &module.triggers,
                ) {
                    projected.bind_persistent(&field.path, kinds)?;
                }
            } else if self.kind(&field.path) == Some("Control")
                && !schedule.branches.contains_key(&field.path)
                && !module.linking.sparse.contains(&field.path)
            {
                let named = |name: &str, handler: &str| {
                    projected.fixed_loop_owner(name)
                        && module.inventory.dialogs["live"]["startup"]["fixed"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter(|r| r[0] == name)
                            .map(|r| r[1][0].as_str())
                            .eq([Some(handler)])
                };
                if projected.kind(&field.path).is_none()
                    && dialogs.get(&field.path).is_none()
                    && module.empty_ui["external"]
                        .get(declaration(&field.path))
                        .is_none()
                {
                    if let Some(owners) = facts.indexed_buttons(
                        &field.path,
                        size,
                        &fixed,
                        named,
                        &module.linking.imports,
                        &module.triggers,
                    ) {
                        projected.adopt_indexed(&field.path, owners)?;
                        self.handles.remove(&field.path);
                        continue;
                    }
                }
                for candidate in schedule.fields.iter().filter(|p| {
                    p.kind == "Dialog"
                        && p.axes == field.axes
                        && p.path.ends_with("[i0]")
                        && fixed.get(&p.path).is_some_and(|w| w.slots.len() > 1)
                }) {
                    if let Some(kinds) = facts.children(
                        &field.path,
                        size,
                        &candidate.path,
                        &fixed,
                        &module.linking.imports,
                        &module.triggers,
                    ) {
                        projected.adopt_aligned(&field.path, &candidate.path, kinds)?;
                        self.handles.remove(&field.path);
                        break;
                    }
                }
            }
        }
        // A helper's actual dialog argument can be a local alias or the
        // live window cursor. Use only a proven startup owner, including its
        // exact cell and order of initialization.
        for field in &schedule.fields {
            let path = &field.path;
            if field.kind != "Control"
                || schedule.branches.contains_key(path)
                || module.linking.sparse.contains(path)
                || module.empty_ui["external"].get(declaration(path)).is_some()
                || dialogs.get(path).is_some()
            {
                continue;
            }
            let Some(parent) = projected.persistent_parent(path) else {
                continue;
            };
            let width = match field.axes.as_slice() {
                [] if !path.contains('[') => 1,
                [(axis, n)] if axis == "i0" && path.ends_with("[i0]") => n.parse().unwrap_or(0),
                _ => continue,
            };
            let named = if projected.fixed_loop_owner(parent) {
                let mut matches = module.inventory.dialogs["live"]["startup"]["fixed"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r[0] == parent);
                let Some(handler) = matches.next().and_then(|r| r[1][0].as_str()) else {
                    continue;
                };
                if matches.next().is_some() {
                    continue;
                }
                Some(handler)
            } else {
                None
            };
            let Some(kinds) = facts.wrapped_controls(
                (path, width),
                parent,
                &fixed,
                named,
                &module.linking.imports,
                &module.triggers,
            ) else {
                continue;
            };
            if kinds.get(&0) == Some(&"c_triggerControlTypePanel") {
                if let Some((base, _)) = parent.split_once('[') {
                    let root = format!("{base}[i0]");
                    if projected.pending_window(&root) {
                        projected.bind_startup_panel(path, &root)?;
                    }
                }
            } else {
                projected.bind_persistent(path, kinds)?;
            }
        }
        // Loop publications can depend on previously established static
        // anchor families. Resolve only after all literal cells are known.
        for field in &schedule.fields {
            let path = &field.path;
            let [(axis, n)] = field.axes.as_slice() else {
                continue;
            };
            if axis != "i0"
                || field.kind != "Control"
                || schedule.branches.contains_key(path)
                || module.linking.sparse.contains(path)
                || module.empty_ui["external"].get(declaration(path)).is_some()
                || !(self.kind(path) == Some("Control") || projected.loop_candidate(path))
            {
                continue;
            }
            let Ok(size) = n.parse() else {
                continue;
            };
            let imports = &module.linking.imports;
            let Some(recipe) = facts.loop_family(path, size, &fixed, imports, &module.triggers)
            else {
                continue;
            };
            let parent = &recipe.parent;
            if recipe.named {
                let Some(handler) = module.inventory.dialogs["live"]["startup"]["fixed"]
                    .as_array()
                    .and_then(|v| v.iter().find(|r| r[0] == *parent))
                    .and_then(|r| r[1][0].as_str())
                else {
                    continue;
                };
                if !projected.fixed_loop_owner(parent)
                    || !facts.initializes_before(handler, &recipe.handler, imports)
                {
                    continue;
                }
            }
            if let Some((target, delta)) = &recipe.anchor {
                let Some(anchor) = schedule
                    .fields
                    .iter()
                    .find(|f| f.kind == "Control" && f.path == *target)
                else {
                    continue;
                };
                let [(i, n)] = anchor.axes.as_slice() else {
                    continue;
                };
                let Ok(width) = n.parse::<usize>() else {
                    continue;
                };
                if i != "i0"
                    || schedule.branches.contains_key(target)
                    || module.linking.sparse.contains(target)
                    || recipe
                        .slots
                        .keys()
                        .any(|k| k.checked_add(*delta).is_none_or(|x| x >= width))
                {
                    continue;
                }
                if projected.confirmed_anchor(target, parent) {
                    let Some(kinds) =
                        facts.children(target, width, parent, &fixed, imports, &module.triggers)
                    else {
                        continue;
                    };
                    if recipe
                        .slots
                        .keys()
                        .any(|k| kinds.get(&(k + delta)) != Some(&"c_triggerControlTypeButton"))
                    {
                        continue;
                    }
                } else {
                    let xml = &module.linking.xml_owners;
                    let Some(frames) = xml.controls.get(target).and_then(|c| c.frames.as_ref())
                    else {
                        continue;
                    };
                    let Some(handler) = tree["widgets"]["stockSlots"]
                        .as_array()
                        .and_then(|v| {
                            v.iter().find(|r| {
                                Some(r[0].as_str().unwrap_or("")) == target.strip_suffix("[i0]")
                            })
                        })
                        .and_then(|r| r[4].as_str())
                    else {
                        continue;
                    };
                    let prefix = format!(
                        "LayoutSlots50\tControl\t{target}\t{width}\tc_triggerControlTypeButton\t"
                    );
                    if !xml.approvals.contains_key(target)
                        || !facts.initializes_before(handler, &recipe.handler, imports)
                        || !xml.notes.iter().any(|line| line.starts_with(&prefix))
                        || recipe.slots.keys().any(|k| {
                            let cell = [(k + delta).to_string()];
                            let mut matches = frames.iter().filter(|v| v.axes == cell);
                            !matches
                                .next()
                                .is_some_and(|v| v.kind == "c_triggerControlTypeButton")
                                || matches.next().is_some()
                        })
                    {
                        continue;
                    }
                }
            }
            if !projected.install_loop(path, parent, recipe.slots, recipe.anchor)? {
                continue;
            }
            self.handles.remove(path);
        }
        // A startup variable can be reused while both actual windows remain alive.
        // The child's native parent is the stable link, not the last assignment.
        for field in &schedule.fields {
            if field.kind != "Control"
                || self.kind(&field.path) != Some("Control")
                || schedule.branches.contains_key(&field.path)
                || module.linking.sparse.contains(&field.path)
                || module.empty_ui["external"]
                    .get(declaration(&field.path))
                    .is_some()
            {
                continue;
            }
            let width = match field.axes.as_slice() {
                [] if !field.path.contains('[') => 1,
                [(i, n)] if i == "i0" && field.path.ends_with("[i0]") => n.parse().unwrap_or(0),
                _ => continue,
            };
            if field.axes.is_empty()
                && self.codec(&field.path) == "existing-v1"
                && !self.checked_children.contains_key(&field.path)
                && !self.builders.contains(&field.path)
            {
                if let Some(child) = facts
                    .startup_image(&field.path, &fixed, &module.linking.imports)
                    .or_else(|| {
                        facts.anonymous_button(
                            &field.path,
                            &module.linking.imports,
                            &module.triggers,
                        )
                    })
                {
                    self.static_children.insert(field.path.clone(), child);
                    continue;
                }
            }
            if let Some(child) = facts.static_child(&field.path, width, &module.linking.imports) {
                if self.kind(&child.parent) == Some("Dialog")
                    && !self.builders.contains(&child.parent)
                    && !fixed.contains_key(&child.parent)
                    && !schedule.branches.contains_key(&child.parent)
                    && !module.linking.sparse.contains(&child.parent)
                {
                    self.static_children.insert(field.path.clone(), child);
                }
            }
        }
        for group in facts.active_groups(&module.linking.imports, &module.triggers) {
            self.bind_group(group, schedule, |p| {
                !module.linking.sparse.contains(p)
                    && !fixed.contains_key(p)
                    && dialogs.get(p).is_none()
                    && module.empty_ui["external"].get(declaration(p)).is_none()
            });
        }
        // Preserve the independently proven children of the displaced
        // window. Commit the final window and its grid as a unit.
        for f in schedule
            .fields
            .iter()
            .filter(|f| f.kind == "Dialog" && f.axes.is_empty())
        {
            let eligible = |p: &str| {
                !self.active.contains_key(p)
                    && !self.static_children.contains_key(p)
                    && !schedule.branches.contains_key(p)
                    && !module.linking.sparse.contains(p)
                    && dialogs.get(p).is_none()
                    && module.empty_ui["external"].get(declaration(p)).is_none()
            };
            if self.kind(&f.path) != Some("Dialog")
                || !eligible(&f.path)
                || fixed.contains_key(&f.path)
                || self.builders.contains(&f.path)
                || projected.pending_window(&f.path)
            {
                continue;
            }
            let Some((window, cells)) = facts.startup_grid(&f.path, &module.linking.imports) else {
                continue;
            };
            if cells.iter().all(|(p, cell)| {
                self.kind(p) == Some("Control")
                    && eligible(p)
                    && !self.grid.contains_key(p)
                    && cell.fits(p, schedule)
            }) {
                fixed.insert(f.path.clone(), window);
                self.grid.extend(cells);
            }
        }
        // Claim both fields together, only if the owner is prepared first.
        if source.contains("libCamp_gf_CreateDialogItemInGrid") {
            for (pos, f) in schedule.fields.iter().enumerate() {
                let eligible = |p: &str| {
                    !self.active.contains_key(p)
                        && !self.rosters.contains_key(p)
                        && !self.static_children.contains_key(p)
                        && !self.grid.contains_key(p)
                        && !schedule.branches.contains_key(p)
                        && !module.linking.sparse.contains(p)
                        && !fixed.contains_key(p)
                        && !self.builders.contains(p)
                        && dialogs.get(p).is_none()
                        && module.empty_ui["external"].get(declaration(p)).is_none()
                };
                if f.kind != "Dialog"
                    || !f.axes.is_empty()
                    || self.kind(&f.path) != Some("Dialog")
                    || !eligible(&f.path)
                    || projected.pending_window(&f.path)
                {
                    continue;
                }
                let Some(group) = facts.roster(&f.path, &module.linking.imports) else {
                    continue;
                };
                let button = format!("{}[i0]", group.button);
                if self.kind(&button)==Some("Control") && eligible(&button)
                && schedule.fields[pos+1..].iter().any(|g|g.path==button && g.kind=="Control"
                   && matches!(g.axes.as_slice(),[(i,n)] if i=="i0" && n.parse::<usize>()==Ok(group.width))) {
                self.rosters.insert(button,group.clone());
                self.rosters.insert(f.path.clone(),group);
            }
            }
        }
        // Projected roots retain their dependency graph and window lookup.
        // Keep the existing child transfer and its parent checks. Certify the
        // permanent lifetime only for a complete set under a proven builder.
        if let Some(menu) = &module.linking.menu {
            if fixed.contains_key(&menu.window)
                && self.builders.contains(&menu.window)
                && menu.buttons.iter().all(|p| {
                    builders.direct(p)
                        && !module.linking.sparse.contains(p)
                        && !schedule.branches.contains_key(p)
                        && schedule
                            .fields
                            .iter()
                            .any(|f| f.kind == "Control" && f.path == *p && f.axes.is_empty())
                        && module.linking.widgets.get(p).is_some_and(|c| {
                            c.parent.as_ref() == Some(&menu.window)
                                && c.position.is_some()
                                && c.worker.is_none()
                                && c.stage.is_none()
                                && c.built.is_none()
                                && !c.inherited
                                && !c.external
                        })
                })
            {
                for p in &menu.buttons {
                    self.menu_children.insert(
                        p.clone(),
                        StaticChild {
                            parent: menu.window.clone(),
                            kind: "c_triggerControlTypeButton",
                            width: menu.width,
                            height: menu.height,
                        },
                    );
                }
            }
        }
        // Transfer only the presence proof to the route emitting the row.
        for (path, window) in fixed {
            if projected.pending_window(&path) {
                projected.bind_window(path, window)?;
            } else {
                self.fixed.insert(path, window);
            }
        }
        Ok(())
    }

    pub(in super::super) fn menu_button(&self, path: &str) -> bool {
        self.menu_children.contains_key(path)
    }

    pub(in super::super) fn guard_menu(
        &self,
        row: &Row,
        mut out: Output,
    ) -> Result<Output, String> {
        if let Some(child) = self.menu_children.get(&row.path) {
            if row.save() {
                // Only this private menu has a proof of absolute geometry
                // and no setters other than enabled. Mark the live handle
                // on cold restore as well as on capture. Shared-parent
                // static controls have no such guarantee.
                let mark = format!(
                    r#"DataTableSetBool(true,"UMS.absoluteMenu."+IntToString({}),true);"#,
                    row.field
                );
                out.code
                    .insert_str(0, &format!("{}{mark} ", child.capture(row)));
                child.bind(row, &mut out)?;
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&mark)?);
            }
        }
        Ok(out)
    }

    pub(in super::super) fn configure(&self, router: &mut Router) {
        router.widgets.dialogs.extend(self.fixed.keys().cloned());
        router.widgets.dialogs.extend(
            self.active
                .keys()
                .chain(self.rosters.keys())
                .filter(|p| self.kind(p) == Some("Dialog"))
                .cloned(),
        );
    }

    pub(super) fn install_fixed(&self, lines: &mut Vec<String>) {
        if self.fixed.is_empty() && self.active.is_empty() && self.rosters.is_empty() {
            return;
        }
        macro_rules! module {
            ($name:literal) => {
                include_str!(concat!(
                    "../../../../../../../src/ums_scenario/galaxy/",
                    $name,
                    ".galaxy"
                ))
            };
        }
        for source in [
            module!("WindowGraph49"),
            module!("FixedWindow49"),
            module!("FixedCell49"),
            module!("StartupPresence50"),
        ] {
            if !lines.iter().any(|s| s.trim() == source.trim()) {
                lines.push(source.to_owned());
            }
        }
    }

    pub(in super::super) fn verify(
        &self,
        pipeline: &Pipeline<'_>,
        program: &Program,
    ) -> Result<(), String> {
        for field in &pipeline.schedule.fields {
            if self.rosters.contains_key(&field.path)
                || self.active.contains_key(&field.path)
                || self.grid.contains_key(&field.path)
            {
                self.verify_group(field, pipeline, program)?;
                continue;
            }
            if field.kind != "Dialog" || !self.fixed.contains_key(&field.path) {
                continue;
            }
            for phase in [Phase::Refresh, Phase::Save, Phase::Prepare, Phase::Restore] {
                let row = pipeline
                    .plan
                    .row(&field.path, "Dialog", field.axes.clone(), phase)?;
                let expected = self.step(pipeline.plan, &row, false)?;
                if !program.confirms(pipeline, &row, &expected)? {
                    return Err(format!(
                        "Incomplete startup dialog {phase:?} for {}",
                        field.path
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
