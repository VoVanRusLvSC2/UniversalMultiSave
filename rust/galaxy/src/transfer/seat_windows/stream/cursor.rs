//! The native last-created slots are transient. A worker with a private
//! window and anonymous artwork uses the recorded owner and last allocation
//! for setters after resumption, including loops re-entered after a park.
use super::{native, paired_delimiters, positions, tokens, Stream, Words};
use crate::{calls::Syntax, source::ScalarText};
const PARENT: &str = "UMSO126_Window";
const CHILD: &str = "UMSO126_Item";
fn readers(w: Words, owner: &str, packed: bool) -> Result<Vec<(usize, usize, String)>, String> {
    let needle = format!("UMSO123_Open({owner});");
    let start = tokens(&needle)?;
    let positions = positions(w, &start).collect::<Vec<_>>();
    if positions.is_empty() {
        return Ok(vec![]);
    }
    if positions.len() != 1 {
        return Err(format!("Multiple cursor roots for {owner}"));
    }
    let at = positions[0];
    let pairs = paired_delimiters(w)?;
    let Some(open) = (0..at).rev().find(|&i| {
        w[i] == "{"
            && pairs[i] > at
            && i > 0
            && w[i - 1] == ")"
            && pairs[i - 1] > 0
            && w[pairs[i - 1] - 1].starts_with("UMSW_Run")
    }) else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for i in at + start.len()..pairs[open] {
        let op = native(w[i]);
        if op == "DialogCreate" {
            break;
        }
        if !matches!(
            op,
            "DialogControlLastCreated" | "DialogLastCreated" | PARENT | CHILD
        ) {
            continue;
        }
        if i < 2 || w[i - 1] != "(" || w.get(i + 1) != Some(&"(") {
            continue;
        }
        let setter = native(w[i - 2]);
        if !(setter.starts_with("DialogSet")
            || setter.starts_with("DialogControlSet")
            || setter.starts_with("libNtve_gf_SetDialogItem")
            || matches!(setter, "Fade" | "DialogControlFadeTransparency"))
        {
            continue;
        }
        let is_child = matches!(op, "DialogControlLastCreated" | CHILD);
        let expected = if is_child { CHILD } else { PARENT };
        let call = format!("{expected}({owner})");
        if packed && !w[i..].starts_with(&tokens(&call)?) {
            return Err(format!("Unbound worker cursor for {owner}"));
        }
        out.push((i, pairs[i + 1], call));
    }
    Ok(out)
}

pub fn install(frames: &mut String, streams: &mut [Stream]) -> Result<(), String> {
    if !streams.iter().any(Stream::simple_art) {
        return Ok(());
    }
    let syntax = Syntax::parse(frames)?;
    let words = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let source = ScalarText::new(frames);
    let mut edits = vec![];
    for s in streams.iter_mut().filter(|s| s.simple_art()) {
        let sites = readers(&words, &s.owner, false)?;
        s.cursors = sites.len();
        for (i, j, call) in sites {
            let from = source.slice(0, syntax.items[i].start).len();
            let to = source.slice(0, syntax.items[j].end).len();
            edits.push((from, to, call));
        }
    }
    edits.sort_unstable();
    for (from, to, call) in edits.into_iter().rev() {
        frames.replace_range(from..to, &call);
    }
    Ok(())
}
pub(super) fn verify(w: Words, s: &Stream) -> Result<(), String> {
    let n = if s.simple_art() {
        readers(w, &s.owner, true)?.len()
    } else {
        0
    };
    if n != s.cursors {
        return Err(format!("Changed resumed cursor count for {}", s.owner));
    }
    Ok(())
}
