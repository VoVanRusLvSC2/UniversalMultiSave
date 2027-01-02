//! A record may publish different sets of cells from several constructors.
//! Admit only complete owner groups with literal, bounded secondary axes.
use super::{root, surface, BTreeMap, Existing, Names, Output, Phase, Row, Schedule};
use ums_galaxy::frames::panel_children::grids::{self, Cells, Grid};

impl Existing {
    pub(in super::super) fn panel_grids(
        &mut self,
        map: &mut String,
        frames: &mut String,
        source: &str,
        schedule: &Schedule,
        excluded: &Names,
        projected: &mut super::super::projected::Projected,
        builders: &mut super::super::builders::Builders,
        dialogs: &super::super::dialog_proofs::Dialogs,
        borrowed: &grids::boards::Callbacks,
    ) -> Result<Vec<String>, String> {
        let mut candidates = BTreeMap::<String, Cells>::new();
        let mut rejected = Names::new();
        for (path, owner) in &self.checked_children {
            let w = &owner.owner;
            let info = (|| {
                if !path.ends_with("[i1]")
                    || excluded.contains(root(w))
                    || self.checked_child(path).is_none()
                    || self.codec(path) != "existing-v1"
                    || self.codec(w) != "existing-v1"
                {
                    return None;
                }
                let kind = match owner.native {
                    "c_triggerControlTypeButton" => 'B',
                    "c_triggerControlTypeImage" => 'I',
                    _ => return None,
                };
                let f = schedule.fields.iter().find(|f| f.path == *path)?;
                let width = f.axes.get(1)?.1.parse::<usize>().ok()?;
                if !(1..=48).contains(&width) {
                    return None;
                }
                Some((kind, width))
            })();
            if let Some(record) = info {
                candidates
                    .entry(w.clone())
                    .or_default()
                    .insert(path.clone(), record);
            } else {
                rejected.insert(w.clone());
            }
        }
        candidates.retain(|w, _| !rejected.contains(w));
        // A button record can be transposed relative to its dialog.
        // Dimensions only identify candidates. The original factory,
        // its call arguments and the event listener must all agree.
        let available = |path: &str| {
            self.codec(path) == "existing-v1"
                && !self.builders.contains(path)
                && !self.fixed.contains_key(path)
                && !excluded.contains(root(path))
                && !schedule.branches.contains_key(path)
        };
        let mut columns = BTreeMap::<(&str, &str), Cells>::new();
        for field in &schedule.fields {
            let path = &field.path;
            let [(a, rows), (b, seats), (c, n)] = field.axes.as_slice() else {
                continue;
            };
            if a != "i0"
                || b != "i1"
                || c != "i2"
                || !path.contains("[i0].")
                || !path.ends_with("[i1][i2]")
                || self.kind(path) != Some("Control")
                || !available(path)
            {
                continue;
            }
            if let Ok(width @ 1..=24) = n.parse::<usize>() {
                columns
                    .entry((seats, rows))
                    .or_default()
                    .insert(path.clone(), ('B', width));
            }
        }
        if !columns.is_empty() {
            for field in &schedule.fields {
                let path = &field.path;
                let [(a, seats), (b, rows)] = field.axes.as_slice() else {
                    continue;
                };
                if a != "i0"
                    || b != "i1"
                    || !path.ends_with("[i0][i1]")
                    || self.kind(path) != Some("Dialog")
                    || !available(path)
                    || self.checked_children.values().any(|c| c.owner == *path)
                {
                    continue;
                }
                if let Some(set) = columns
                    .get(&(seats.as_str(), rows.as_str()))
                    .filter(|s| s.len() == 1)
                {
                    candidates.insert(path.clone(), set.clone());
                }
            }
        }
        for path in &self.anonymous_rows {
            if available(path) && !self.checked_children.values().any(|c| c.owner == *path) {
                candidates.entry(path.clone()).or_default();
            }
        }
        let scalars: BTreeMap<String, &'static str> = schedule
            .fields
            .iter()
            .filter_map(|f| {
                let path = &f.path;
                if !f.axes.is_empty()
                    || path.contains(['.', '['])
                    || !available(path)
                    || self.menu_children.contains_key(path)
                    || self.static_children.contains_key(path)
                    || matches!(
                        path.as_str(),
                        "key"
                            | "phase"
                            | "previous"
                            | "n"
                            | "i"
                            | "id"
                            | "rank"
                            | "addr"
                            | "slot"
                            | "shape"
                    )
                {
                    return None;
                }
                Some((path.clone(), *self.handles.get(path)?))
            })
            .collect();
        let mut slots: BTreeMap<String, usize> = schedule
            .fields
            .iter()
            .filter_map(|f| {
                let path = &f.path;
                if self.kind(path) != Some("Control")
                    || self.codec(path) != "existing-v1"
                    || self.checked_child(path).is_some()
                    || excluded.contains(root(path))
                    || schedule.branches.contains_key(path)
                    || self.builders.contains(path)
                    || self.menu_children.contains_key(path)
                    || path.contains('.')
                {
                    return None;
                }
                match f.axes.as_slice() {
                    [] if !path.contains('[') => Some((path.clone(), 0)),
                    [(axis, n)] if axis == "i0" && path.ends_with("[i0]") => {
                        Some((path.clone(), n.parse().ok()?))
                    }
                    _ => None,
                }
            })
            .collect();
        let arrays = slots
            .iter()
            .filter(|(p, _)| available(p) && !self.static_children.contains_key(*p))
            .map(|(p, n)| (p.clone(), *n))
            .collect();
        let mut pending = schedule
            .fields
            .iter()
            .filter(|f| {
                f.kind == "Dialog"
                    && f.axes.is_empty()
                    && !f.path.contains('.')
                    && !excluded.contains(root(&f.path))
                    && !schedule.branches.contains_key(&f.path)
                    && dialogs.get(&f.path).is_none()
                    && builders.kind(&f.path) == Some("Dialog")
                    && builders.verdicts().iter().any(|s| {
                        s == &format!(
                            "Partial\tDialog\t{}\tUI-only builder and live controls",
                            f.path
                        )
                    })
            })
            .map(|f| f.path.clone())
            .collect::<std::collections::BTreeSet<_>>();
        // Keep the existing per-field verification of directly bound labels.
        // The menu transaction supplies their original owner and ordinal first.
        let mut companions = BTreeMap::new();
        for f in &schedule.fields {
            if !f.axes.is_empty()
                || f.path.contains('.')
                || excluded.contains(root(&f.path))
                || schedule.branches.contains_key(&f.path)
            {
                continue;
            }
            if pending.contains(&f.path) {
                companions.insert(f.path.clone(), "Dialog");
            } else if f.kind == "Control"
                && !scalars.contains_key(&f.path)
                && (self.kind(&f.path).is_none() || builders.direct(&f.path))
            {
                companions.insert(f.path.clone(), "Control");
            }
        }
        self.grids = grids::install(
            map,
            frames,
            source,
            candidates,
            &scalars,
            &arrays,
            &companions,
            !self.panels.is_empty() || !self.variants.is_empty(),
        )?;
        slots.retain(|p, _| !self.grids.contains_key(p));
        for path in self.grids.keys() {
            if pending.remove(path) {
                builders.release_window(path)?;
                self.handles.insert(path.clone(), "Dialog");
            }
        }
        self.suspended = grids::suspended::install(
            map,
            frames,
            source,
            &pending,
            &slots,
            !self.panels.is_empty() || !self.variants.is_empty(),
            !self.grids.is_empty(),
        )?;
        for list in self.suspended.iter().flat_map(|w| &w.lists) {
            builders.release_window(&list.owner)?;
            pending.remove(&list.owner);
            self.handles.insert(list.owner.clone(), "Dialog");
        }
        if frames.contains("uwPortrait47D") {
            let mut eligible = grids::portrait::Eligible::new();
            for f in &schedule.fields {
                let path = &f.path;
                let [(axis, n)] = f.axes.as_slice() else {
                    continue;
                };
                if axis != "i0"
                    || !path.contains('.')
                    || !path.ends_with("[i0]")
                    || self.codec(path) != "existing-v1"
                    || excluded.contains(root(path))
                    || self.builders.contains(path)
                    || self.fixed.contains_key(path)
                    || self.menu_children.contains_key(path)
                    || self.checked_child(path).is_some()
                    || schedule.branches.contains_key(path)
                {
                    continue;
                }
                if let (Some(kind), Ok(size)) = (self.handles.get(path), n.parse::<usize>()) {
                    eligible.insert(path.clone(), (*kind, size));
                }
            }
            self.portraits = grids::portrait::install(
                frames,
                source,
                &eligible,
                !self.panels.is_empty() || !self.variants.is_empty(),
                !self.grids.is_empty() || !self.suspended.is_empty(),
            )?;
        }
        if frames.contains("PlayerGroupNextPlayer") {
            let aliases = schedule
                .fields
                .iter()
                .filter_map(|f| {
                    let [(axis, n)] = f.axes.as_slice() else {
                        return None;
                    };
                    if f.kind != "Dialog"
                        || axis != "i0"
                        || !f.path.ends_with("[i0]")
                        || f.path.contains('.')
                        || excluded.contains(root(&f.path))
                        || schedule.branches.contains_key(&f.path)
                        || !projected.pending_window(&f.path)
                    {
                        return None;
                    }
                    Some((f.path.clone(), n.parse().ok()?))
                })
                .collect();
            let mut eligible: grids::boards::Slots = slots
                .iter()
                .filter(|(k, _)| self.codec(k) == "existing-v1")
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            let mut owners = pending.clone();
            owners.extend(
                scalars
                    .iter()
                    .filter(|(k, r)| **r == "Dialog" && self.codec(k) == "existing-v1")
                    .map(|(k, _)| k.clone()),
            );
            let mut sizes = grids::boards::Slots::new();
            for f in &schedule.fields {
                let path = &f.path;
                if path.contains('.')
                    || excluded.contains(root(path))
                    || schedule.branches.contains_key(path)
                {
                    continue;
                }
                if let [(axis, n), (axis2, m)] = f.axes.as_slice() {
                    if axis == "i0"
                        && axis2 == "i1"
                        && path.ends_with("[i0][i1]")
                        && self.kind(path) == Some("Control")
                        && self.codec(path) == "existing-v1"
                        && self.checked_child(path).is_none()
                        && !self.builders.contains(path)
                        && !self.menu_children.contains_key(path)
                    {
                        if let (Ok(rows), Ok(cols)) = (n.parse(), m.parse()) {
                            eligible.insert(path.clone(), rows);
                            sizes.insert(path.clone(), cols);
                        }
                    }
                }
            }
            self.boards = grids::boards::install(
                frames,
                source,
                &owners,
                &aliases,
                &eligible,
                &sizes,
                borrowed,
                !self.panels.is_empty() || !self.variants.is_empty(),
                !self.grids.is_empty() || !self.suspended.is_empty() || !self.portraits.is_empty(),
            )?;
            for board in &self.boards {
                if builders.kind(&board.owner) == Some("Dialog") {
                    builders.release_window(&board.owner)?;
                    pending.remove(&board.owner);
                    self.handles.insert(board.owner.clone(), "Dialog");
                }
            }
        }
        if !self.suspended.is_empty() {
            let owners = schedule
                .fields
                .iter()
                .filter_map(|field| {
                    let [(axis, n)] = field.axes.as_slice() else {
                        return None;
                    };
                    let path = &field.path;
                    (axis == "i0"
                        && field.kind == "Dialog"
                        && !path.contains('.')
                        && projected.pending_window(path)
                        && !self.boards.iter().any(|b| b.alias == *path)
                        && !excluded.contains(root(path))
                        && !schedule.branches.contains_key(path))
                    .then_some((path.clone(), n.parse().ok()?))
                })
                .collect();
            let available = slots
                .iter()
                .filter(|(k, _)| matches!(self.codec(k), "existing-v1" | "suspended-window-97"))
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            self.pages = grids::pages::install(
                frames,
                source,
                &owners,
                &pending,
                &projected.edge_records(),
                &available,
                &mut self.suspended,
            )?;
            for pages in &self.pages {
                projected.bind_pages(pages)?;
            }
        }
        let parents = builders
            .split_parents()
            .filter(|p| pending.contains(*p))
            .map(str::to_owned)
            .collect();
        let available = slots
            .into_iter()
            .filter(|(k, _)| self.codec(k) == "existing-v1")
            .collect();
        let ints = schedule
            .fields
            .iter()
            .filter(|f| {
                f.kind == "int"
                    && f.axes.is_empty()
                    && !excluded.contains(root(&f.path))
                    && !schedule.branches.contains_key(&f.path)
            })
            .map(|f| f.path.as_str())
            .collect();
        self.delayed = grids::delayed::install(frames, source, &parents, &available, &ints)?;
        Ok(self
            .grids
            .iter()
            .filter(|(k, f)| **k == f.window)
            .map(|(_, f)| f.note())
            .chain(self.suspended.iter().map(|w| w.note()))
            .chain(
                self.suspended
                    .iter()
                    .flat_map(|w| w.lists.iter().map(|l| l.note())),
            )
            .chain(self.portraits.iter().map(|p| p.note()))
            .chain(self.boards.iter().map(|b| b.note()))
            .chain(self.pages.iter().map(|p| p.note()))
            .chain(self.delayed.iter().map(|r| r.note()))
            .collect())
    }

    pub(super) fn grid_helpers(&self, lines: &mut Vec<String>) {
        if !self.grids.is_empty()
            || !self.suspended.is_empty()
            || !self.portraits.is_empty()
            || !self.boards.is_empty()
        {
            super::super::install_helper(lines, grids::GRID);
            if !self.pages.is_empty() {
                super::super::install_helper(lines, grids::pages::RUNTIME);
                if self.pages.iter().any(|p| p.has_labels()) {
                    super::super::install_helper(lines, grids::pages::LABELS);
                }
                lines.extend(self.pages.iter().map(|g| g.helper()));
            }
            if !self.boards.is_empty() {
                super::super::install_helper(lines, grids::boards::RUNTIME);
                if self.boards.iter().any(|b| b.nested()) {
                    super::super::install_helper(lines, grids::boards::PANEL);
                }
                lines.extend(self.boards.iter().map(|b| b.helper()));
            }
            if !self.portraits.is_empty() {
                super::super::install_helper(lines, grids::portrait::RUNTIME);
            }
            for (p, g) in &self.grids {
                if *p == g.window {
                    lines.push(g.table());
                }
            }
            lines.extend(grids::history(&self.grids));
            if !self.suspended.is_empty() {
                super::super::install_helper(lines, grids::suspended::RUNTIME);
                if self.suspended.iter().any(|w| !w.lists.is_empty()) {
                    super::super::install_helper(lines, grids::suspended::lists::RUNTIME);
                }
                lines.extend(self.suspended.iter().map(|w| w.helper()));
            }
        }
    }
}

impl Existing {
    pub(super) fn list(&self, path: &str) -> Option<&grids::suspended::lists::List> {
        self.suspended
            .iter()
            .flat_map(|w| &w.lists)
            .find(|list| list.owner == path)
    }

    pub(in super::super) fn replaced_builder(&self, path: &str) -> bool {
        self.boards.iter().any(|b| b.owner == path)
            || self.list(path).is_some()
            || self
                .grids
                .get(path)
                .is_some_and(|g| g.peers().any(|s| s == path))
    }

    pub(in super::super) fn bind_mirrors(
        &mut self,
        plan: &mut super::Plan,
        projected: &mut super::super::projected::Projected,
    ) -> Result<(), String> {
        for b in &self.boards {
            plan.dialog_mirrors
                .entry(b.alias.clone())
                .or_default()
                .insert(b.slot);
        }
        // The source pass saw consecutive getters. Only lower the remaining
        // cells as permanent once both raw and linked roster proofs agree.
        for (path, (window, expected)) in std::mem::take(&mut self.mixed) {
            if projected.pending_window(&path)
                && plan
                    .dialog_mirrors
                    .get(&path)
                    .is_some_and(|s| s.iter().eq(expected.keys()))
                && self
                    .boards
                    .iter()
                    .filter(|b| b.alias == path)
                    .all(|b| expected.get(&b.slot) == Some(&b.owner))
            {
                projected.bind_window(path, window)?;
            }
        }
        Ok(())
    }
}

pub(super) fn delayed_step(
    run: &grids::delayed::Item,
    row: &Row,
    index: bool,
) -> Result<Output, String> {
    let mut out = Output::default();
    match row.phase {
        Phase::Save => {
            out.code = run.call(0);
            out.checks.extend(row.begin());
            out.checks.extend(row.finish(&run.call(1))?);
            out.readback.extend(row.begin());
            out.readback.extend(row.finish(&run.call(2))?);
            out.report.push(format!(
                "Supported\tControl\t{}\t{} Fade timing approximate.",
                row.path,
                run.description()
            ));
        }
        Phase::Prepare => out.code = run.call(3),
        Phase::Refresh => out.code = surface::refresh(row, index),
        Phase::Restore => (),
    }
    Ok(out)
}

pub(super) fn page_step(
    page: &grids::pages::Pages,
    row: &Row,
    index: bool,
) -> Result<Output, String> {
    let mut out = Output::default();
    let path = &row.path;
    let foreign = page.foreign(path);
    match row.phase {
        Phase::Refresh => out.code = surface::refresh(row, index),
        Phase::Save => {
            if page.dual(path) {
                out.code = page.label_call(path, 0);
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&page.label_call(path, 1))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&page.label_call(path, 2))?);
                out.report.push(format!("Supported\tControl\t{path}\tShared label. Both parent slots, active reference and per-seat properties checked. Fade timing approximate."));
            } else if foreign {
                out.code = page.outside(path, 0);
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&page.outside(path, 1))?);
                out.report.push(format!("Partial\tControl\t{path}\tPage label with a second owner that still requires a live handle."));
            } else {
                out.report.push(format!("Supported\tControl\t{path}\tIndexed page elements. Owner, slot and seat properties checked."));
            }
        }
        Phase::Prepare if page.dual(path) => out.code = page.label_call(path, 3),
        Phase::Prepare if foreign => out.code = page.outside(path, 2),
        _ => (),
    }
    Ok(out)
}

pub(super) fn list_step(
    list: &grids::suspended::lists::List,
    row: &Row,
    index: bool,
) -> Result<Output, String> {
    let mut out = Output::default();
    match row.phase {
        Phase::Refresh => out.code = surface::refresh(row, index),
        Phase::Save => {
            out.code = list.call(0);
            out.checks.extend(row.begin());
            out.checks.extend(row.finish(&list.call(1))?);
            out.readback.extend(row.begin());
            out.readback.extend(row.finish(&list.call(2))?);
            out.report.push(format!("Supported\tDialog\t{}\tDynamic list. Heading, ordered images, optional captions and per-seat properties checked. Fade timing approximate.",row.path));
        }
        Phase::Prepare => out.code = list.call(3),
        Phase::Restore => (),
    }
    Ok(out)
}

pub(super) fn board_step(
    b: &grids::boards::Board,
    row: &Row,
    index: bool,
) -> Result<Output, String> {
    let mut out = Output::default();
    let owner = b.owner == row.path;
    match row.phase {
        Phase::Refresh if owner || b.nested() => out.code = surface::refresh(row, index),
        Phase::Save => {
            if owner {
                out.code = b.call(0);
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&b.call(1))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&b.call(2))?);
            }
            let detail = if b.nested() {
                "Panel rows with menu alias. Player order, templates, sibling anchors and seat properties checked. Fade timing estimated."
            } else {
                "Replaced roster with menu alias. Active row order, layout and current bindings checked. Retired setter targets omitted."
            };
            out.report
                .push(format!("Supported\t{}\t{}\t{detail}", row.kind, row.path));
        }
        Phase::Prepare if owner => out.code = b.call(3),
        _ => (),
    }
    Ok(out)
}

pub(super) fn portrait_step(
    p: &grids::portrait::Portrait,
    row: &Row,
    index: bool,
) -> Result<Output, String> {
    let mut out = Output::default();
    let root = row.path == p.window;
    match row.phase {
        Phase::Refresh => out.code = surface::refresh(row, index),
        Phase::Save => {
            if root {
                out.code = p.capture(0);
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&p.capture(1))?);
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&p.capture(2))?);
            }
            out.report.push(format!("Supported\t{}\t{}\tPortrait window. Model wait, ordered children, mapped seat settings and field ownership checked. Scale and team color replay asynchronously.",row.kind,row.path));
        }
        Phase::Prepare if root => out.code = p.restore(),
        _ => (),
    }
    Ok(out)
}

pub(super) fn suspended_step(
    w: &grids::suspended::Window,
    row: &Row,
    index: bool,
) -> Result<Output, String> {
    let mut out = Output::default();
    let path = &row.path;
    let primary = w.first() == path;
    let exclusive = w.exclusive(path);
    match row.phase {
        Phase::Refresh => out.code = surface::refresh(row, index),
        Phase::Save => {
            if primary || !exclusive {
                let check = if primary {
                    w.invoke(1)
                } else {
                    w.route(path, 1)
                };
                out.code = if primary {
                    w.invoke(0)
                } else {
                    w.route(path, 0)
                };
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&check)?);
            }
            if primary {
                out.readback.extend(row.begin());
                out.readback.extend(row.finish(&w.invoke(2))?);
            }
            let note = if exclusive {
                "Supported\tControl"
            } else {
                "Partial\tControl"
            };
            let extra = if exclusive {
                ""
            } else {
                " Other owners still require live handles."
            };
            out.report.push(format!("{note}\t{path}\tSuspended local dialog. Parent token, creation order, live child bindings and seat state checked.{extra}"));
        }
        Phase::Prepare if primary => out.code = w.invoke(3),
        Phase::Prepare if !exclusive => out.code = w.route(path, 2),
        _ => (),
    }
    Ok(out)
}

pub(super) fn step(g: &Grid, row: &Row, index: bool, coordinator: bool) -> Result<Output, String> {
    let mut out = Output::default();
    let w = &g.window;
    if row.phase == Phase::Refresh {
        out.code = surface::refresh(row, index);
    } else if row.path == *w {
        match row.phase {
            Phase::Save => {
                if !g.layered() || coordinator {
                    out.code = g.capture(0);
                    out.checks.extend(row.begin());
                    out.checks.extend(row.finish(&g.capture(1))?);
                    out.readback.extend(row.begin());
                    out.readback.extend(row.finish(&g.capture(2))?);
                }
                let detail = if g.layered() && g.cells.is_empty() {
                    "Anonymous label. Saved window generation and waiting callback binding checked. Fade timing estimated."
                } else if g.layered() {
                    "Window history and latest child bindings checked across publications. Fade timing estimated."
                } else if g.indexed() {
                    "Indexed sections. Seat, row, column gaps and click targets checked. Transient flash timing is not restored."
                } else if g.cells.is_empty() {
                    "Anonymous sections. Recorded draw order, stock types, parent and per-seat properties checked. Localized text by presence."
                } else {
                    "Closed grid layouts. Row order, helper artwork, occupied slots and model journal checked. Fade timing estimated."
                };
                out.report.push(format!("Supported\tDialog\t{w}\t{detail}"));
            }
            Phase::Prepare => {
                if !g.layered() || coordinator {
                    out.code = g.restore()
                }
            }
            Phase::Restore => {}
            _ => unreachable!(),
        }
    } else if row.phase == Phase::Save && g.peers().any(|p| p == row.path) {
        out.report.push(format!("Supported\tDialog\t{}\tMenu history, shared controls and seat placement checked with {w}.",row.path));
    } else if row.phase == Phase::Save {
        if g.layered() {
            out.report.push(format!("Supported\tControl\t{}\tLast assigned child across instances of {w}. Actual parent and draw order checked.",row.path));
        } else {
            out.report.push(format!("Supported\tControl\t{}\tIndexed child cells in {w}. Vacancies, aliases and click targets checked.",row.path));
        }
    }
    Ok(out)
}
