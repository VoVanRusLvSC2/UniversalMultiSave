//! Recovery pins the portrait wait and its immediate actor operations. A
//! helper inlined into the worker can still return the portrait *after* a
//! render setter, then attach siblings to the previously created window.
//! Track those two engine cursors separately. A child constructor consumes
//! the old window and replaces only the control cursor.
use super::{patch, render};
use crate::{calls::Syntax, Kind};

fn child(name: &str) -> bool {
    matches!(
        name,
        "DialogControlCreate"
            | "libNtve_gf_CreateDialogItemImage"
            | "libNtve_gf_CreateDialogItemLabel"
            | "libNtve_gf_CreateDialogItemButton"
    )
}

fn preserves(name: &str) -> bool {
    matches!(
        name,
        "if" | "ActorSend"
            | "ActorFromDialogControl"
            | "PortraitGetTriggerControl"
            | "PortraitSetTeamColor"
            | "libNtve_gf_ConvertPlayerColorToColor"
            | "PlayerGetColorIndex"
            | "libNtve_gf_SetDialogItemRenderType"
            | "DialogControlSetVisible"
            | "DialogControlSetPosition"
            | "DialogControlSetSize"
            | "libNtve_gf_SetDialogItemStyle"
            | "PlayerGroupAll"
            | "PlayerGroupSingle"
            | "PlayerGetPropertyInt"
            | "StringToText"
            | "StringExternal"
            | "IntToText"
            | "FixedToText"
            | "Color"
            | "ColorWithAlpha"
    )
}

// A branch is transparent only if all of its paths preserve both cursors.
// Never carry a binding out of the wait's block or across a loop backedge.
fn sibling(syntax: &Syntax<'_>, start: usize) -> Option<usize> {
    let ts = &syntax.items;
    let mut i = start;
    if ts.get(i)?.text == "else" {
        i += 1;
    }
    if ts.get(i)?.text == "if" {
        if ts.get(i + 1)?.text != "(" {
            return None;
        }
        i = syntax.closes[i + 1] + 1;
    }
    if i != start {
        return (ts.get(i)?.text == "{").then(|| syntax.closes[i] + 1);
    }
    loop {
        match ts.get(i)?.text {
            ";" => return Some(i + 1),
            "{" | "}" | "case" | "default" | "break" | "continue" | "do" | "for" | "while"
            | "switch" => return None,
            _ => i += 1,
        }
    }
}

pub(super) fn pin(
    source: &str,
    names: &[String],
    mut decl: String,
) -> Result<(String, String), String> {
    if names.is_empty() {
        return Ok((source.to_owned(), decl));
    }
    let syntax = Syntax::parse(source)?;
    let ts = &syntax.items;
    let mut edits = vec![];
    for wait in syntax.calls("PortraitWaitForLoad") {
        let start = wait.index;
        let Some(stream) = ts.get(start..start + 8) else {
            continue;
        };
        let control = stream[4].text;
        if !stream.iter().map(|t| t.text).eq([
            "PortraitWaitForLoad",
            "(",
            "PortraitGetTriggerControl",
            "(",
            control,
            ")",
            ")",
            ";",
        ]) || !names.iter().any(|n| n == control)
        {
            continue;
        }
        let Some(suffix) = control.strip_prefix("uwPortrait47C") else {
            continue;
        };
        let dialog = format!("uwPortrait47D{suffix}");
        let mut need_window = false;
        let mut original_child = true;
        let mut cursor = wait.after + 1;
        'siblings: while let Some(end) = sibling(&syntax, cursor) {
            let mut reads = Vec::new();
            let mut creates = false;
            for k in cursor..end - 1 {
                if ts[k].kind != Kind::Name || ts[k + 1].text != "(" {
                    continue;
                }
                let op = ts[k].text;
                if matches!(op, "DialogLastCreated" | "DialogControlLastCreated") {
                    if syntax.closes[k + 1] != k + 2 {
                        break 'siblings;
                    }
                    if op == "DialogLastCreated" || original_child {
                        reads.push((k, op == "DialogLastCreated"));
                    }
                    continue;
                }
                let op = op.strip_prefix("UMSX_").unwrap_or(op);
                if child(op) && k == cursor && syntax.closes[k + 1] + 2 == end {
                    creates = true;
                } else if !preserves(op) {
                    break 'siblings;
                }
            }
            // Commit a statement only after checking every nested argument.
            for (k, window) in reads {
                need_window |= window;
                let local = if window { dialog.as_str() } else { control };
                // Delete only the two parens, preserving any comments in them.
                for (offset, token) in ts[k..k + 3].iter().enumerate() {
                    edits.push((
                        token.start,
                        token.end,
                        if offset == 0 {
                            local.to_string()
                        } else {
                            String::new()
                        },
                    ));
                }
            }
            original_child &= !creates;
            cursor = end;
        }
        if need_window && !names.contains(&dialog) {
            decl.push('\n');
            decl.push_str(&render("scroll", &[("name", &dialog)]));
            edits.push((
                wait.start,
                wait.start,
                format!("{dialog}=DialogLastCreated();\n"),
            ));
        }
    }
    Ok((patch(source, edits)?, decl))
}

#[cfg(test)]
mod tests {
    use super::super::portrait;
    fn run(tail: &str) -> (String, String) {
        let text=format!("bool Test(){{\nuwPortrait47C7=DialogControlLastCreated();\nPortraitWaitForLoad(PortraitGetTriggerControl(uwPortrait47C7));\n{tail}\n}}");
        portrait(&text, &["uwPortrait47C7".into()], "").unwrap()
    }

    #[test]
    fn inlined_return_and_siblings_after_render() {
        let (body, decl) = run(
            r#"if (model=="Ghost") { ActorSend(ActorFromDialogControl(uwPortrait47C7),"DialogLastCreated()"); }
else { ActorSend(ActorFromDialogControl(uwPortrait47C7),"other"); }
PortraitSetTeamColor(PortraitGetTriggerControl(uwPortrait47C7),libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex(p,false)));
UMSX_libNtve_gf_SetDialogItemRenderType(DialogControlLastCreated(),c_triggerRenderTypeLDR,PlayerGroupAll());
result=DialogControlLastCreated(/* 🎨 */);
seats[p].icon=result;
DialogControlSetVisible(seats[p].icon,PlayerGroupAll(),false);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),80,40,anchor,0,0,StringToText(""),"frame",kind,false,Color(1,2,3),blend);
UMSX_libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),80,40,anchor,0,0,IntToText(PlayerGetPropertyInt(p,prop)),Color(1,2,3),false,0.0);
seats[p].label=DialogControlLastCreated();
DialogCreate(100,100,anchor,0,0,false);
other=DialogLastCreated();"#,
        );
        assert!(body.contains("SetDialogItemRenderType(uwPortrait47C7,"));
        assert!(body.contains("result=uwPortrait47C7/* 🎨 */;"));
        assert!(body.contains("\"DialogLastCreated()\""));
        assert_eq!(body.matches("(uwPortrait47D7,").count(), 2);
        assert!(body.contains("uwPortrait47D7=DialogLastCreated();\nPortraitWaitForLoad"));
        assert!(body.contains("label=DialogControlLastCreated();"));
        assert!(body.ends_with("other=DialogLastCreated();"));
        assert_eq!(decl.matches("int ").count(), 2);
    }

    #[test]
    fn unknown_effect_or_ambiguous_path_ends_proof() {
        for stop in [
            "Unknown();",
            "Wait(1,c_timeGame);",
            "if (p) { DialogControlCreate(parent,kind); }",
            "DialogControlCreate(DialogLastCreated(),ComputeKind());",
            "while (ok) { Next(); }",
            "DialogDestroy(d);",
        ] {
            let tail =
                format!("{stop}\nresult=DialogControlLastCreated();\nparent=DialogLastCreated();");
            let (out, decl) = run(&tail);
            assert!(out.ends_with(&tail), "{stop}");
            assert_eq!(decl.matches("int ").count(), 1);
        }
    }

    #[test]
    fn reuse_existing_window_and_do_not_escape_wait_block() {
        let source="bool Test(){\nif(active){uwPortrait47C2=DialogControlLastCreated();\nuwPortrait47D2=DialogLastCreated();\nPortraitWaitForLoad(PortraitGetTriggerControl(uwPortrait47C2));\nDialogControlCreate(DialogLastCreated(),kind);}\nafter=DialogLastCreated();\n}";
        let (out, decl) = portrait(
            source,
            &["uwPortrait47C2".into(), "uwPortrait47D2".into()],
            "",
        )
        .unwrap();
        assert_eq!(out.matches("uwPortrait47D2=").count(), 1);
        assert_eq!(decl.matches("int uwPortrait47D2;").count(), 1);
        assert!(out.contains("DialogControlCreate(uwPortrait47D2,kind)"));
        assert!(out.ends_with("after=DialogLastCreated();"));
    }
}
