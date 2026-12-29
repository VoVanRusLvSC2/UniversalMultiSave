//! Insert hooks at direct Recovery call sites. Positions here are Unicode
//! scalars, never byte indices or the original JavaScript UTF-16 offsets.
use crate::{source::ScalarText, transfer::Names};
use std::collections::HashSet;
pub const HOOKS: [&str; 8] = [
    "VisRevealerCreate",
    "VisRevealerEnable",
    "VisRevealerDestroy",
    "VisRevealerLastCreated",
    "DataTableSetRevealer",
    "RegionEntireMap",
    "RegionCircle",
    "RegionRect",
];
pub type Site = (usize, usize, String);

pub fn observe(
    source: &str,
    mut calls: Vec<Site>,
    playable: &HashSet<usize>,
    timed: Vec<Site>,
) -> Option<String> {
    calls.extend(timed);
    if calls.is_empty() {
        return Some(source.into());
    }
    calls.sort();
    let scalar = ScalarText::new(source);
    let len = source.chars().count();
    let mut end = 0;
    let mut out = String::with_capacity(source.len());
    let mut prior = None;
    for (offset, _, name) in calls {
        if offset >= len || prior == Some(offset) {
            return None;
        }
        prior = Some(offset);
        let at = scalar.byte(offset);
        if at < end {
            return None;
        }
        out.push_str(&source[end..at]);
        let rest = &source[at..];
        if rest.starts_with("VisRevealArea") {
            out.push_str(if name == "RegionPlayableMap" {
                "UMSR50_RevealPlayable"
            } else {
                "UMSR50_Reveal"
            });
            end = at + "VisRevealArea".len();
        } else if HOOKS.contains(&name.as_str()) && rest.starts_with(&name) {
            out.push_str("UMSR47_");
            end = at;
            if playable.contains(&offset) {
                if name != "VisRevealerCreate" {
                    return None;
                }
                out.push_str("CreatePlayableVision");
                end += name.len();
            }
        } else {
            return None;
        }
    }
    out.push_str(&source[end..]);
    Some(out)
}

pub fn release(source: &str) -> Result<String, String> {
    const NATIVE: &str = "        VisRevealerDestroy(h);";
    if source.matches(NATIVE).count() != 1 {
        return Err("Expected exactly one releaser".into());
    }
    Ok(source.replace(
        NATIVE,
        &format!("        if (slot>0) {{ UMSR50_RememberRelease(h); }}\n{NATIVE}"),
    ))
}

pub fn reserved(text: &str) -> Names {
    text.split(|c: char| c != '_' && !c.is_alphanumeric())
        .filter(|s| {
            ["UMSR47_", "umsr47", "UMSR50_", "umsr50"]
                .iter()
                .any(|prefix| s.len() > prefix.len() && s.starts_with(prefix))
        })
        .map(str::to_string)
        .collect()
}
