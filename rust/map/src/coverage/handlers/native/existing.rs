//! Resolve slots to a known UI writer first. Most handles can only be
//! restored in place. A separate Recovery proof can establish a stable
//! startup lifetime and verify its surface after the world is applied.
use super::{surface, Analysis, Module, Output, Schedule};
mod fixed;
mod grids;
mod owners;
mod panels;
mod variants;
pub(super) use fixed::Window;
use std::collections::BTreeMap;
use ums_galaxy::transfer::seat_windows::stream::links;
use ums_galaxy::{
    calls::Syntax,
    inventory::domains::root,
    transfer::{registry::layout::declaration, Names, Phase, Plan, Row},
    Kind,
};

#[derive(Default)]
pub(super) struct Existing {
    pub(super) pinned: BTreeMap<String, ums_galaxy::transfer::seat_windows::stream::pin::Pin>,
    pub(super) episodes: Names,
    pub(super) drawings: BTreeMap<String, String>,
    pub(super) references: BTreeMap<String, links::Link>,
    pub(super) anonymous_rows: Names,
    grids: BTreeMap<String, ums_galaxy::frames::panel_children::grids::Grid>,
    pub(super) suspended: Vec<ums_galaxy::frames::panel_children::grids::suspended::Window>,
    portraits: Vec<ums_galaxy::frames::panel_children::grids::portrait::Portrait>,
    boards: Vec<ums_galaxy::frames::panel_children::grids::boards::Board>,
    pages: Vec<ums_galaxy::frames::panel_children::grids::pages::Pages>,
    pub(super) delayed: Vec<ums_galaxy::frames::panel_children::grids::delayed::Item>,
    variants: BTreeMap<String, ums_galaxy::frames::panel_children::variants::Family>,
    panels: BTreeMap<String, ums_galaxy::frames::panel_children::Panel>,
    events: BTreeMap<String, ums_galaxy::transfer::event_cursor::Event>,
    copies: BTreeMap<String, ums_galaxy::transfer::cursor_copies::Copy>,
    rosters: BTreeMap<String, fixed::Roster>,
    active: BTreeMap<String, fixed::Active>,
    checked_children: BTreeMap<String, owners::Child>,
    handles: BTreeMap<String, &'static str>,
    fixed: BTreeMap<String, fixed::Window>,
    mixed: BTreeMap<String, (fixed::Window, BTreeMap<usize, String>)>,
    grid: BTreeMap<String, fixed::GridCell>,
    static_children: BTreeMap<String, fixed::StaticChild>,
    menu_children: BTreeMap<String, fixed::StaticChild>,
    pub(super) builders: Names,
}

// An invalid initializer or a setter use alone cannot establish provenance.
// Work before worker lowering, where LastCreated is still the actual RHS.
fn origins(
    source: &str,
    roots: &Names,
    known: &mut BTreeMap<String, Option<&'static str>>,
) -> Result<(), String> {
    let syntax = Syntax::parse(source)?;
    let tokens = &syntax.items;
    let at = |i: usize| tokens.get(i).map_or("", |t| t.text);
    // A user helper may also return the last child directly. Require one
    // constructor in the body and a single, unconditional terminal return.
    let mut factories = Names::new();
    for call in syntax
        .calls("")
        .filter(|c| c.index > 0 && at(c.index - 1) == "int" && at(c.after) == "{")
    {
        let start = call.after + 1;
        let mut end = start;
        let mut depth = 1;
        while depth > 0 && end < tokens.len() {
            match at(end) {
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => {}
            }
            end += 1;
        }
        let body = &tokens[start..end];
        if body.len() >= 6
            && body[body.len() - 6..].iter().map(|t| t.text).eq([
                "return",
                "DialogControlLastCreated",
                "(",
                ")",
                ";",
                "}",
            ])
            && body.iter().filter(|t| t.text == "return").count() == 1
            && body
                .windows(2)
                .filter(|w| w[0].text == "DialogControlCreate" && w[1].text == "(")
                .count()
                == 1
        {
            factories.insert(call.name.to_owned());
        }
    }
    let factory_sites: std::collections::HashSet<_> = syntax
        .calls("")
        .filter(|c| factories.contains(c.name) && at(c.after) == ";")
        .map(|c| c.index)
        .collect();
    for (i, t) in tokens.iter().enumerate() {
        if t.kind != Kind::Name || !roots.contains(t.text) || (i > 0 && at(i - 1) == ".") {
            continue;
        }
        let mut family = t.text.to_owned();
        let mut j = i + 1;
        loop {
            match at(j) {
                "." => {
                    family.push('.');
                    family.push_str(at(j + 1));
                    j += 2;
                }
                "[" => {
                    let mut depth = 1;
                    j += 1;
                    while depth > 0 {
                        match at(j) {
                            "[" => depth += 1,
                            "]" => depth -= 1,
                            "" => return Err(format!("Incomplete UI subscript for {family}")),
                            _ => {}
                        }
                        j += 1;
                    }
                    family.push_str("[]");
                }
                _ => break,
            }
        }
        // The Galaxy lexer represents compound updates as adjacent
        // operators. A numeric mutation invalidates the entire family.
        if matches!(at(j), "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^") && at(j + 1) == "=" {
            known.insert(family, None);
            continue;
        }
        if at(j) != "=" {
            continue;
        }
        let rhs = at(j + 1);
        if matches!(rhs, "c_invalidDialogId" | "c_invalidDialogControlId" | "0") && at(j + 2) == ";"
        {
            continue;
        }
        let kind = match (rhs, at(j + 2), at(j + 3), at(j + 4)) {
            ("DialogLastCreated" | "UMSL47_DialogLastCreated", "(", ")", ";") => Some("Dialog"),
            (
                "DialogControlLastCreated"
                | "UMSL47_DialogControlLastCreated"
                | "EventDialogControl",
                "(",
                ")",
                ";",
            ) => Some("Control"),
            _ if factory_sites.contains(&(j + 1)) => Some("Control"),
            _ => None,
        };
        known
            .entry(family)
            .and_modify(|previous| {
                if *previous != kind {
                    *previous = None
                }
            })
            .or_insert(kind);
    }
    Ok(())
}

impl Existing {
    pub(super) fn take_ordinary_control(&mut self, path: &str) -> bool {
        if self.kind(path) != Some("Control")
            || self.events.contains_key(path)
            || self.copies.contains_key(path)
            || self.active.contains_key(path)
            || self.rosters.contains_key(path)
            || self.grid.contains_key(path)
            || self.static_children.contains_key(path)
        {
            return false;
        }
        self.handles.remove(path).is_some()
    }
    pub(super) fn collect(
        m: &Module,
        routes: &super::ui::Routes,
        ast: &mut Analysis<'_>,
    ) -> Result<Self, String> {
        let hints = &m.inventory.handles.hints;
        let roots: Names = hints
            .iter()
            .filter(|(_, k)| matches!(**k, "Control" | "Dialog"))
            .map(|(p, _)| root(p).to_owned())
            .collect();
        let mut out = Self::default();
        if roots.is_empty() {
            return Ok(out);
        }
        let mut known = BTreeMap::new();
        origins(&m.linking.marker_origin, &roots, &mut known)?;
        for (_, source) in &m.includes {
            origins(source, &roots, &mut known)?;
        }
        for f in &m.inventory.domains.fields {
            // A displaced fallback must not add another loop for a key
            // that a specialized constructor already verifies in preflight.
            if f.kind != "int"
                || m.direct_widget(&f.path)
                || routes.kind(&f.path).is_some()
                || routes.registered.owns(&f.path)
            {
                continue;
            }
            let family = declaration(&f.path);
            if let Some(Some(kind)) = known.get(&family) {
                if hints.get(&family) == Some(kind) {
                    out.handles.insert(f.path.clone(), *kind);
                }
            }
        }
        out.project_owners(m);
        let source = &m.linking.marker_origin;
        if source.contains("EventDialogControl") && source.contains("TriggerWaitForTrigger") {
            let tree = ast
                .project_tree(source)
                .map_err(|e| format!("Event value ownership: {e:?}"))?;
            out.events = ums_galaxy::transfer::event_cursor::collect(
                out.handles
                    .iter()
                    .filter(|(p, k)| **k == "Control" && out.checked_child(p).is_none())
                    .map(|(p, _)| p.as_str()),
                source,
                &tree,
                m.includes.iter().map(|(_, code)| code.as_str()),
            )?;
        }
        out.copies = ums_galaxy::transfer::cursor_copies::collect(
            out.handles
                .iter()
                .filter(|(p, k)| {
                    **k == "Control"
                        && out.codec(p) == "existing-v1"
                        && !out.builders.contains(*p)
                        && out.checked_child(p).is_none()
                })
                .map(|(p, _)| p.as_str()),
            m.effect_sources(),
        )?;
        Ok(out)
    }
    pub(super) fn kind(&self, path: &str) -> Option<&str> {
        self.handles.get(path).copied()
    }
    pub(super) fn drawing_candidate(&self, path: &str) -> bool {
        !self.builders.contains(path)
            && !self.menu_children.contains_key(path)
            && !self.static_children.contains_key(path)
            && !self.fixed.contains_key(path)
            && !self.mixed.contains_key(path)
            && self.checked_child(path).is_none()
            && (self.codec(path) == "existing-v1"
                || self
                    .suspended
                    .iter()
                    .any(|w| w.fields().any(|f| f == path) && !w.exclusive(path)))
    }
    pub(super) fn retained_owner(&self, path: &str) -> bool {
        self.fixed.contains_key(path)
    }
    pub(super) fn codec(&self, path: &str) -> &'static str {
        if self.pinned.contains_key(path) {
            return "startup-cells-128";
        }
        if self.episodes.contains(path) {
            return "worker-draw-127";
        }
        if self.drawings.contains_key(path) || self.references.contains_key(path) {
            return "draw-reference-125";
        }
        if let Some(board) = self.boards.iter().find(|b| b.fields().any(|f| f == path)) {
            if board.nested() {
                "panel-roster-103"
            } else {
                "replaced-roster-101"
            }
        } else if let Some(item) = self.delayed.iter().find(|r| r.field() == path) {
            item.codec()
        } else if self.pages.iter().any(|g| g.manages(path)) {
            "page-cell-106"
        } else if self.list(path).is_some() {
            "dynamic-list-105"
        } else if self.portraits.iter().any(|p| p.fields().contains(&path)) {
            "portrait-surface-98"
        } else if self.suspended.iter().any(|w| w.fields().any(|f| f == path)) {
            "suspended-window-97"
        } else if self.grids.contains_key(path) {
            "slot-grid-77"
        } else if self.variants.contains_key(path) {
            "slot-variants-76"
        } else if self.panels.contains_key(path) {
            "indexed-panel-75"
        } else if self.events.contains_key(path) {
            "click-event-72"
        } else if self.copies.contains_key(path) {
            "click-cursor-64"
        } else if self.rosters.contains_key(path) {
            "existing-roster-v1"
        } else if self.active.contains_key(path) {
            "existing-active-group-v1"
        } else if self.grid.contains_key(path) {
            "existing-startup-cell-v1"
        } else if self.static_children.contains_key(path) {
            "existing-static-child-v1"
        } else {
            "existing-v1"
        }
    }
    pub(super) fn install(
        &self,
        plan: &Plan,
        schedule: &Schedule,
        lines: &mut Vec<String>,
        checks: &mut Vec<String>,
    ) -> Result<(), String> {
        if self.handles.is_empty() {
            return Ok(());
        }
        lines.push(VALIDATE.into());
        self.panel_helpers(lines);
        if !self.pinned.is_empty() {
            use ums_galaxy::transfer::seat_windows::stream::pin;
            super::install_helper(
                lines,
                include_str!("../../../../../../src/ums_scenario/galaxy/GraphControl49.galaxy"),
            );
            if self.pinned.values().any(pin::Pin::mixed) {
                super::install_helper(lines, links::RUNTIME);
            }
            super::install_helper(lines, pin::RUNTIME);
            lines.extend(self.pinned.values().map(pin::Pin::code));
        }
        if !self.references.is_empty() {
            super::install_helper(lines, links::RUNTIME);
            lines.extend(self.references.values().map(links::Link::code));
        }
        if !self.delayed.is_empty() {
            super::install_helper(
                lines,
                ums_galaxy::frames::panel_children::grids::delayed::RUNTIME,
            );
        }
        if self
            .checked_children
            .keys()
            .any(|p| self.checked_child(p).is_some())
        {
            lines.push(owners::GUARD.into());
        }
        if !self.static_children.is_empty() || !self.menu_children.is_empty() {
            fixed::StaticChild::install(lines);
        }
        self.install_fixed(lines);
        if !self.grid.is_empty() {
            fixed::GridCell::install(lines);
        }
        for (path, r) in &self.rosters {
            if path == &r.owner {
                r.install(lines);
            }
        }
        for entry in self.active.values() {
            entry.install(lines);
        }
        // Preflight runs before the recovery capture refresh. Refresh the
        // lookup first, including windows declared after their children.
        for f in &schedule.fields {
            if f.kind != "Dialog"
                || self.kind(&f.path) != Some("Dialog")
                || self.builders.contains(&f.path)
                || self.panels.contains_key(&f.path)
                || self.variants.contains_key(&f.path)
                || self.grids.contains_key(&f.path)
                || self.rosters.contains_key(&f.path)
                || self.drawings.contains_key(&f.path)
                || self.episodes.contains(&f.path)
                || self.replaced_builder(&f.path)
            {
                continue;
            }
            let row = plan.row(&f.path, &f.kind, f.axes.clone(), Phase::Refresh)?;
            checks.extend(row.begin());
            checks.extend(row.finish(&format!("UMSF50_ExistingWindow(k,{},true);", row.field))?);
        }
        Ok(())
    }
    pub(super) fn step(&self, plan: &Plan, row: &Row, index: bool) -> Result<Output, String> {
        if self.kind(&row.path) != Some(row.kind.as_str()) {
            return Err(format!("Missing existing UI origin for {}", row.path));
        }
        if self.episodes.contains(&row.path) {
            return Ok(Output::default());
        }
        if let Some(verdict) = self.drawings.get(&row.path) {
            // Standalone artwork is allocated and verified by Stream in
            // the ordered phases. A second graph factory would register
            // an owner with no graph edges and could replace that handle.
            let mut out = surface::Dialog::default().emit(plan, row)?;
            if row.phase == Phase::Save {
                out.report.push(verdict.clone());
            }
            return Ok(out);
        }
        if let Some(pin) = self.pinned.get(&row.path) {
            let mut out = Output::default();
            match row.phase {
                Phase::Save => {
                    out.code = pin.call(0);
                    out.checks.extend(row.begin());
                    out.checks.extend(row.finish(&pin.call(1))?);
                    out.readback.extend(row.begin());
                    out.readback.extend(row.finish(&pin.call(3))?);
                    out.report.extend([pin.note(), pin.verdict()]);
                }
                Phase::Prepare => out.code = pin.call(2),
                Phase::Refresh => out.code = surface::refresh(row, index),
                Phase::Restore => (),
            }
            return Ok(out);
        }
        if let Some(link) = self.references.get(&row.path) {
            let mut out = Output::default();
            match row.phase {
                Phase::Save => {
                    out.code = link.call(0);
                    out.checks.extend(row.begin());
                    out.checks.extend(row.finish(&link.call(1))?);
                    out.readback.extend(row.begin());
                    out.readback.extend(row.finish(&link.call(3))?);
                    out.report.extend([link.note(), link.verdict()]);
                }
                Phase::Prepare => out.code = link.call(2),
                Phase::Refresh => out.code = surface::refresh(row, index),
                Phase::Restore => (),
            }
            return Ok(out);
        }
        if let Some(run) = self.delayed.iter().find(|r| r.field() == row.path) {
            return grids::delayed_step(run, row, index);
        }
        if let Some(page) = self.pages.iter().find(|g| g.manages(&row.path)) {
            return grids::page_step(page, row, index);
        }
        if let Some(list) = self.list(&row.path) {
            return grids::list_step(list, row, index);
        }
        if let Some(board) = self
            .boards
            .iter()
            .find(|b| b.fields().any(|f| f == row.path))
        {
            return grids::board_step(board, row, index);
        }
        if let Some(portrait) = self
            .portraits
            .iter()
            .find(|p| p.fields().contains(&row.path.as_str()))
        {
            return grids::portrait_step(portrait, row, index);
        }
        if let Some(window) = self
            .suspended
            .iter()
            .find(|w| w.fields().any(|f| f == row.path))
        {
            return grids::suspended_step(window, row, index);
        }
        if let Some(grid) = self.grids.get(&row.path) {
            let coordinator = grid.layered()
                && self
                    .grids
                    .iter()
                    .find(|(k, g)| g.layered() && **k == g.window)
                    .is_some_and(|(k, _)| k == &row.path);
            return grids::step(grid, row, index, coordinator);
        }
        if let Some(panel) = self.variants.get(&row.path) {
            return variants::step(panel, row, index);
        }
        if let Some(panel) = self.panels.get(&row.path) {
            return panels::step(panel, row, index);
        }
        if let Some(event) = self.events.get(&row.path) {
            return event.step(row);
        }
        if let Some(entry) = self.copies.get(&row.path) {
            return entry.step(row);
        }
        if let Some(entry) = self.rosters.get(&row.path) {
            return entry.step(row, index);
        }
        if let Some(entry) = self.active.get(&row.path) {
            return entry.step(row, index);
        }
        if self.builders.contains(&row.path) {
            return self
                .fixed
                .get(&row.path)
                .ok_or("Missing startup builder proof")?
                .builder(plan, row);
        }
        let control = row.kind == "Control";
        let v = &row.field;
        let mut out = Output::default();
        match row.phase {
            Phase::Refresh => {
                out.code = surface::refresh(row, index);
                if !control {
                    out.code += &format!(" UMSF50_ExistingWindow(k,{v},false);");
                }
            }
            Phase::Save => {
                if control {
                    let mut io = surface::Control::default();
                    if self.static_children.contains_key(&row.path)
                        || self.grid.contains_key(&row.path)
                    {
                        io.position = Some(surface::Position::default());
                    }
                    out = io.capture(plan, row, &row.key_line)?;
                    if let Some(child) = self.static_children.get(&row.path) {
                        out.code.insert_str(0, &child.capture(row));
                    }
                } else {
                    out = surface::Dialog::default().emit(plan, row)?;
                }
                out.checks.extend(row.begin());
                out.checks.extend(row.finish(&format!(
                    "if (!UMSF50_Existing(k,{v},{control},1)) {{ return false; }}"
                ))?);
                if let Some(child) = self.checked_child(&row.path) {
                    child.bind(row, &mut out)?;
                }
                out.code.insert_str(
                    0,
                    &format!("if (!UMSF50_Existing(k,{v},{control},0)) {{ return; }} "),
                );
                let note = if control {
                    "Existing control"
                } else {
                    "Existing window"
                };
                if let Some(window) = self.fixed.get(&row.path) {
                    window.capture(row, &mut out)?;
                } else if let Some(cell) = self.grid.get(&row.path) {
                    cell.bind(row, &mut out)?;
                } else if let Some(child) = self.static_children.get(&row.path) {
                    child.bind(row, &mut out)?;
                } else {
                    out.report
                        .push(format!("Partial\t{}\t{}\t{note}", row.kind, row.path));
                }
            }
            Phase::Prepare => {
                if control {
                    out = surface::Control::default().prepare(plan, row);
                    if let Some(child) = self.checked_child(&row.path) {
                        child.bind(row, &mut out)?;
                    }
                }
                out.code.insert_str(
                    0,
                    &format!("if (!UMSF50_Existing(k,{v},{control},2)) {{ return; }} "),
                );
            }
            Phase::Restore => {
                if let Some(window) = self.fixed.get(&row.path) {
                    out.code = window.restore(row);
                }
            }
        }
        Ok(out)
    }
}

const VALIDATE: &str =
    include_str!("../../../../../../src/ums_scenario/galaxy/ExistingWidget50.galaxy");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_writer_required_for_each_member() {
        let roots = Names::from(["items".to_owned()]);
        let mut known = BTreeMap::new();
        origins(
            r#"int build(int owner) {
            DialogControlCreate(owner, c_triggerControlTypePortrait);
            return DialogControlLastCreated();
        }
        void setup(){
            items[0].image=build(panel);
            items[0].derived=build(panel)+1;
            items[0].window=c_invalidDialogId;
            items[f(i[j])].window=DialogLastCreated();
            items[0].button=DialogControlLastCreated();
            items[1].button=unknown();
            items[2].unset=c_invalidDialogControlId;
            DialogControlSetVisible(items[2].setter,pg,true);
            items[i].choice=EventDialogControl();
            items[i].mutated=DialogLastCreated();
            items[j].mutated+=1;
        }"#,
            &roots,
            &mut known,
        )
        .unwrap();
        assert_eq!(known["items[].image"], Some("Control"));
        assert_eq!(known["items[].derived"], None);
        assert_eq!(known["items[].window"], Some("Dialog"));
        assert_eq!(known["items[].choice"], Some("Control"));
        assert_eq!(known["items[].button"], None);
        assert_eq!(known["items[].mutated"], None);
        assert!(!known.contains_key("items[].unset"));
        assert!(!known.contains_key("items[].setter"));
    }

    #[test]
    fn validate_before_applying_and_keep_partial() {
        let plan = Plan {
            expanded: true,
            ..Default::default()
        };
        let path = "items[i0].button[i1]";
        let entries = Existing {
            handles: BTreeMap::from([(path.into(), "Control")]),
            ..Default::default()
        };
        let make = |phase| {
            plan.row(
                path,
                "Control",
                vec![("i0".into(), "3".into()), ("i1".into(), "4".into())],
                phase,
            )
            .unwrap()
        };
        let out = entries.step(&plan, &make(Phase::Save), false).unwrap();
        assert_eq!(
            out.report,
            [format!("Partial\tControl\t{path}\tExisting control")]
        );
        let checks = out.checks.join("\n");
        assert!(checks.contains("while (i1<4)"));
        assert!(checks.contains("true,1)) { return false; }"));
        let prepared = entries.step(&plan, &make(Phase::Prepare), false).unwrap();
        assert!(
            prepared.code.find("UMSF50_Existing").unwrap()
                < prepared.code.find("UMSX_Control").unwrap()
        );
        assert!(!prepared.code.contains("Destroy"));
        Syntax::parse(VALIDATE).unwrap();
        Syntax::parse(&checks).unwrap();
    }
}
