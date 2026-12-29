//! Shared templates used by worker and checkpoint emitters.
use std::collections::HashMap;
macro_rules! galaxy {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/ums_scenario/galaxy/",
            $name,
            ".galaxy"
        ))
    };
}

pub(crate) fn sections(source: &'static str) -> HashMap<&'static str, &'static str> {
    let mut parts = HashMap::new();
    for section in source.split("\n// @").skip(1) {
        let (key, body) = section.split_once('\n').expect("section without body");
        assert!(
            parts.insert(key, body.trim_end_matches('\n')).is_none(),
            "duplicate section {key}"
        );
    }
    parts
}

/// Expand only markers in the original template. User strings may contain
/// words like "$run" and must never be treated as another template.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut parts = template.split('$');
    let mut out = String::from(parts.next().unwrap());
    for tail in parts {
        let (value, rest) = values
            .iter()
            .find_map(|(key, value)| tail.strip_prefix(key).map(|rest| (*value, rest)))
            .expect("missing entry marker");
        out.push_str(value);
        out.push_str(rest);
    }
    out
}

// Legacy Galaxy files use @param. Replace markers once, before inserting any
// authored string. In particular names like "@factory" are legitimate keys.
pub(crate) fn render(template: &str, values: &[(&str, &str)]) -> String {
    fill(&template.replace('@', "$"), values)
}
