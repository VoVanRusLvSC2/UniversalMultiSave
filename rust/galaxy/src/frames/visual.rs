//! Preserve visual wait targets across suspension. Recreate only controls
//! whose constructor and ordered mutations were established by Recovery.
use super::registrations::patch;
use crate::{
    calls::Syntax,
    source::ScalarText,
    templates::{fill, sections},
};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};
pub mod hooks;
mod portrait_tail;
pub mod sequence;

pub fn sequence_candidate(actions: &str) -> bool {
    actions.contains("libNtve_gf_CreateDialogItemImage(")
        && actions.contains("UMSL47_DialogControlLastCreated()")
}

static TEMPLATES: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("FrameVisualWait")));
fn render(part: &str, values: &[(&str, &str)]) -> String {
    fill(TEMPLATES[part], values)
}

fn positive_literal(s: &str) -> bool {
    let (whole, frac) = s.split_once('.').unwrap_or((s, "0"));
    !whole.is_empty()
        && !frac.is_empty()
        && [whole, frac]
            .iter()
            .all(|n| n.bytes().all(|b| b.is_ascii_digit()))
        && s.bytes().any(|b| matches!(b, b'1'..=b'9'))
}

/// Splitting a blocking statement into two statements is safe only inside
/// the same block. In particular, never inject a wait after an unbraced if.
pub fn lower_fades(source: &str) -> Result<String, String> {
    if !source.contains("CinematicFade") {
        return Ok(source.into());
    }
    let script = Syntax::parse(source)?;
    let view = ScalarText::new(source);
    let mut edits = vec![];
    let ts = &script.items;
    for call in script.calls("CinematicFade") {
        if call.name != "CinematicFade"
            || call.spans.len() != 6
            || (call.index > 0 && !matches!(ts[call.index - 1].text, ";" | "{" | "}" | ":"))
        {
            continue;
        }
        let Some(stop) = ts.get(call.after).filter(|t| t.text == ";") else {
            continue;
        };
        let arg = |i: usize| view.slice(call.spans[i].0, call.spans[i].1);
        if arg(5) != "true" || !positive_literal(arg(1)) {
            continue;
        }
        let before = &source[..view.byte(call.start)];
        let indent = before
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim_end_matches('\r');
        let indent = if indent.trim().is_empty() { indent } else { "" };
        // Edit only the boolean token. Preserve comments, nested expressions,
        // quoted delimiters and author formatting in every other argument.
        edits.push((call.spans[5].0, call.spans[5].1, "false".into()));
        let wait = render("fade", &[("duration", arg(1))]);
        edits.push((stop.end, stop.end, format!("\n{indent}{wait}")));
    }
    patch(source, edits)
}

pub fn scroll(source: &str, pre: &str, rows: Vec<Vec<usize>>) -> Result<(String, String), String> {
    if rows.is_empty() {
        return Ok((source.into(), pre.into()));
    }
    let mut decl = pre.to_owned();
    let mut edits = vec![];
    let script = Syntax::parse(source)?;
    let view = ScalarText::new(source);
    for row in rows {
        let Some((&start, refs)) = row.split_first() else {
            return Err("Missing scroll loop".into());
        };
        let prefix = &source[..view.byte(start)];
        let indent = prefix.rsplit('\n').next().unwrap_or("");
        let at = if indent.trim().is_empty() {
            start - indent.chars().count()
        } else {
            start
        };
        let name = format!("uwScrollControl{at}");
        if source.contains(&name) || decl.contains(&name) {
            continue;
        }
        let mut changes = vec![];
        for pos in refs {
            let i = script
                .items
                .binary_search_by_key(pos, |t| t.start)
                .map_err(|_| "Missing scroll target")?;
            let ts = script
                .items
                .get(i..i + 3)
                .ok_or("Incomplete scroll target")?;
            if ts[0].text != "DialogControlLastCreated" || ts[1].text != "(" || ts[2].text != ")" {
                return Err("Scroll target changed after analysis".into());
            }
            for (i, t) in ts.iter().enumerate() {
                changes.push((
                    t.start,
                    t.end,
                    if i == 0 { name.clone() } else { String::new() },
                ));
            }
        }
        let params = [("name", name.as_str())];
        decl.push_str(&format!("\n{}\n", render("scroll", &params)));
        edits.push((at, at, render("scrollCapture", &params) + "\n"));
        edits.extend(changes);
    }
    Ok((patch(source, edits)?, decl))
}

pub fn portrait(text: &str, names: &[String], decl: &str) -> Result<(String, String), String> {
    let source = text
        .strip_prefix("bool Test(){\n")
        .and_then(|s| s.strip_suffix("\n}"))
        .ok_or("Invalid portrait wrapper")?;
    let mut unique = HashSet::new();
    let mut out = decl.to_owned();
    for name in names {
        if !unique.insert(name) {
            return Err("multiple portrait waits on one line".into());
        }
        out.push('\n');
        out.push_str(&render("scroll", &[("name", name)]));
    }
    portrait_tail::pin(source, names, out)
}

fn retire(key: &str, claim: &str) -> String {
    let guard = if claim.is_empty() {
        String::new()
    } else {
        render("guard", &[("claim", claim), ("key", key)]) + " "
    };
    render("retire", &[("key", key), ("guard", &guard)])
}

type Image = (usize, String);
type Phase = (usize, Vec<String>);
pub type Transient = (String, Vec<String>, Vec<Image>, Vec<Phase>, String);

pub fn transient(
    source: &str,
    (key, init, images, phases, claim): Transient,
) -> Result<(String, Vec<String>), String> {
    let mut lines: Vec<_> = source.lines().map(String::from).collect();
    let mut replay = vec![
        TEMPLATES["transient"].into(),
        format!("    {}", retire(&key, &claim)),
    ];
    replay.extend(init.iter().map(|stmt| format!("    {stmt}")));
    for (i, (line, stmt)) in images.into_iter().enumerate() {
        let text = lines
            .get_mut(line.wrapping_sub(1))
            .filter(|s| s.trim() == stmt)
            .ok_or("ambiguous image variant")?;
        let step = (i + 1).to_string();
        let args = [("phase", step.as_str()), ("stmt", &stmt)];
        text.push('\n');
        text.push_str(&render("image", &args));
        replay.push(render("imageReplay", &args));
    }
    for (i, (line, ops)) in phases.iter().enumerate() {
        let text = lines
            .get_mut(line.wrapping_sub(1))
            .filter(|s| s.trim().starts_with("Wait("))
            .ok_or("ambiguous panel suspension")?;
        let step = (i + 1).to_string();
        *text = render("park", &[("phase", &step), ("stmt", text)]);
        if !ops.is_empty() && i + 1 < phases.len() {
            replay.push(render(
                "phaseReplay",
                &[("phase", &step), ("stmt", &ops.join(" "))],
            ));
        }
    }
    replay.push("}".into());
    Ok((lines.join("\n"), replay))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fade_lowering_respects_control_flow_and_comments() {
        let fade = r#"CinematicFade(false,1.25,0,Color(1,2,3),0.0,/* hold */true);"#;
        let input = format!("// {fade}\n  {fade} // tail\nif(active)\n{fade}");
        let out = lower_fades(&input).unwrap();
        assert_eq!(
            out,
            format!(
                "// {fade}\n  {}\n  Wait(1.25, c_timeGame); // tail\nif(active)\n{fade}",
                fade.replace("true", "false")
            )
        );
        for arg in ["0", "0.0", "-1", "Pick()", "0.2+0.4"] {
            let text = fade.replace("1.25", arg);
            assert_eq!(lower_fades(&text).unwrap(), text);
        }
    }
    #[test]
    fn transient_checks_source_before_capturing_parked_slots() {
        let plan = (
            "gv_panel".to_string(),
            vec!["init();".to_string()],
            vec![(1, "img();".to_string())],
            vec![(2, vec!["resize();".to_string()]), (3, vec![])],
            String::new(),
        );
        assert!(transient("other();\nWait();\nWait();", plan.clone()).is_err());
        let (fresh, replay) = transient("img();\nWait();\nWait();", plan).unwrap();
        assert_eq!(fresh.matches("uwPanel47Phase=0;").count(), 2);
        assert!(replay
            .iter()
            .any(|r| r == "    if (uwPanel47Phase>1) { resize(); }"));
    }
}
