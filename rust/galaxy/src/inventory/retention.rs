//! Validate GUI lifetime changes against the calls in the exported Galaxy.
//! Substitute only the callee. Array indices may contain effectful expressions.
use crate::{
    frames::{gui::Edit, registrations::patch, scroll::Function},
    source::ScalarText,
    tokens,
};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Dialog,
    Control,
}
impl Target {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Dialog => "Dialog",
            Self::Control => "DialogControl",
        }
    }
    pub fn native(&self) -> &'static str {
        match self {
            Self::Dialog => "DialogDestroy",
            Self::Control => "DialogControlDestroy",
        }
    }
    fn template(&self) -> &'static str {
        match self {
            Self::Dialog => galaxy!("RetainDialog"),
            Self::Control => galaxy!("RetainDialogControl"),
        }
    }
}
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub kept: usize,
    pub local: usize,
    pub scenes: usize,
}
pub type Call = (usize, usize, String, usize);

pub fn guard_all(
    source: &str,
    checks: &[(Target, Counts)],
    libraries: &[String],
    functions: &[Function],
    calls: &[Call],
) -> Result<String, String> {
    let mut edits = Vec::new();
    for (target, counts) in checks {
        edits.extend(lifetime_edits(
            source, *target, counts, libraries, functions, calls,
        )?);
    }
    patch(source, edits)
}

#[cfg(test)]
fn guard(
    source: &str,
    target: Target,
    expected: Counts,
    libraries: &[String],
    functions: &[Function],
    calls: &[Call],
) -> Result<String, String> {
    guard_all(source, &[(target, expected)], libraries, functions, calls)
}

fn lifetime_edits(
    source: &str,
    target: Target,
    expected: &Counts,
    libraries: &[String],
    functions: &[Function],
    calls: &[Call],
) -> Result<Vec<Edit>, String> {
    let kind = target.name();
    let callee = target.native();
    let view = ScalarText::new(source);
    let len = source.chars().count();
    let excluded: Vec<_> = functions
        .iter()
        .filter(|(_, _, name)| {
            libraries
                .iter()
                .any(|id| name.starts_with(&format!("lib{id}_")))
        })
        .collect();
    let scenes: HashSet<_> = calls
        .iter()
        .filter(|(_, _, name, n)| name == "CutsceneGetTriggerControl" && *n == 1)
        .map(|(start, end, _, _)| (*start, *end))
        .collect();
    let mut found = Counts::default();
    let mut edits: Vec<Edit> = vec![];
    for &(start, end, ref name, argc) in calls {
        if name != callee || argc != 1 || excluded.iter().any(|&&(a, b, _)| a <= start && start < b)
        {
            continue;
        }
        let error = || format!("Invalid {kind} destroy span at {start}");
        if start >= end || end > len {
            return Err(error());
        }
        let expression = view.slice(start, end);
        let parts = tokens(expression)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        if parts.len() < 4
            || parts[0].start != 0
            || parts[0].text != callee
            || parts[1].text != "("
            || parts.last().unwrap().text != ")"
        {
            return Err(error());
        }
        let first = parts[2].text;
        if first.starts_with("lp_") || first.starts_with("lv_") {
            found.local += 1;
            continue;
        }
        let span = (start + parts[2].start, start + parts[parts.len() - 2].end);
        if target == Target::Control && scenes.contains(&span) {
            found.scenes += 1;
        } else if !(first.starts_with("gv_")
            || (matches!(
                first,
                "EventDialogControl" | "DialogControlLastCreated" | "DialogLastCreated"
            ) && parts[3].text == "("))
        {
            continue;
        }
        edits.push((start, start + callee.len(), format!("UMSL47_Hide{kind}")));
        found.kept += 1;
    }
    if &found != expected {
        return Err(format!("Unexpected {kind} destroy sites in Recovery AST"));
    }
    let Some(first) = edits.iter().map(|e| e.0).min() else {
        return Ok(edits);
    };
    let owner = functions
        .iter()
        .find(|(pos, end, _)| *pos < first && first < *end)
        .ok_or_else(|| format!("Unowned {kind} lifetime change"))?
        .0;
    // Worker lowering can move the first call above the original owner.
    let earliest = functions
        .iter()
        .filter(|(_, _, n)| n.starts_with("gt_") && n.ends_with("_Func"))
        .map(|f| f.0)
        .min()
        .unwrap_or(owner);
    let at = view
        .slice(0, owner.min(earliest))
        .chars()
        .enumerate()
        .filter_map(|(i, ch)| (ch == '\n').then_some(i + 1))
        .last()
        .unwrap_or(0);
    edits.push((
        at,
        at,
        format!("{}\n", target.template().replace("\r\n", "\n")),
    ));
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_evaluation_and_exact_agreement() {
        let text = "// 🚀\nvoid Draw(){DialogDestroy( /*which*/ gv_buttons[Next()].root );}";
        let start = text.split_once("DialogDestroy").unwrap().0.chars().count();
        let calls = [(start, text.chars().count() - 2, "DialogDestroy".into(), 1)];
        let f = [(10, text.chars().count(), "Draw".into())];
        assert!(guard(text, Target::Dialog, Counts::default(), &[], &f, &calls).is_err());
        let code = guard(
            text,
            Target::Dialog,
            Counts {
                kept: 1,
                ..Default::default()
            },
            &[],
            &f,
            &calls,
        )
        .unwrap();
        assert_eq!(code.matches("Next()").count(), 1);
        assert!(code.contains("UMSL47_HideDialog( /*which*/ gv_buttons[Next()].root );"));
    }
}
