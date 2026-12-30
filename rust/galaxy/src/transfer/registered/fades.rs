//! Pause at capture and resolve the current owner again at resume. The ID
//! saved before rebuilding a dialog can already refer to another control.
use super::{indexed, Slot};
use crate::transfer::{registry::layout::declaration, Fields, Names, Routes};
use std::collections::HashMap;

// Include token boundaries so distinct arguments cannot collapse to the same input.
pub(crate) fn fingerprint<'a>(tokens: impl IntoIterator<Item = &'a str>) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for token in tokens {
        hash.update((token.len() as u64).to_le_bytes());
        hash.update(token.as_bytes());
    }
    format!("{:x}", hash.finalize())
}

#[derive(Default)]
pub struct Fades {
    pub slots: HashMap<String, Slot>,
    pub observed: Names,
    pub isolated: Routes,
    pub external: Routes,
    pub factories: Names,
    pub gaps: Names,
    pub grids: Names,
}

impl Fades {
    fn guard(&self, path: &str, axes: &[(String, String)]) -> Option<String> {
        if self.gaps.contains(path) {
            return None;
        }
        if self.slots.contains_key(path) || self.factories.contains(path) {
            let names = axes
                .iter()
                .map(|(name, _)| name.clone())
                .collect::<Vec<_>>();
            let key = indexed(path, "Control", &names);
            return Some(match self.slots.get(path) {
                Some(slot) => slot.owns(&key, "id"),
                None => format!("UMSL47_Owns({key},true,id)"),
            });
        }
        if self.observed.contains(path) {
            return Some("UMSL47_ImageLive(id)".into());
        }
        if let Some(parent) = self.isolated.get(path) {
            return Some(format!(
                r#"{parent}>0 && !DataTableValueExists(true,"UMS.ui.retired."+IntToString({parent}))"#
            ));
        }
        if self
            .external
            .get(&declaration(path))
            .is_some_and(|kind| kind == "Control")
        {
            return Some(r#"!DataTableValueExists(true,"UMS47.ExternalUIRetired")"#.into());
        }
        // ForgetControl removes fadeEnd on retirement for unmanaged grids.
        self.grids.contains(path).then(String::new)
    }

    /// One dispatch arm, shared by standalone and combined widget plans.
    pub fn fragment(&self, path: &str, axes: &[(String, String)]) -> Option<(String, String)> {
        let mut guard = self.guard(path, axes)?;
        if !guard.is_empty() {
            guard.insert_str(0, " && ");
        }
        let mut fields = Vec::new();
        let mut indent = "    ".to_string();
        for (index, size) in axes {
            fields.push(format!("{indent}{index}=0; while ({index}<{size}) {{"));
            indent.push_str("    ");
        }
        let body = galaxy!("WidgetFadeSlot")
            .replace("@field", path)
            .replace("@guard", &guard);
        fields.extend(
            body.trim_end()
                .lines()
                .map(|line| format!("{indent}{line}")),
        );
        for (index, _) in axes.iter().rev() {
            fields.push(format!("{indent}{index}+=1;"));
            indent.truncate(indent.len() - 4);
            fields.push(format!("{indent}}}"));
        }
        Some((
            fields.join("\n"),
            format!("WidgetFadeHold\tControl\t{path}\tRebind after preparation"),
        ))
    }
    pub fn emit(&self, rows: &Fields) -> Result<Option<(String, Vec<String>)>, String> {
        let mut width = 0;
        let mut fields = Vec::new();
        let mut report = Vec::new();
        for (path, kind, axes) in rows {
            if kind != "Control" {
                continue;
            }
            if let Some((code, note)) = self.fragment(path, axes) {
                width = width.max(axes.len());
                fields.push(code);
                report.push(note);
            }
        }
        if report.is_empty() {
            return Ok(None);
        }
        let locals = (0..width)
            .map(|i| format!("    int i{i};"))
            .collect::<Vec<_>>()
            .join("\n");
        let dispatch = galaxy!("WidgetFadeDispatch")
            .replace("@locals", &locals)
            .replace("@fields", &fields.join("\n"));
        let body = galaxy!("WidgetFadeHold").replace("@dispatch", dispatch.trim_end());
        let words = crate::tokens(&dispatch)
            .map(|t| t.map(|v| v.text).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        report.push(format!(
            "WidgetFadePlan\tControl\t{}\t{}",
            report.len(),
            fingerprint(words)
        ));
        Ok(Some((body, report)))
    }
}
