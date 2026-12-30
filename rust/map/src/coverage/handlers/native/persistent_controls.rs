//! Permanent children reuse the startup constructor, event subscriptions and
//! stacking order. Their bank stores occupancy and seat state, never engine IDs.
use super::{surface, BTreeMap, Output, Projected, Row};
use ums_galaxy::keys::binding_key;

impl Projected {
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
        self.retained.insert(path, proof);
        Ok(())
    }

    pub(in super::super) fn codec(&self, path: &str) -> &'static str {
        if self.persistent.contains_key(path) {
            "projected-child-v1"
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
        let size = &row.axes[0].1;
        let invoke =
            |phase| format!("UMSF50_PersistentChild(k,{id},{parent},{selector}(i0),{phase})");
        out.code
            .insert_str(0, &format!("if (!{}) {{ return; }} ", invoke(0)));
        for (phase, dest) in [(1, &mut out.checks), (2, &mut out.readback)] {
            dest.extend([
                format!("    i0=0; while (i0<{size}) {{"),
                row.key_line.clone(),
                format!("        if (!{}) {{ return false; }}", invoke(phase)),
                "    i0+=1; }".into(),
            ]);
        }
    }
}
