//! Insert the camera helper only when every participating component has
//! a complete Recovery call-site projection. No partial edits on failure.
use super::hooks::Site;
use crate::source::ScalarText;

pub fn native_header(code: &str) -> Option<usize> {
    super::anchors::include_end(code, true)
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
