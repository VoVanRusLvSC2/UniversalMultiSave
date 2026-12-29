//! Insert the camera helper only when every participating component has
//! a complete Recovery call-site projection. No partial edits on failure.
use super::hooks::Site;
use crate::{source::ScalarText, tokens};

pub fn native_header(code: &str) -> Option<usize> {
    let mut stream = tokens(code);
    let include = stream
        .find(|t| t.as_ref().is_ok_and(|v| v.text == "include"))?
        .ok()?;
    let name = stream.next()?.ok()?;
    if name.text != "\"TriggerLibs/NativeLib\"" {
        return None;
    }
    let view = ScalarText::new(code);
    let start = view.byte(include.start);
    let end = view.byte(name.end);
    if !code[..start].rsplit('\n').next()?.trim().is_empty() {
        return None;
    }
    let trailing = code[end..].split('\n').next()?;
    if !trailing.trim().is_empty() {
        return None;
    }
    Some(end + trailing.len())
}

pub fn instrument(source: &str, mut calls: Vec<Site>, anchor: Option<usize>) -> Option<String> {
    calls.sort();
    let mut result = String::new();
    let mut end = 0;
    if let Some(at) = anchor {
        result.push_str(source.get(..at)?);
        result.push('\n');
        result.push_str(galaxy!("CameraBounds49"));
        end = at;
    }
    let offsets = ScalarText::new(source);
    let len = source.chars().count();
    for (pos, _, name) in calls {
        if pos >= len || name != "CameraSetBounds" {
            return None;
        }
        let at = offsets.byte(pos);
        if at < end || !source[at..].starts_with(&name) {
            return None;
        }
        result.push_str(&source[end..at]);
        result.push_str("UMS49_CameraSetBounds");
        end = at + name.len();
    }
    result.push_str(&source[end..]);
    Some(result)
}
