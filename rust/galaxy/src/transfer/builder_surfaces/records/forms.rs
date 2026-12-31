//! Match a stock form's guarded replay constructor against the uninterrupted
//! worker segment. Anonymous captions participate in the ordering proof even
//! though only published fields need per-generation handle storage.
use super::{Graph, Index};
use crate::{
    keys::binding_key,
    packed::{delimiters, positions, tokens, Words},
    transfer::{art_order, builder_surfaces::Output, Names},
};
use std::collections::BTreeMap;

pub struct Form {
    pub cells: Vec<(String, String, String)>,
    total: usize,
}

fn scalar(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(crate::word)
        && !name.starts_with(|c: char| c.is_ascii_digit())
}

impl Form {
    pub fn from_rows(parent: &str, rows: &[String]) -> Option<Self> {
        if !scalar(parent) {
            return None;
        }
        let mut layout = None;
        let mut kinds = BTreeMap::new();
        let mut split = Names::new();
        for row in rows {
            let parts = row.split('\t').collect::<Vec<_>>();
            match parts.as_slice() {
                ["StockForm49", "Dialog", name, total, members] if *name == parent => {
                    if layout
                        .replace((total.parse::<usize>().ok()?, *members))
                        .is_some()
                    {
                        return None;
                    }
                }
                ["LiveControl48", "Control", child, p, kind] if *p == parent => {
                    if !scalar(child)
                        || !art_order::HISTORY_KINDS.contains(kind)
                        || kinds.insert(*child, *kind).is_some()
                    {
                        return None;
                    }
                }
                ["SplitChild48", "Control", child, p] if *p == parent => {
                    if !split.insert(child.to_string()) {
                        return None;
                    }
                }
                _ => {}
            }
        }
        let (total, members) = layout?;
        let mut cells = Vec::new();
        for child in members.split(',') {
            let kind = kinds.remove(child)?;
            if !split.remove(child)
                || !rows
                    .iter()
                    .any(|r| r.starts_with(&format!("Supported\tControl\t{child}\t")))
            {
                return None;
            }
            cells.push((child.into(), kind.into(), binding_key(child, "Control")));
        }
        (total >= cells.len() && kinds.is_empty() && split.is_empty())
            .then_some(Self { cells, total })
    }

    pub fn names(&self) -> Vec<String> {
        self.cells.iter().map(|r| r.0.clone()).collect()
    }

    pub fn guards(&self, parent: &str) -> Vec<String> {
        let key = binding_key(parent, "Dialog");
        self.cells
            .iter()
            .map(|(_, ty, child)| format!(r#"UMSF57_ConditionalRaw("{key}","{child}",{ty})"#))
            .collect()
    }

    // Only the positional and localized constants accepted by the form
    // extractor may be evaluated again. A helper call inside an argument
    // could change the last-created cursor or run a profile action twice.
    fn literal(w: Words) -> bool {
        w.iter().enumerate().all(|(i, &t)| {
            if w.get(i + 1) == Some(&"(") {
                matches!(
                    t,
                    "StringExternal" | "StringToText" | "Color" | "ColorWithAlpha"
                )
            } else {
                matches!(t, "true" | "false" | "," | "-" | ")" | "(")
                    || t.starts_with("c_anchor")
                    || t.starts_with('"')
                    || t.parse::<f64>().is_ok_and(f64::is_finite)
            }
        })
    }

    // Reconstruct the exact call sequence from the guarded factory. Require
    // both branches to stop on failed creation instead of publishing zero.
    fn segment(&self, parent: &str, body: Words, published: bool) -> Option<String> {
        let key = binding_key(parent, "Dialog");
        let ends = delimiters(body).ok()?;
        let mut segment = String::new();
        let mut fields = self.cells.iter();
        let mut offset = 0;
        for index in 0..=self.total {
            let named = body.get(offset) == Some(&"{");
            let pos = offset + if named { 3 } else { 2 };
            let maker = *body.get(pos)?;
            if body.get(pos + 1) != Some(&"(") {
                return None;
            }
            let last = *ends.get(pos + 1)?;
            let args = body.get(pos + 2..last)?;
            let mut field = None;
            let source_name = maker.strip_prefix("UMSX_").unwrap_or(maker);
            if index == 0 {
                if named || maker != "DialogCreate" || !Self::literal(args) {
                    return None;
                }
                segment.push_str(&format!("DialogCreate({});{parent}=", args.concat()));
                if published {
                    segment.push_str(&format!(
                        r#"UMSF50_Publish("{key}",{parent},DialogLastCreated());"#
                    ));
                } else {
                    segment.push_str("DialogLastCreated();");
                }
            } else {
                let [owner, ",", values @ ..] = args else {
                    return None;
                };
                let suffix = source_name.strip_prefix("libNtve_gf_CreateDialogItem")?;
                if *owner != parent
                    || !Self::literal(values)
                    || !matches!(suffix, "Button" | "CheckBox" | "Label")
                {
                    return None;
                }
                segment.push_str(&format!(
                    "{source_name}(DialogLastCreated(),{});",
                    values.concat()
                ));
                if named {
                    let (name, kind, _) = fields.next()?;
                    if *kind != format!("c_triggerControlType{suffix}") {
                        return None;
                    }
                    field = Some(name);
                    segment.push_str(&format!("{name}=DialogControlLastCreated();"));
                } else if suffix != "Label" {
                    return None;
                }
            }
            let call = format!("{maker}({})", args.concat());
            let err = format!(
                r#"{{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {key} {maker}");return;}}"#
            );
            let mut expected = if let Some(name) = field {
                format!("{{{name}={call};if({name}<=0){err}}}")
            } else {
                format!("if({call}<=0){err}")
            };
            if index == 0 {
                expected.push_str(&format!("{parent}=DialogLastCreated();"));
            }
            let guard = tokens(&expected).ok()?;
            if !body.get(offset..)?.starts_with(&guard) {
                return None;
            }
            offset += guard.len();
        }
        (offset == body.len() && fields.next().is_none()).then_some(segment)
    }

    pub fn matches(&self, parent: &str, body: Words, worker: Words, published: bool) -> bool {
        let Some(segment) = self.segment(parent, body, published) else {
            return false;
        };
        let Ok(pattern) = tokens(&segment) else {
            return false;
        };
        let words = worker
            .iter()
            .map(|v| {
                v.strip_prefix("UMSX_")
                    .filter(|s| s.starts_with("libNtve_gf_CreateDialogItem"))
                    .unwrap_or(v)
            })
            .collect::<Vec<_>>();
        let mut hits = positions(&words, &pattern);
        let Some(at) = hits.next() else {
            return false;
        };
        let tail = &words[at + pattern.len()..];
        // Last-created controls must not escape the proved sequence.
        hits.next().is_none()
            && at > 0
            && matches!(words[at - 1], ";" | "{" | "}")
            && !tail
                .iter()
                .take_while(|s| {
                    !matches!(**s, "DialogCreate" | "DialogControlCreate")
                        && !s.starts_with("libNtve_gf_CreateDialogItem")
                })
                .any(|s| matches!(*s, "DialogControlLastCreated" | "DialogLastCreated"))
    }
}

impl Index<'_> {
    pub fn stock_form(
        &self,
        parent: &str,
        body: Words,
        rows: &[String],
        graph: &Graph,
    ) -> Option<(String, Form)> {
        let form = Form::from_rows(parent, rows)?;
        if graph.imports.contains(parent) || graph.imports.contains("UMSL47_HideDialog") {
            return None;
        }
        let mut worker = None;
        let mut declared = false;
        for &i in self.uses.get(parent)? {
            let w = &self.words;
            let prefix = &w[..i];
            let after = &w[i + 1..];
            if prefix.ends_with(&["int"])
                && after.first() == Some(&";")
                && !declared
                && self.owner(i).is_none()
            {
                declared = true;
            } else if after.starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
                let (lo, hi, name) = self.owner(i)?;
                if worker.is_some()
                    || !name.starts_with("UMSW_Run")
                    || graph.imports.contains(name)
                    || !form.matches(parent, body, &w[lo..hi], false)
                {
                    return None;
                }
                worker = Some(name.to_string());
            } else if !(after.starts_with(&["=", "c_invalidDialogId", ";"])
                || (prefix.ends_with(&["UMSL47_HideDialog", "("])
                    && after.starts_with(&[")", ";"]))
                || (matches!(prefix, [.., "DialogIsVisible" | "DialogSetVisible", "("])
                    && after.first() == Some(&",")))
            {
                return None;
            }
        }
        for (child, _, _) in &form.cells {
            let mut assignments = 0;
            for &i in self.uses.get(child.as_str())? {
                let after = &self.words[i + 1..];
                if after.starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
                    assignments += 1;
                } else if after.first() == Some(&"=")
                    && !after.starts_with(&["=", "c_invalidDialogControlId", ";"])
                {
                    return None;
                }
            }
            if assignments != 1 {
                return None;
            }
        }
        declared.then_some((worker?, form))
    }
}

impl Graph {
    pub fn attach_form(
        &mut self,
        parent: &str,
        worker: &str,
        form: &Form,
        out: &mut Output,
    ) -> Option<()> {
        self.attach_worker(
            parent,
            worker,
            form.names(),
            &Default::default(),
            form.guards(parent),
            out,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<String> {
        vec![
            "StockForm49\tDialog\tpanel\t2\ttoggle".into(),
            "LiveControl48\tControl\ttoggle\tpanel\tc_triggerControlTypeCheckBox".into(),
            "SplitChild48\tControl\ttoggle\tpanel".into(),
            "Supported\tControl\ttoggle\tStock checkbox".into(),
        ]
    }
    const WORKER: &str = r#"
        int panel;
        int toggle;
        bool UMSW_Run12(){
            DialogCreate(480,240,c_anchorTop,0,-10,true);
            panel=DialogLastCreated();
            UMSX_libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),150,80,c_anchorTop,10,20,StringExternal("Param/Key"),Color(100,100,100),false,2.0);
            UMSX_libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),50,50,c_anchorTop,0,20,StringToText(""),true);
            toggle=DialogControlLastCreated();
            return true;
        }
        void close(){UMSL47_HideDialog(panel);}
    "#;
    fn body() -> String {
        let k = binding_key("panel", "Dialog");
        format!(
            r#"
            if(DialogCreate(480,240,c_anchorTop,0,-10,true)<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {k} DialogCreate");return;}}
            panel=DialogLastCreated();
            if(UMSX_libNtve_gf_CreateDialogItemLabel(panel,150,80,c_anchorTop,10,20,StringExternal("Param/Key"),Color(100,100,100),false,2.0)<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {k} UMSX_libNtve_gf_CreateDialogItemLabel");return;}}
            {{toggle=UMSX_libNtve_gf_CreateDialogItemCheckBox(panel,50,50,c_anchorTop,0,20,StringToText(""),true);if(toggle<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {k} UMSX_libNtve_gf_CreateDialogItemCheckBox");return;}}}}
        "#
        )
    }
    #[test]
    fn original_and_journaled_forms_must_match_each_other() {
        let factory = body();
        let body = tokens(&factory).unwrap();
        let graph = Graph::default();
        let index = Index::parse(WORKER).unwrap();
        let (worker, form) = index.stock_form("panel", &body, &rows(), &graph).unwrap();
        assert_eq!(worker, "UMSW_Run12");
        let key = binding_key("panel", "Dialog");
        let linked = WORKER.replace(
            "panel=DialogLastCreated();",
            &format!(r#"panel=UMSF50_Publish("{key}",panel,DialogLastCreated());"#),
        );
        assert!(form.matches("panel", &body, &tokens(&linked).unwrap(), true));
        assert!(!form.matches("panel", &body, &tokens(WORKER).unwrap(), true));
        for bad in [
            WORKER.replace("Param/Key", "Param/Other"),
            WORKER.replace("toggle=Dialog", "Wait(1,c_timeGame);toggle=Dialog"),
            WORKER.replace(
                "return true",
                "leak(DialogControlLastCreated());return true",
            ),
            WORKER.replace("UMSL47_HideDialog", "External"),
            WORKER.replace("0,20,StringToText", "0,21,StringToText"),
        ] {
            assert!(Index::parse(&bad)
                .unwrap()
                .stock_form("panel", &body, &rows(), &graph)
                .is_none());
        }
        for bad in [
            factory.replace("toggle<=0", "toggle<0"),
            factory.replace("StringExternal", "LoadFromProfile"),
            factory.replace("panel,50", "other,50"),
        ] {
            assert!(index
                .stock_form("panel", &tokens(&bad).unwrap(), &rows(), &graph)
                .is_none());
        }
        let mut missing = rows();
        missing.pop();
        assert!(Form::from_rows("panel", &missing).is_none());
        let mut ambiguous = rows();
        ambiguous.push(ambiguous[1].clone());
        assert!(Form::from_rows("panel", &ambiguous).is_none());
    }
}
