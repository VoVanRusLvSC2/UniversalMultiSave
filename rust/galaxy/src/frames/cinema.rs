//! Cinematic call instrumentation and replay. XML identities stay with the
//! host. Every executable edit uses token or argument spans of the original.
use super::registrations::patch;
use crate::{calls::Syntax, source::ScalarText, templates::sections, tokens, Kind};
use std::collections::{HashMap, HashSet};

pub fn module(campaign: bool) -> String {
    let base = galaxy!("Cinematics");
    if !campaign {
        return base.into();
    }
    let extra = sections(galaxy!("FrameCampaign"));
    base.replace("// UMS_CAMPAIGN_PLAYER", galaxy!("CampaignFilms"))
        .replace("// UMS_REOPEN_OVERLAY", extra["reopen"])
        .replace("// UMS_WATCH_OVERLAY", extra["watch"])
}

fn replacement(name: &str) -> Option<String> {
    if name == "libNtve_gf_SetDialogItemCutscene" {
        return Some("UMS_FilmDialog".into());
    }
    let suffix = name.strip_prefix("Cutscene")?;
    matches!(
        suffix,
        "CreateNoPosition"
            | "CreateNew"
            | "Create"
            | "Pause"
            | "Play"
            | "PlayCutsceneRangeOverTime"
            | "SetTime"
            | "Stop"
            | "Show"
            | "SetGlobalFilter"
            | "SetFilter"
            | "RemoveFilter"
            | "GoToBookmark"
    )
    .then(|| format!("UMS_Film{suffix}"))
}

pub fn instrument(source: &str) -> Result<String, String> {
    if !source.contains("Cutscene") {
        return Ok(source.into());
    }
    // An editable XML fragment may stop inside an outer statement.
    let mut edits = vec![];
    let mut it = tokens(source).peekable();
    while let Some(t) = it.next() {
        let t = t.map_err(|e| e.to_string())?;
        if t.kind == Kind::Name
            && it
                .peek()
                .is_some_and(|tok| tok.as_ref().is_ok_and(|n| n.text == "("))
        {
            if let Some(alias) = replacement(t.text) {
                edits.push((t.start, t.end, alias));
            }
        }
    }
    patch(source, edits)
}

fn global(tree: &Syntax<'_>, i: usize, limit: usize, library: bool) -> bool {
    let ts = &tree.items;
    if i >= limit || ts[i].kind != Kind::Name {
        return false;
    }
    let name = ts[i].text;
    if !(name.starts_with("gv_") || library && name.starts_with("lib") && name.contains("_gv_")) {
        return false;
    }
    let mut at = i + 1;
    while at < limit {
        match ts[at].text {
            "." if at + 1 < limit && ts[at + 1].kind == Kind::Name => at += 2,
            "[" if tree.closes[at] > at + 1 => at = tree.closes[at] + 1,
            _ => return false,
        }
    }
    at == limit
}

pub fn needs_wait_module(source: &str) -> Result<bool, String> {
    if !source.contains("WaitForCutsceneToEnd") {
        return Ok(false);
    }
    let tree = Syntax::parse(source)?;
    let needed = tree.calls("WaitForCutsceneToEnd").any(|call| {
        if call.name != "WaitForCutsceneToEnd" || call.spans.len() != 1 {
            return false;
        }
        let first = call.index + 2;
        let last = call.after - 1;
        let items = &tree.items;
        global(&tree, first, last, true)
            || (first + 2 < last
                && matches!(
                    items[first].text,
                    "CutsceneLastCreated" | "CutsceneGetTriggerControl"
                )
                && items[first + 1].text == "("
                && tree.closes[first + 1] + 1 == last)
    });
    Ok(needed)
}

pub fn waits(actions: &str, dialog_only: bool) -> Result<String, String> {
    if !actions.contains("Cutscene") {
        return Ok(actions.into());
    }
    let tree = Syntax::parse(actions)?;
    let ts = &tree.items;
    let mut edits = vec![];
    let mut dialogs = HashSet::new();
    for call in tree.calls("Cutscene") {
        if call.name == "CutsceneGetTriggerControl" && call.spans.len() == 1 {
            dialogs.insert((call.start, call.end));
        }
        if !dialog_only && call.name == "CutsceneLastCreated" && call.after == call.index + 3 {
            edits.push((call.start, call.end, "UMS_FilmLast()".into()));
        }
    }
    for call in tree.calls("WaitForCutsceneToEnd") {
        if call.name != "WaitForCutsceneToEnd" || call.spans.len() != 1 {
            continue;
        }
        let first = call.index + 2;
        let last = call.after - 1;
        let direct = dialogs.contains(&call.spans[0]);
        let cursor = last == first + 3
            && ts[first].text == "CutsceneLastCreated"
            && ts[first + 1].text == "("
            && ts[first + 2].text == ")";
        if direct || !dialog_only && (cursor || global(&tree, first, last, true)) {
            edits.push((call.start, ts[call.index].end, "UMSW_EndFilm".into()));
        }
    }
    patch(actions, edits)
}

pub type Changes = (String, Vec<(usize, String)>);
pub fn campaign(code: &str, paths: &[Option<String>]) -> Result<Changes, String> {
    const NAME: &str = "libVoiC_gf_CampaignPlayCutscene2";
    if paths.is_empty() || !code.contains(NAME) {
        return Ok((code.into(), vec![]));
    }
    let tree = Syntax::parse(code)?;
    let ts = &tree.items;
    let view = ScalarText::new(code);
    let mut sites = vec![];
    for call in tree.calls(NAME) {
        if call.name != NAME
            || call.spans.len() != 3
            || ts.get(call.after).is_none_or(|t| t.text != ";")
        {
            continue;
        }
        let first = call.index + 2;
        let (a, b) = call.spans[0];
        let second = call.after - 5;
        if ts[second].text != ","
            || ts[second + 1].text != "true"
            || ts[second + 2].text != ","
            || ts[second + 3].text != "true"
        {
            continue;
        }
        if !(ts[first].kind == Kind::String && ts[first].end == b
            || global(&tree, first, second, false))
        {
            continue;
        }
        sites.push((call.start, ts[call.after].end, view.slice(a, b)));
    }
    if paths.len() != sites.len() {
        return Ok((code.into(), vec![]));
    }
    // Equal counts do not guarantee a one-to-one binding. Never claim one
    // action twice when an editor parameter was duplicated or is missing.
    let mut matched = HashMap::<usize, Vec<usize>>::new();
    for (node, path) in paths.iter().enumerate() {
        let Some(path) = path else {
            continue;
        };
        let literal = format!("\"{}\"", path.replace('\\', "\\\\"));
        let mut choices = sites.iter().enumerate().filter(|(_, (_, _, arg))| {
            if path.is_empty() {
                arg.starts_with("gv_")
            } else {
                *arg == literal
            }
        });
        if let Some((site, _)) = choices.next() {
            if choices.next().is_none() {
                matched.entry(site).or_default().push(node);
            }
        }
    }
    let mut changes = vec![];
    let mut edits = vec![];
    for (site, (start, end, arg)) in sites.into_iter().enumerate() {
        let Some([node]) = matched.get(&site).map(Vec::as_slice) else {
            continue;
        };
        let statement = format!("UMS_FilmCampaign({arg});");
        edits.push((start, end, statement.clone()));
        changes.push((*node, statement));
    }
    Ok((patch(code, edits)?, changes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wait_module_resolves_whitespace_and_library_fields_without_string_decoys() {
        for value in [
            "gv_movie[seat].clip",
            "libExample_gv_movie",
            "CutsceneLastCreated()",
            "CutsceneGetTriggerControl(item)",
        ] {
            let script = format!("void F(){{WaitForCutsceneToEnd /* pause */ ( {value} );}}");
            assert!(needs_wait_module(&script).unwrap());
        }
        let source =
            r#"void Run(){Log("WaitForCutsceneToEnd(gv_clip)"); WaitForCutsceneToEnd(unowned);} "#;
        assert!(!needs_wait_module(source).unwrap());
    }
    #[test]
    fn cursor_and_dialog_references_have_exact_argument_spans() {
        let source = r#"WaitForCutsceneToEnd(CutsceneGetTriggerControl(Next(3))); WaitForCutsceneToEnd(CutsceneLastCreated()); WaitForCutsceneToEnd(Other()); Print("CutsceneLastCreated()");"#;
        let s = waits(source, false).unwrap();
        assert_eq!(s.matches("UMSW_EndFilm(").count(), 2);
        assert!(
            s.contains("UMSW_EndFilm(UMS_FilmLast());")
                && s.contains("WaitForCutsceneToEnd(Other());")
        );
        assert_eq!(s.matches("Next(3)").count(), 1);
        assert!(s.ends_with("Print(\"CutsceneLastCreated()\");"));
    }
    #[test]
    fn metadata_never_claims_a_commented_call_or_same_site_twice() {
        let one = "libVoiC_gf_CampaignPlayCutscene2(\"A\",true,true);";
        let src = format!("/*\n{one}\n*/\n{one}");
        let a = Some("A".into());
        let (s, rows) = campaign(&src, std::slice::from_ref(&a)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(s, format!("/*\n{one}\n*/\nUMS_FilmCampaign(\"A\");"));
        let two = format!("{one}\n{}", one.replace("\"A\"", "\"B\""));
        assert_eq!(campaign(&two, &[a.clone(), a]).unwrap(), (two, vec![]));
    }
}
