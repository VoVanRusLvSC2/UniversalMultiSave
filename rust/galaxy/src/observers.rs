//! Observe direct calls from complete scripts or editor fragments. A fallback
//! may finish an enclosing block, but must never complete the call itself.
use crate::{
    effects::{self, Site as Call},
    recovery::{Error, Site},
    source::ScalarText,
    tokens,
};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::sync::LazyLock;

pub mod catalog;

pub const API: &str = "A55E0401";
pub const SCRIPT_ONLY: &[&str] = &["SoundAttachUnit", "SoundStop", "SoundStopAllTriggerSounds"];
pub fn targets() -> impl Iterator<Item = &'static str> {
    catalog::GUI
        .iter()
        .map(|x| x.0)
        .chain(SCRIPT_ONLY.iter().copied())
}
pub(crate) static TARGETS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| targets().collect());

pub fn adapter_id(name: &str) -> String {
    let mut hash = crc32fast::Hasher::new();
    hash.update(b"UMS:FunctionDefobserve30/");
    hash.update(name.as_bytes());
    format!("{:08X}", hash.finalize())
}

fn braces(text: &str) -> Result<(usize, usize), String> {
    let (mut missing, mut depth) = (0, 0);
    for token in tokens(text) {
        match token.map_err(|e| e.to_string())?.text {
            "{" => depth += 1,
            "}" if depth == 0 => missing += 1,
            "}" => depth -= 1,
            _ => {}
        }
    }
    Ok((missing, depth))
}

/// The callback is a Recovery direct-call query with local shadowing enabled.
/// Reject stale offsets and overlapping occurrences before emitting any edits.
pub fn sites<E>(
    text: &str,
    wanted: &HashSet<String>,
    mut query: impl FnMut(&str) -> Result<Option<Vec<Site>>, E>,
) -> Result<Vec<Site>, Error<E>> {
    if !wanted.iter().any(|name| text.contains(name)) {
        return Ok(vec![]);
    }
    const PREFIX: &str = "void UMSFragment(){\n";
    for attempt in 0..4 {
        let wrapped;
        let (fragment, offset) = match attempt {
            0 => (text, 0),
            1 | 2 => {
                let terminator = if attempt == 1 { "" } else { ";" };
                wrapped = format!("{PREFIX}{text}{terminator}\n}}");
                (wrapped.as_str(), PREFIX.len())
            }
            _ => {
                let (left, right) = braces(text).map_err(Error::Invalid)?;
                if left + right == 0 {
                    break;
                }
                wrapped = format!(
                    "{PREFIX}{}\n{text}\n{}",
                    "{".repeat(left),
                    "}".repeat(right + 1)
                );
                (wrapped.as_str(), PREFIX.len() + left + 1)
            }
        };
        let Some(mut rows) = query(fragment).map_err(Error::Host)? else {
            continue;
        };
        if rows.is_empty() {
            return Ok(rows);
        }
        rows.sort_unstable();
        let size = text.chars().count();
        let original = ScalarText::new(text);
        let mut last = offset;
        for (start, end, name) in &mut rows {
            if *start < last
                || *start >= *end
                || *end > size + offset
                || !wanted.contains(name)
                || original.slice(*start - offset, *end - offset) != name
            {
                return Err(Error::Invalid(format!(
                    "Recovery observer range mismatch for {name}"
                )));
            }
            last = *end;
            *start -= offset;
            *end -= offset;
        }
        return Ok(rows);
    }
    // A GUI fragment can be incomplete. The assembled map still gets audited.
    Ok(vec![])
}

pub fn route(text: &str, sites: &[Site]) -> Result<String, String> {
    if sites.is_empty() {
        return Ok(text.to_owned());
    }
    let original = ScalarText::new(text);
    let mut result = String::with_capacity(text.len() + 5 * sites.len());
    let mut last = 0;
    let size = text.chars().count();
    for (start, end, name) in sites {
        if *start < last || *start >= *end || *end > size || original.slice(*start, *end) != name {
            return Err(format!("Invalid observer edit for {name}"));
        }
        result.push_str(original.slice(last, *start));
        result.push_str("UMSX_");
        result.push_str(name);
        last = *end;
    }
    result.push_str(original.slice(last, size));
    Ok(result)
}

pub fn has_targets(text: &str) -> bool {
    let mut target = false;
    for token in tokens(text) {
        // A lexical error needs the full diagnostic pass.
        let Ok(t) = token else {
            return true;
        };
        if target && t.text == "(" {
            return true;
        }
        target = TARGETS.contains(t.text);
    }
    false
}

pub type Body = (String, Vec<Call>);
pub type Original = (String, String, Vec<Call>, Vec<Call>);
pub type Generated = (String, String, Vec<Call>);

pub fn report(definitions: &[Body]) -> String {
    let mut counts = BTreeMap::new();
    for (owner, calls) in definitions {
        if ["UMS", "libA55E0401_", "ums_"]
            .iter()
            .any(|p| owner.starts_with(p))
        {
            continue;
        }
        for (name, _) in calls {
            if TARGETS.contains(name.as_str()) {
                *counts.entry(name).or_insert(0) += 1;
            }
        }
    }
    let mut text = String::new();
    for (name, n) in counts {
        writeln!(
            text,
            "ActionSite\t{n}\t{name}\tSource sites before expansion"
        )
        .unwrap();
    }
    text
}

fn property(name: &str) -> &'static str {
    if !TARGETS.contains(name) {
        "No dedicated property adapter"
    } else if name.contains("SetPropertyAs") {
        "Typed setter intercepted, coverage depends on property ID"
    } else {
        "Adapter target, requires a registered live control"
    }
}

pub fn audit(
    original: &[Original],
    generated: &[Generated],
    libraries: &HashSet<String>,
) -> String {
    let local: HashSet<_> = original.iter().map(|(_, n, _, _)| n).collect();
    let graph = original
        .iter()
        .map(|(_, n, c, w)| {
            (
                n.clone(),
                c.iter().map(|x| x.0.clone()).collect(),
                !w.is_empty(),
            )
        })
        .collect::<Vec<_>>();
    let waits = effects::suspending(&graph);
    let mut text = String::new();
    for (path, owner, calls, direct) in original {
        for call @ (name, line) in calls {
            let kind = if local.contains(name) {
                "MapFunction"
            } else if TARGETS.contains(name.as_str()) {
                "AdapterTarget"
            } else if libraries.contains(name) {
                "Dependency"
            } else {
                "DirectCall"
            };
            if name.starts_with("libNtve_gf_SetDialogItem") || name.starts_with("DialogControlSet")
            {
                writeln!(
                    text,
                    "PropertySite\t{path}:{line}\t{owner} -> {name}\t{}",
                    property(name)
                )
                .unwrap();
            }
            write!(text, "GalaxyCall\t{path}:{line}\t{owner} -> {name}\t{kind}").unwrap();
            if waits.contains(name) || direct.contains(call) {
                text.push_str(" / may suspend");
            }
            if name.starts_with("DialogControlGetPropertyAs") {
                text.push_str(" / check property availability");
            }
            text.push('\n');
        }
    }
    for (path, owner, calls) in generated {
        if owner.starts_with("UMSX_") || owner.starts_with("libA55E0401_") {
            continue;
        }
        for (name, line) in calls {
            if TARGETS.contains(name.as_str()) {
                writeln!(text,"AdapterBypass\t{path}:{line}\t{owner} -> {name}\tRaw call remains in generated Galaxy, review manually").unwrap();
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_injective_and_only_native_calls_are_candidates() {
        let ids = catalog::GUI.iter().map(|x| x.1).collect::<HashSet<_>>();
        let adapters = targets().map(adapter_id).collect::<HashSet<_>>();
        assert_eq!(ids.len(), catalog::GUI.len());
        assert_eq!(adapters.len(), catalog::GUI.len() + SCRIPT_ONLY.len());
        assert_eq!(TARGETS.len(), adapters.len());
        assert!(!has_targets(
            "/* TimerStart() */ string s=\"TimerStart()\";"
        ));
        assert!(has_targets("TimerStart /* across comments */ (x);"));
    }
    #[test]
    fn fragment_spans_are_relative_to_real_unicode_source() {
        let text = "} /*🟢*/TimerStart(x);";
        let wanted = HashSet::from(["TimerStart".into()]);
        let mut count = 0;
        let result = sites(text, &wanted, |wrapped| {
            count += 1;
            if count != 4 {
                return Ok::<_, ()>(None);
            }
            let start = wrapped[..wrapped.find("TimerStart").unwrap()]
                .chars()
                .count();
            Ok(Some(vec![(start, start + 10, "TimerStart".into())]))
        })
        .ok()
        .unwrap();
        assert_eq!(route(text, &result).unwrap(), "} /*🟢*/UMSX_TimerStart(x);");
        assert!(sites(text, &wanted, |_| Ok::<_, ()>(Some(vec![(
            1,
            usize::MAX,
            "TimerStart".into()
        )])))
        .is_err());
        assert!(route(text, &[result[0].clone(), result[0].clone()]).is_err());
    }
    #[test]
    fn audit_keeps_shadowing_and_cross_file_waits() {
        let original = vec![
            (
                "a".into(),
                "TimerStart".into(),
                vec![("Wait".into(), 4)],
                vec![("Wait".into(), 4)],
            ),
            (
                "b".into(),
                "Caller".into(),
                vec![("TimerStart".into(), 9)],
                vec![],
            ),
        ];
        let report = audit(&original, &[], &HashSet::new());
        assert!(report.contains("b:9\tCaller -> TimerStart\tMapFunction / may suspend\n"));
    }
}
