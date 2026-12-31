//! Borrow the proof for a single provider invocation, never an integer
//! handle. A text writer outside lifted workers could bypass the journal.
use super::{ui, Linked, Module, Recipe, Schedule};
use ums_galaxy::{keys::binding_key, Token};
use ums_recovery::analysis::imports::ProviderCaption;

fn journalled(row: &ProviderCaption, tokens: &[Token<'_>]) -> bool {
    let Some((root, member)) = row.0.split_once('.') else {
        return false;
    };
    let mut matched = 0;
    for site in tokens.windows(6) {
        if site[1].text == "("
            && site[2].text == root
            && site[3].text == "."
            && site[4].text == member
            && site[5].text == ","
        {
            match site[0].text {
                "UMSX_libNtve_gf_SetDialogItemText" => matched += 1,
                "libNtve_gf_SetDialogItemText" => return false,
                _ => {}
            }
        }
    }
    matched > 0 && matched == row.4
}

fn helper(row: &ProviderCaption, key: &str) -> String {
    let (field, panel, args, style, _, border) = row;
    let extra = if border.is_empty() {
        String::new()
    } else {
        format!("libNtve_gf_SetDialogItemBorderImage(id,{border},PlayerGroupAll());")
    };
    include_str!("../../../../../../../src/ums_scenario/galaxy/ProviderCaption56.galaxy")
        .replace("@field", field)
        .replace("@key", key)
        .replace("@width", &panel[0])
        .replace("@height", &panel[1])
        .replace("@modal", &panel[5])
        .replace("@panel", &panel.join(","))
        .replace("@args", &args.join(","))
        .replace("@anchor", &args[2])
        .replace("@caption", &args[5])
        .replace("@style", style)
        .replace("@border", &extra)
}

impl Linked {
    pub(super) fn publish(
        &mut self,
        m: &Module,
        schedule: &Schedule,
        ui: &ui::Routes,
        row: &Recipe,
        items: &[Token<'_>],
        watched: bool,
    ) -> String {
        let mut code = String::new();
        let mut adopted = String::new();
        for candidate in &row.6 {
            let field = &candidate.0;
            if m.empty_ui["external"].get(field).and_then(|v| v.as_str()) != Some("Control")
                || ui.codec(m, field) != "external"
                || schedule.live.contains(field)
                || schedule.images.contains(field)
                || !schedule
                    .fields
                    .iter()
                    .any(|f| f.kind == "Control" && f.path == *field && f.axes.is_empty())
                || m.linking
                    .provider_windows
                    .iter()
                    .flat_map(|w| &w.6)
                    .filter(|c| c.0 == *field)
                    .count()
                    != 1
                || !journalled(candidate, items)
            {
                continue;
            }
            let key = binding_key(field, "Control");
            let name = format!("UMSP56{key}");
            code.push_str(&helper(candidate, &key));
            adopted.push_str(&format!("\n        {name}Adopt();"));
            self.signatures
                .push(format!("caption-v1 {} {candidate:?}", row.1));
            self.readback
                .push(format!("    if (!{name}Window(3)) {{ return false; }}"));
            self.captions.insert(field.clone(), name);
        }
        let parent = super::helper(row, watched);
        code.push_str(&parent.replace("@adopt", &adopted));
        code
    }
}
