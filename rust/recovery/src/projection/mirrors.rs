//! Match independently editable XML blocks with the runnable export. Offsets
//! refer to Unicode scalars in the unchanged export until the final patch.
use super::{rows, waits, Analysis, Failure};
use std::collections::{BTreeSet, HashMap, HashSet};
use ums_galaxy::{
    effects::{Effects, Function},
    frames::{
        callback,
        publish::Bindings,
        registrations::{self, Index},
    },
    source::ScalarText,
    tokens,
    triggers::Registration,
};

pub type Targets = HashMap<String, (usize, usize, usize)>;
pub type Selection = (Vec<(usize, Targets)>, Option<(String, Targets)>);
pub type Source = (String, String, Option<Targets>);
pub type Guards = (String, Vec<(usize, String)>, Vec<String>);

fn spans(f: &Function) -> (usize, usize, usize) {
    (f.start, f.body.0, f.body.1)
}

fn equal(a: &str, b: &str) -> bool {
    let mut right = tokens(b);
    tokens(a).all(|t| matches!((t,right.next()),(Ok(x),Some(Ok(y))) if x.text==y.text))
        && right.next().is_none()
}

fn matches_fn(a: &Function, x: &ScalarText<'_>, b: &Function, y: &ScalarText<'_>) -> bool {
    a.kind == b.kind
        && equal(
            x.slice(a.arguments.0, a.arguments.1),
            y.slice(b.arguments.0, b.arguments.1),
        )
        && equal(x.slice(a.body.0, a.body.1), y.slice(b.body.0, b.body.1))
}

impl Analysis<'_> {
    fn mirror_functions(&mut self, text: &str) -> Result<Vec<Function>, Failure> {
        if !text.contains('{') {
            return Ok(vec![]);
        }
        let tree = self.worker.syntax(self.cache, self.policy, text)?;
        Effects::new(vec![])
            .functions(text, tree)
            .map_err(Failure::InvalidPlan)
    }

    pub fn select_mirrors(
        &mut self,
        code: &str,
        blocks: &[String],
        entries: &[Registration],
    ) -> Result<Selection, Failure> {
        let mut counts = HashMap::new();
        for (_, name, _) in entries {
            *counts.entry(name.as_str()).or_insert(0usize) += 1;
        }
        let mut exports = HashMap::new();
        for f in self.mirror_functions(code)? {
            if counts.contains_key(f.name.as_str()) && exports.insert(f.name.clone(), f).is_some() {
                return Err(Failure::InvalidPlan(
                    "ambiguous exported callback definition".into(),
                ));
            }
        }
        if exports.is_empty() {
            return Ok((vec![], None));
        }
        let view = ScalarText::new(code);
        let mut chosen = vec![];
        let mut seen = HashSet::new();
        for (i, text) in blocks.iter().enumerate() {
            if !exports.keys().any(|name| text.contains(name)) {
                continue;
            }
            let functions = match self.mirror_functions(text) {
                Ok(fs) => fs,
                // GUI fragments spanning several XML blocks cannot be edited independently.
                Err(Failure::InvalidPlan(_)) => continue,
                Err(e) => return Err(e),
            };
            let original = ScalarText::new(text);
            let mut group = Targets::new();
            for f in functions
                .into_iter()
                .filter(|f| counts.contains_key(f.name.as_str()))
            {
                let Some(export) = exports
                    .get(&f.name)
                    .filter(|e| matches_fn(&f, &original, e, &view))
                else {
                    group.clear();
                    break;
                };
                if group.insert(f.name.clone(), spans(export)).is_some() {
                    return Err(Failure::InvalidPlan(format!(
                        "duplicate XML callback {}",
                        f.name
                    )));
                }
            }
            if group.is_empty() {
                continue;
            }
            for name in group.keys() {
                if !seen.insert(name.clone()) {
                    return Err(Failure::InvalidPlan(format!(
                        "multiple XML owners for {name}"
                    )));
                }
            }
            chosen.push((i, group));
        }
        let mut lazy = Targets::new();
        let mut parts = vec![];
        let tree = self.callback_tree(code)?;
        if rows(&tree, "errors")?.is_empty() {
            for (name, _) in waits::pairs(&tree, "lazy")? {
                if let Some(f) = exports.get(&name) {
                    if counts[name.as_str()] == 1 && seen.insert(name.clone()) {
                        parts.push(view.slice(f.start, f.body.1 + 1));
                        lazy.insert(name, spans(f));
                    }
                }
            }
        }
        Ok((chosen, (!lazy.is_empty()).then(|| (parts.join("\n"), lazy))))
    }

    pub fn sync_mirrors(
        &mut self,
        code: &str,
        blocks: &[(String, Targets)],
        converted: &Bindings,
    ) -> Result<String, Failure> {
        let mut edits = vec![];
        let export = ScalarText::new(code);
        let limit = code.chars().count();
        for (text, targets) in blocks {
            let mut required: BTreeSet<_> = targets
                .keys()
                .filter(|n| converted.contains_key(*n))
                .collect();
            if required.is_empty() {
                continue;
            }
            let view = ScalarText::new(text);
            for f in self.mirror_functions(text)? {
                let Some(&(start, left, right)) = targets.get(&f.name) else {
                    continue;
                };
                let Some(bindings) = converted.get(&f.name) else {
                    continue;
                };
                if !required.remove(&f.name)
                    || start >= left
                    || left > right
                    || right >= limit
                    || !equal(export.slice(start, left), view.slice(f.start, f.body.0))
                {
                    return Err(Failure::InvalidPlan(format!(
                        "invalid converted callback {}",
                        f.name
                    )));
                }
                let body = view.slice(f.body.0, f.body.1);
                let owners = bindings.iter().map(|(owner, _)| *owner).collect::<Vec<_>>();
                edits.push((start, start, callback::prototypes(&owners, body)));
                edits.push((left, right, body.into()));
            }
            if let Some(name) = required.first() {
                return Err(Failure::InvalidPlan(format!(
                    "missing converted callback {name}"
                )));
            }
        }
        registrations::patch(code, edits).map_err(Failure::InvalidPlan)
    }

    pub fn mirror_guards(
        &mut self,
        code: &str,
        blocks: &[Source],
        names: &HashSet<String>,
        index: &Index,
    ) -> Result<Guards, Failure> {
        let mut changes = vec![];
        let mut updates = vec![];
        let mut report = vec![];
        for (i, (path, text, targets)) in blocks.iter().enumerate() {
            let mut edits = vec![];
            let view = ScalarText::new(text);
            for f in self.mirror_functions(text)? {
                if !names.contains(&f.name) || f.kind != "bool" {
                    continue;
                }
                let Some(wrapper) = index
                    .guard(
                        &f.name,
                        view.slice(f.arguments.0, f.arguments.1),
                        view.slice(f.body.0, f.body.1),
                    )
                    .map_err(Failure::InvalidPlan)?
                else {
                    continue;
                };
                if let Some(group) = targets {
                    let &(start, left, _) = group.get(&f.name).ok_or_else(|| {
                        Failure::InvalidPlan(format!("missing guard owner {}", f.name))
                    })?;
                    changes.push((start, left, wrapper.clone()));
                }
                edits.push((f.start, f.body.0, wrapper));
                report.push(format!("ScriptPauseGuard\t1\t{path} {}", f.name));
            }
            if !edits.is_empty() {
                updates.push((
                    i,
                    registrations::patch(text, edits).map_err(Failure::InvalidPlan)?,
                ))
            }
        }
        Ok((
            registrations::patch(code, changes).map_err(Failure::InvalidPlan)?,
            updates,
            report,
        ))
    }
}

pub fn install(
    mut lines: Vec<String>,
    names: BTreeSet<String>,
    bindings: &Bindings,
) -> Vec<String> {
    for name in names {
        if let Some(group) = bindings.get(&name) {
            for (_, handle) in group {
                lines.push(format!(
                    "    if ({handle}==null) {{ {handle}=TriggerCreate(\"{name}\"); }}"
                ));
            }
        }
    }
    lines
}
