//! Permanent children reuse the startup constructor, event subscriptions and
//! stacking order. Their bank stores occupancy and seat state, never engine IDs.
use super::{surface, BTreeMap, Output, Projected, Row};
use ums_galaxy::keys::binding_key;

// WindowEdge49 counts only controls that may need a new native handle.
// Promoting an anchored child keeps the scheduling dependency and the
// LiveOwnerCheck, but must retire its old reconstruction instruction too.
// Validate the whole roster before mutating it. A singleton would also
// require replacing the root's allocator, so keep its original route.
fn retire_factory(notes: &mut Vec<String>, path: &str, parent: &str) -> bool {
    let edge_prefix = format!("WindowEdge49\tControl\t{path}\t");
    let mut edges = notes
        .iter()
        .enumerate()
        .filter_map(|(i, line)| line.strip_prefix(&edge_prefix).map(|pair| (i, pair)));
    let Some((at, pair)) = edges.next() else {
        return false;
    };
    let Some((root, expr)) = pair.split_once('\t') else {
        return false;
    };
    if edges.next().is_some() || root.is_empty() || parent != expr {
        return false;
    }
    let prefix = format!("WindowRoot49\tDialog\t{root}\t");
    let mut roots = notes
        .iter()
        .enumerate()
        .filter_map(|(i, line)| line.strip_prefix(&prefix).map(|count| (i, count)));
    let Some((header, count)) = roots.next() else {
        return false;
    };
    let siblings = notes
        .iter()
        .filter(|line| {
            let mut fields = line.split('\t');
            fields.next() == Some("WindowEdge49")
                && fields.next() == Some("Control")
                && fields.nth(1) == Some(root)
        })
        .count();
    if roots.next().is_some() || siblings <= 1 || count != siblings.to_string() {
        return false;
    }
    notes[header] = format!("{prefix}{}", siblings - 1);
    notes.remove(at);
    true
}

#[test]
fn replacing_a_factory_preserves_owner_and_sibling_and_declines_bad_rosters() {
    let edge = "WindowEdge49\tControl\ticons[i0]\tpanels[i0]\tpanels[2]";
    let sibling = "WindowEdge49\tControl\theader\tpanels[i0]\tpanels[3]";
    let root = "WindowRoot49\tDialog\tpanels[i0]\t2";
    let live = "LiveOwnerCheck\tControl\ticons[i0]\tpanels[2]";
    let mut valid = [edge, live, root, sibling].map(str::to_owned).to_vec();
    for invalid in [
        vec![edge, edge, root],
        vec![edge, root],
        vec![sibling, root, edge, root],
        vec![edge, "WindowRoot49\tDialog\tpanels[i0]\t1"],
        vec![sibling, root],
    ] {
        let mut rows = invalid
            .iter()
            .copied()
            .map(String::from)
            .collect::<Vec<_>>();
        let before = rows.clone();
        assert!(!retire_factory(&mut rows, "icons[i0]", "panels[2]"));
        assert_eq!(before, rows);
    }
    assert!(!retire_factory(&mut valid, "icons[i0]", "panels[3]"));
    assert!(retire_factory(&mut valid, "icons[i0]", "panels[2]"));
    assert_eq!(
        valid,
        [live, "WindowRoot49\tDialog\tpanels[i0]\t1", sibling]
    );
}

impl Projected {
    pub(in super::super) fn fixed_loop_owner(&self, parent: &str) -> bool {
        self.windows
            .get(parent)
            .is_some_and(|v| v.fixed && v.fixed_cell.is_none() && v.atomic.is_none())
    }

    pub(in super::super) fn confirmed_anchor(&self, path: &str, parent: &str) -> bool {
        self.persistent.contains_key(path)
            && self
                .controls
                .get(path)
                .is_some_and(|(o, _)| o.parent == parent)
    }

    pub(in super::super) fn loop_candidate(&self, path: &str) -> bool {
        !self.persistent.contains_key(path)
            && self.controls.get(path).is_some_and(|(o, c)| {
                !o.profile
                    && !o.displaced
                    && c.panel.is_none()
                    && (o.kind.is_none() || o.kind.as_deref() == Some("c_triggerControlTypeImage"))
            })
    }

    pub(in super::super) fn install_loop(
        &mut self,
        path: &str,
        parent: &str,
        kinds: BTreeMap<usize, &'static str>,
        anchor: Option<(String, usize)>,
    ) -> Result<bool, String> {
        if self.kind(path).is_none() {
            self.adopt_aligned(path, parent, kinds)?;
        } else if self.persistent_parent(path) == Some(parent) {
            self.bind_persistent(path, kinds)?;
        } else {
            // Replace the raw, recreate-on-demand route only when a stronger
            // immutable occupancy contract proves every slot and its anchor.
            let Some((owner, _)) = self.controls.get_mut(path) else {
                return Ok(false);
            };
            let Some(kind) = owner.kind.as_deref() else {
                return Ok(false);
            };
            if owner.parent != parent
                || owner.profile
                || owner.displaced
                || anchor.is_none()
                || kinds.values().any(|k| *k != kind)
            {
                return Ok(false);
            }
            let partial=format!("Partial\tControl\t{path}\tRecreate {kind} under {parent}. Only observed properties are replayed. Event bindings require separate verification.");
            let raw = format!("LiveControl48\tControl\t{path}\t{parent}\t{kind}");
            let stock = format!("StockPosition\tControl\t{path}");
            let gap=format!("GraphGap49\tControl\t{path}\tUnproven effects ['DialogControlSetPositionRelative']");
            if !self.notes.contains(&partial) || !self.notes.contains(&raw) {
                return Ok(false);
            }
            if owner.edge.is_some() && !retire_factory(&mut self.notes, path, parent) {
                return Ok(false);
            }
            self.notes
                .retain(|v| *v != partial && *v != raw && *v != stock && *v != gap);
            owner.kind = None;
            owner.edge = None;
            self.install_persistent(path, parent, kinds)?;
        }
        if let Some((target, delta)) = anchor {
            self.notes.push(format!(
                "PersistentAnchor51\tControl\t{path}\t{target}\t{delta}"
            ));
            if self.links.is_empty() {
                self.modules.push(
                    include_str!(
                        "../../../../../../src/ums_scenario/galaxy/PersistentAnchor51.galaxy"
                    )
                    .into(),
                );
            }
            self.links.insert(path.into(), (target, delta));
        }
        Ok(true)
    }

    pub(super) fn require_anchor(
        row: &Row,
        selector: &str,
        target: &str,
        delta: usize,
        out: &mut Output,
    ) {
        let id = &row.field;
        let width = &row.axes[0].1;
        let key = binding_key(target, "Control");
        let anchor = target.replace("[i0]", &format!("[i0+{delta}]"));
        // Avoid indexing the parent at all for known empty slots.
        for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
            dest.extend([format!("    i0=0; while (i0<{width}) {{"),row.key_line.clone(),
                format!(r#"        if ({selector}(i0)>=0) {{ if (!UMSF51_Anchor(k,{id},{anchor},"{key}"+"_"+IntToString(i0+{delta}),{phase})) {{ return false; }} }}"#),
                "    i0+=1; }".into()]);
        }
    }

    // Both families must already exist at startup. No installer or factory
    // can run here: this late binding only adds owner and property checks.
    pub(in super::super) fn adopt_aligned(
        &mut self,
        path: &str,
        parent: &str,
        kinds: BTreeMap<usize, &'static str>,
    ) -> Result<(), String> {
        if self.kind(path).is_some() {
            return Err(format!("Conflicting startup control {path}"));
        }
        self.controls.insert(
            path.into(),
            (
                super::Owner {
                    parent: parent.into(),
                    ..Default::default()
                },
                surface::Control::default(),
            ),
        );
        self.modules.push(
            include_str!("../../../../../../src/ums_scenario/galaxy/LiveOwner.galaxy").into(),
        );
        self.notes
            .push(format!("LiveOwnerCheck\tControl\t{path}\t{parent}"));
        self.install_persistent(path, parent, kinds)
    }

    // Never index a parent with a child subscript. A vacancy has no parent.
    pub(in super::super) fn adopt_indexed(
        &mut self,
        path: &str,
        owners: BTreeMap<usize, String>,
    ) -> Result<(), String> {
        let selector = format!("UMSF55_Owner{}", binding_key(path, "Control"));
        let kinds = owners
            .keys()
            .map(|&i| (i, "c_triggerControlTypeButton"))
            .collect();
        let cases = owners
            .iter()
            .map(|(i, p)| format!("    if (index=={i}) {{ return {p}; }}"))
            .collect::<Vec<_>>()
            .join("\n");
        let routes = owners
            .iter()
            .map(|(i, p)| format!("{i}={p}"))
            .collect::<Vec<_>>()
            .join(",");
        self.modules.push(format!(
            "int {selector}(int index) {{\n{cases}\n    return c_invalidDialogId;\n}}"
        ));
        self.notes.push(format!(
            "IndexedOwner55\tControl\t{path}\t{selector}\t{routes}"
        ));
        self.adopt_aligned(path, &format!("{selector}(i0)"), kinds)
    }

    pub(in super::super) fn sign_owners(&self, schema: &mut ums_galaxy::field_schema::Schema) {
        for roster in self
            .notes
            .iter()
            .filter_map(|line| line.strip_prefix("PersistentChild50\tControl\t"))
            .filter(|r| r.contains("=c_triggerControlTypeUnitModel"))
        {
            schema.add(
                "unit-model-v1",
                &[ums_galaxy::field_schema::Value::Text(roster.into())],
            );
        }
        for line in self
            .notes
            .iter()
            .filter_map(|line| line.strip_prefix("IndexedOwner55\tControl\t"))
        {
            schema.add(
                "indexed-parent-v1",
                &[ums_galaxy::field_schema::Value::Text(line.into())],
            );
        }
    }

    pub(in super::super) fn menu_edges<'a>(
        &self,
        path: &str,
        slots: impl Iterator<Item = &'a Vec<usize>>,
    ) -> bool {
        ums_galaxy::transfer::window_slots::menu_edges(&self.edge_records(), path, slots)
    }

    pub(in super::super) fn pending_window(&self, path: &str) -> bool {
        self.windows.get(path).is_some_and(|dialog| {
            dialog.window
                && !dialog.builder
                && !dialog.fixed
                && dialog.fixed_cell.is_none()
                && dialog.atomic.is_none()
                && dialog.once.is_none()
        }) && self
            .notes
            .iter()
            .any(|r| r == &format!("Partial\tDialog\t{path}\tExisting window"))
    }

    pub(in super::super) fn page_helper(
        &mut self,
        child: &str,
        parent: &str,
        slots: &[Vec<usize>],
    ) {
        self.modules
            .push(ums_galaxy::transfer::window_slots::page_template(
                child, parent, slots,
            ));
    }

    pub(in super::super) fn bind_window(
        &mut self,
        path: String,
        proof: super::super::existing::Window,
    ) -> Result<(), String> {
        let row = format!("Partial\tDialog\t{path}\tExisting window");
        let mut candidates = self.notes.iter().enumerate().filter(|(_, r)| *r == &row);
        let (index, _) = candidates
            .next()
            .ok_or("Missing projected startup dialog")?;
        if candidates.next().is_some()
            || !self.pending_window(&path)
            || self.retained.contains_key(&path)
        {
            return Err(format!("Conflicting startup route for {path}"));
        }
        // Keep the original root and every child edge. The independent
        // verifier requires the factory and occupancy checks on the same key.
        self.notes[index] = format!("StartupRoot50\tDialog\t{path}");
        if self.retained.is_empty() {
            self.modules.extend([
                include_str!("../../../../../../src/ums_scenario/galaxy/FixedWindow49.galaxy")
                    .into(),
                include_str!("../../../../../../src/ums_scenario/galaxy/FixedCell49.galaxy").into(),
                include_str!("../../../../../../src/ums_scenario/galaxy/StartupPresence50.galaxy")
                    .into(),
            ]);
        }
        if proof.anchored() && !self.retained.values().any(|w| w.anchored()) {
            self.modules.push(
                include_str!("../../../../../../src/ums_scenario/galaxy/StartupRelative50.galaxy")
                    .into(),
            );
        }
        if proof.anchored_cells() && !self.retained.values().any(|w| w.anchored_cells()) {
            self.modules.push(
                include_str!("../../../../../../src/ums_scenario/galaxy/StartupGrid67.galaxy")
                    .into(),
            );
        }
        self.retained.insert(path, proof);
        Ok(())
    }

    pub(in super::super) fn codec(&self, path: &str) -> &'static str {
        if self.persistent.contains_key(path) {
            "projected-child-v1"
        } else if self.controls.get(path).is_some_and(|(o, c)| {
            o.parent.contains('[') && matches!(c.panel, Some((_, surface::Panel::Native)))
        }) {
            "startup-cell-panel-v1"
        } else {
            "projected"
        }
    }

    pub(in super::super) fn persistent_parent(&self, path: &str) -> Option<&str> {
        let (owner, control) = self.controls.get(path)?;
        if owner.kind.is_some()
            || owner.displaced
            || control.position.is_some()
            || control.panel.is_some()
        {
            return None;
        }
        Some(&owner.parent)
    }

    pub(in super::super) fn bind_persistent(
        &mut self,
        path: &str,
        kinds: BTreeMap<usize, &'static str>,
    ) -> Result<(), String> {
        let parent = self
            .persistent_parent(path)
            .ok_or("Missing startup owner")?
            .to_owned();
        let target=format!("Partial\tControl\t{path}\tCheck parent {parent} on surviving handles. No independent control constructor proven.");
        let at = self
            .notes
            .iter()
            .position(|v| v == &target)
            .ok_or("No matching startup verdict")?;
        self.notes.remove(at);
        self.install_persistent(path, &parent, kinds)
    }

    fn install_persistent(
        &mut self,
        path: &str,
        parent: &str,
        kinds: BTreeMap<usize, &'static str>,
    ) -> Result<(), String> {
        let selector = format!("UMSF50_Kind{}", binding_key(path, "Control"));
        if kinds.is_empty()
            || self
                .persistent
                .insert(path.into(), selector.clone())
                .is_some()
        {
            return Err(format!("Missing or duplicate startup roster {path}"));
        }
        let slots = kinds
            .iter()
            .map(|(i, k)| format!("{i}={k}"))
            .collect::<Vec<_>>()
            .join(",");
        let cases = kinds
            .iter()
            .map(|(i, k)| format!("    if (index=={i}) {{ return {k}; }}"))
            .collect::<Vec<_>>()
            .join("\n");
        self.modules.extend([
            include_str!("../../../../../../src/ums_scenario/galaxy/StockPosition.galaxy").into(),
            include_str!("../../../../../../src/ums_scenario/galaxy/GraphControl49.galaxy").into(),
            include_str!("../../../../../../src/ums_scenario/galaxy/RegisteredList50.galaxy")
                .into(),
            include_str!("../../../../../../src/ums_scenario/galaxy/PersistentChild50.galaxy")
                .into(),
            format!("int {selector}(int index) {{\n{cases}\n    return -1;\n}}"),
        ]);
        self.controls.get_mut(path).unwrap().1.position = Some(surface::Position::default());
        self.notes.push(format!("Supported\tControl\t{path}\tPersistent startup slots under {parent}. Occupancy, native kinds, subscriptions and mapped properties checked."));
        self.notes.push(format!("StockPosition\tControl\t{path}"));
        self.notes.push(format!(
            "PersistentChild50\tControl\t{path}\t{parent}\t{slots}"
        ));
        Ok(())
    }

    pub(super) fn require_child(row: &Row, parent: &str, selector: &str, out: &mut Output) {
        let id = &row.field;
        let index = row.axes.first().map_or("0", |axis| axis.0.as_str());
        let invoke =
            |phase| format!("UMSF50_PersistentChild(k,{id},{parent},{selector}({index}),{phase})");
        out.code
            .insert_str(0, &format!("if (!{}) {{ return; }} ", invoke(0)));
        for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
            if row.axes.is_empty() {
                dest.push(row.key_line.clone());
                dest.push(format!("    if (!{}) {{ return false; }}", invoke(phase)));
                continue;
            }
            let size = &row.axes[0].1;
            dest.extend([
                format!("    i0=0; while (i0<{size}) {{"),
                row.key_line.clone(),
                format!("        if (!{}) {{ return false; }}", invoke(phase)),
                "    i0+=1; }".into(),
            ]);
        }
    }
}
