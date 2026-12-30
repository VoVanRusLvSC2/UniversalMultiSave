//! Borrowed widget IDs are integers. Report conflicting typed uses from
//! the original handler, never infer a new owner or edit the author's call.
use super::Module;
use std::collections::BTreeMap;
use ums_galaxy::{calls::Syntax, transfer::registry::layout::declaration};

pub(super) fn diagnostics(module: &Module) -> BTreeMap<String, String> {
    let Some(external) = module.empty_ui["external"]
        .as_object()
        .filter(|e| !e.is_empty())
    else {
        return BTreeMap::new();
    };
    let mut notes = BTreeMap::new();
    for (name, src) in std::iter::once(("MapScript.galaxy", module.linking.marker_origin.as_str()))
        .chain(
            module
                .includes
                .iter()
                .map(|(n, s)| (n.as_str(), s.as_str())),
        )
    {
        for (field, role, location) in conflicts(name, src) {
            if external.get(&field).is_some_and(|kind| kind != role) {
                notes.entry(field).or_insert(location);
            }
        }
    }
    notes
}

fn conflicts(name: &str, source: &str) -> Vec<(String, &'static str, String)> {
    let mut output = Vec::new();
    let Ok(syntax) = Syntax::parse(source) else {
        return output;
    };
    for call in syntax.calls("") {
        // Only direct, single-receiver operations. Nested conversions and
        // variable indices have no guaranteed identity at this point.
        let role = match call.name.strip_prefix("UMSX_").unwrap_or(call.name) {
            "BoardDestroy" => "Board",
            "DialogDestroy" => "Dialog",
            "DialogControlDestroy" => "Control",
            _ => continue,
        };
        if call.spans.len() != 1 {
            continue;
        }
        let arg = &syntax.items[call.index + 2..call.after - 1];
        if arg.is_empty()
            || arg.iter().enumerate().any(|(i, t)| {
                if i % 2 == 0 {
                    t.kind != ums_galaxy::Kind::Name
                } else {
                    t.text != "."
                }
            })
        {
            continue;
        }
        let target = arg.iter().map(|t| t.text).collect::<String>();
        output.push((
            declaration(&target),
            role,
            format!(
                "{} expects {role} at {name} line {} in compiler input",
                call.name, call.line
            ),
        ));
    }
    output
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_direct_receivers_are_evidence() {
        let notes = super::conflicts(
            "lib.galaxy",
            r#"void init() {
            // DialogDestroy(missing);
            UMSX_BoardDestroy(settings.window);
            DialogDestroy(ids[3]);
            DialogControlDestroy(lookup(settings.window));
            string s="BoardDestroy(control)";
        }"#,
        );
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].0, "settings.window");
        assert_eq!(notes[0].1, "Board");
        assert!(notes[0].2.contains("lib.galaxy line 3"));
    }
}
