//! Match each explicit trigger registration against a single editable body.
//! Source order determines worker IDs. Ambiguous owners remain with the map.
use super::{declarations, dispatch, invokes, Edit, Index, Names};
use crate::{
    effects::{Effects, Recovery},
    frames::{barriers::Constants, callback, entry::Prologue},
    source::ScalarText,
};
use std::collections::HashMap;

pub type Preamble = (usize, usize, usize, usize, usize);
pub type Source = (String, Option<Recovery>, Vec<Preamble>, bool);
pub type Request = crate::triggers::Registration;
pub type Edits = (String, Option<Prologue>, bool, Vec<Edit>);

pub struct Local {
    pub name: String,
    pub handles: Vec<String>,
    pub file: usize,
    pub line: usize,
    pub private: bool,
    lazy: bool,
    declared: HashMap<String, usize>,
    start: usize,
    span: (usize, usize),
    pub definition: callback::Body,
    preamble: Option<Preamble>,
}

pub fn collect(
    effects: &Effects,
    files: Vec<Source>,
    entries: Vec<Request>,
    lazy_handles: HashMap<String, String>,
) -> Result<Vec<Local>, String> {
    let mut order = vec![];
    let mut requests = HashMap::<String, Vec<String>>::new();
    let mut unbound = Names::new();
    for (handle, name, _) in entries {
        let group = requests.entry(name.clone()).or_insert_with(|| {
            order.push(name.clone());
            vec![]
        });
        // An unbound site invalidates the entire dispatch, even if a different
        // occurrence of this callback has a stable global trigger.
        if let Some(h) = handle.filter(|h| !h.is_empty()) {
            group.push(h);
        } else {
            unbound.insert(name);
        }
    }
    let mut resolved = HashMap::new();
    for (file, (source, tree, preambles, lazy)) in files.into_iter().enumerate() {
        let declared = declarations(&source)?;
        if !source.contains('{') {
            continue;
        }
        let view = ScalarText::new(&source);
        let guards: HashMap<_, _> = preambles.into_iter().map(|p| (p.4, p)).collect();
        for (owner, f) in effects.functions(&source, tree)?.into_iter().enumerate() {
            let Some(handles) = requests.get(&f.name) else {
                continue;
            };
            if unbound.contains(&f.name) {
                continue;
            }
            // A second definition invalidates the first, even across files.
            let slot = resolved.entry(f.name.clone());
            let std::collections::hash_map::Entry::Vacant(slot) = slot else {
                resolved.insert(f.name, None);
                continue;
            };
            let private = handles.len() == 1 && lazy_handles.get(&f.name) == handles.first();
            slot.insert(Some(Local {
                name: f.name,
                handles: handles.clone(),
                file,
                line: f.line,
                private,
                lazy,
                declared: handles
                    .iter()
                    .filter_map(|h| Some((h.clone(), *declared.get(h)?)))
                    .collect(),
                start: f.start,
                span: f.body,
                definition: (
                    f.kind,
                    view.slice(f.arguments.0, f.arguments.1).into(),
                    view.slice(f.body.0, f.body.1).into(),
                ),
                preamble: guards.get(&owner).copied(),
            }));
        }
    }
    Ok(order
        .into_iter()
        .filter_map(|name| resolved.remove(&name).flatten())
        .collect())
}

impl Local {
    pub fn verify(&self, index: &Index, first: usize) -> Result<(), String> {
        index.verify(
            &self.name,
            &self.handles,
            (first, self.private, self.lazy),
            &self.declared,
            self.start,
        )
    }

    /// The Recovery fallback is only applicable to public callbacks for which
    /// the structured action path did not find an explicit condition preamble.
    pub fn separate(&self, constants: &Constants) -> Result<Option<callback::Body>, String> {
        let (kind, args, body) = &self.definition;
        let direct = callback::lower(kind, args, body, self.private, None, constants);
        if direct.is_ok() || self.private {
            return direct.map(Some);
        }
        let Some((start, cond, guard, end, _)) = self.preamble else {
            return Ok(None);
        };
        let (a, b) = self.span;
        if start.checked_add(1) != Some(a)
            || !(a <= cond && cond <= guard && guard <= end && end <= b)
        {
            return Err("callback AST span mismatch".into());
        }
        let view = ScalarText::new(body);
        let prefix = (
            view.slice(0, cond - a).into(),
            view.slice(cond - a, guard - a).into(),
            view.slice(end - a, b - a).into(),
        );
        callback::lower(kind, args, body, false, Some(prefix), constants).map(Some)
    }

    pub fn edits(
        &self,
        effects: &Effects,
        helpers: &Names,
        first: usize,
        split: callback::Body,
        entry: Option<Prologue>,
    ) -> Result<Edits, String> {
        let (run, body, checks) = split;
        if !effects.wait_calls(&checks)?.is_empty() || invokes(&checks, helpers)? {
            return Err("condition itself can suspend".into());
        }
        let nested = invokes(&body, helpers)?;
        let bindings: Vec<_> = self
            .handles
            .iter()
            .enumerate()
            .map(|(i, h)| ((first + i) as u32, h.clone()))
            .collect();
        let flags = entry.as_ref().map(|p| (p.3.clone(), p.4.clone()));
        let (head, invoke) = dispatch(&bindings, flags, &run, &checks);
        Ok((
            body,
            entry,
            nested,
            vec![
                (self.start, self.start, head),
                (self.span.0, self.span.1, invoke),
            ],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCRIPT: &str = r#"// 絵 🌐
trigger left;
trigger right;
bool Click(bool test, bool run) {
    if (!run) { return true; }
    Wait(1.0, c_timeGame);
    Apply();
    return true;
}
void Register() { left=TriggerCreate("Click"); right=TriggerCreate("Click"); }"#;

    fn file() -> Source {
        (SCRIPT.into(), None, vec![], false)
    }
    fn requests() -> Vec<Request> {
        ["right", "left"]
            .into_iter()
            .map(|name| (Some(name.into()), "Click".into(), 3))
            .collect()
    }
    #[test]
    fn one_worker_per_handle_in_registration_order() {
        let effects = Effects::catalog();
        let mut jobs = collect(&effects, vec![file()], requests(), HashMap::new()).unwrap();
        let job = jobs.pop().unwrap();
        job.verify(&Index::scan(SCRIPT).unwrap(), 5).unwrap();
        let split = job.separate(&Constants::new()).unwrap().unwrap();
        let (_, _, _, edits) = job.edits(&effects, &Names::new(), 5, split, None).unwrap();
        let source = super::super::patch(SCRIPT, edits).unwrap();
        assert!(source.contains("TriggerGetCurrent()==right) { return UMSW_Run5();"));
        assert!(source.contains("TriggerGetCurrent()==left) { return UMSW_Run6();"));
        assert!(!source.contains("Apply();"));
        assert!(source.starts_with("// 絵 🌐"));
    }
    #[test]
    fn duplicates_and_suspending_checks_do_not_produce_patches() {
        let effects = Effects::catalog();
        assert!(collect(
            &effects,
            vec![file(), file(), file()],
            requests(),
            HashMap::new()
        )
        .unwrap()
        .is_empty());
        let job = collect(&effects, vec![file()], requests(), HashMap::new())
            .unwrap()
            .pop()
            .unwrap();
        let checks = ("run".into(), "Apply();".into(), "Nested();".into());
        let err = job
            .edits(&effects, &Names::from(["Nested".into()]), 1, checks, None)
            .unwrap_err();
        assert_eq!(err, "condition itself can suspend");
    }
    #[test]
    fn one_unbound_registration_keeps_every_site_with_the_author() {
        let effects = Effects::catalog();
        let mut calls = requests();
        calls.push((None, "Click".into(), 8));
        for _ in 0..2 {
            assert!(
                collect(&effects, vec![file()], calls.clone(), HashMap::new())
                    .unwrap()
                    .is_empty()
            );
            calls.reverse();
        }
    }
}
