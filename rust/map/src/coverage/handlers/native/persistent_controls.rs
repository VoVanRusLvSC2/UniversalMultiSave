//! Permanent children reuse the startup constructor, event subscriptions and
//! stacking order. Their bank stores occupancy and seat state, never engine IDs.
use super::{surface, BTreeMap, Output, Projected, Row};
use ums_galaxy::keys::binding_key;

impl Projected {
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
        let selector = format!("UMSF50_Kind{}", binding_key(path, "Control"));
        let target=format!("Partial\tControl\t{path}\tCheck parent {parent} on surviving handles. No independent control constructor proven.");
        let at = self
            .notes
            .iter()
            .position(|v| v == &target)
            .ok_or("No matching startup verdict")?;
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
            include_str!("../../../../../../src/ums_scenario/galaxy/PersistentChild50.galaxy")
                .into(),
            format!("int {selector}(int index) {{\n{cases}\n    return -1;\n}}"),
        ]);
        self.controls.get_mut(path).unwrap().1.position = Some(surface::Position::default());
        self.notes[at]=format!("Supported\tControl\t{path}\tPersistent startup slots under {parent}. Occupancy, native kinds, subscriptions and mapped properties checked.");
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
