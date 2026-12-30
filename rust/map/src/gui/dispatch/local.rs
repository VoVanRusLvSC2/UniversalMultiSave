//! A callback may be shared by multiple TriggerCreate registrations. Compile
//! every handle against the same expanded body. Only a complete family may
//! change source, consume child IDs, or claim a control in the restored UI.
use super::{Analysis, Environment, Failure, Frame, Names, Owners, Worker};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::frames::{
    entry,
    gui::Edit,
    registrations::{patch, Index},
    resume::MAX_WORKER_BYTES,
};
use ums_recovery::analysis::callbacks::Callbacks;

pub type Binding = (String, Vec<(u32, String)>);

pub struct Project<'a> {
    pub callbacks: &'a Callbacks,
    pub index: &'a Index,
    pub paths: &'a [String],
    pub files: &'a [(String, bool)],
    pub controls: &'a HashMap<String, Names>,
}

#[derive(Default)]
pub struct Output {
    pub workers: Vec<Worker>,
    pub bindings: Vec<Binding>,
    pub updates: Vec<(usize, String)>,
    pub notes: Vec<String>,
}

struct Family {
    workers: Vec<Worker>,
    edits: Vec<Edit>,
    notes: Vec<String>,
    bindings: Vec<(u32, String)>,
}

// The caller commits this vector only after the last registration succeeds.
fn stage<T>(
    handles: &[String],
    first: usize,
    mut emit: impl FnMut(u32, &str) -> Result<T, Failure>,
) -> Result<Vec<T>, Failure> {
    handles
        .iter()
        .enumerate()
        .map(|(i, handle)| emit((first + i) as u32, handle))
        .collect()
}

impl Project<'_> {
    fn family(
        &self,
        ast: &mut Analysis<'_>,
        env: &Environment<'_>,
        owners: &Owners,
        id: usize,
        first: usize,
    ) -> Result<Family, Failure> {
        let target = &self.callbacks.targets[id];
        let name = &target.name;
        let (body, entry, nested, edits) =
            self.callbacks
                .prepare(ast, env.frame.effects, self.index, id, first)?;
        let (body, _, children) = env.expand(ast, &body, nested, owners)?;
        let controls = self.controls.get(name).cloned().unwrap_or_default();
        let mut notes = vec![];
        let mut slots = vec![];
        let mut count = 0;
        let mut bindings = vec![];
        let compiled = stage(&target.handles, first, |owner, handle| {
            let frame = Frame {
                body: &body,
                name: handle,
                owner,
                controls: controls.clone(),
                bind: !controls.is_empty(),
                ..env.frame.clone()
            };
            let mut result = ast.invocation(frame, env.features.clone())?;
            let worker = &mut result.worker;
            if !env.allow_doodads
                && worker
                    .sizes
                    .iter()
                    .any(|(kind, n)| kind == "doodad" && *n > 0)
            {
                return Err(Failure::InvalidPlan("unresolved placed doodad".into()));
            }
            if let Some(parts) = entry.as_ref() {
                worker.script = entry::dispatch(&worker.script, owner, parts.clone())
                    .map_err(Failure::InvalidPlan)?;
            }
            if worker.script.len() > MAX_WORKER_BYTES {
                return Err(Failure::InvalidPlan(
                    "callback worker exceeds 256 KiB".into(),
                ));
            }
            for (kind, n) in &worker.sizes {
                if kind == "actor" && *n > 0 {
                    notes.push(format!(
                        "EstimatedActor\t{n}\t{name} factory only, animation phase unavailable"
                    ));
                }
            }
            count = worker.count;
            slots.extend(worker.explicit.iter().cloned());
            bindings.push((owner, handle.to_owned()));
            Ok((owner, handle.to_owned(), None, result))
        })?;
        let mut workers: Vec<Worker> = children
            .into_iter()
            .map(|(slot, name, pre, result)| (slot, name, Some(pre), result))
            .collect();
        workers.extend(compiled);
        if target.private {
            notes.push(format!("PrivateCallback\t{first}\t{name}"));
        }
        for (owner, variable, cell) in slots {
            notes.push(format!(
                "WaitControl48\t{owner}\t{name}\t{variable}\t{cell}"
            ));
        }
        let path = &self.paths[target.file];
        notes.push(format!(
            "CustomWait\t{count}\t{path}:{} {name} via {}",
            target.line,
            target.handles.join(", ")
        ));
        Ok(Family {
            workers,
            edits,
            notes,
            bindings,
        })
    }

    pub fn compile(
        self,
        ast: &mut Analysis<'_>,
        env: Environment<'_>,
        mut first: usize,
    ) -> Result<Output, Failure> {
        if self.files.len() != self.paths.len() {
            return Err(Failure::InvalidPlan(
                "Invalid callback file inventory".into(),
            ));
        }
        let mut out = Output::default();
        let mut patches = BTreeMap::<usize, Vec<Edit>>::new();
        let mut owners = Owners::new();
        for (id, target) in self.callbacks.targets.iter().enumerate() {
            let family = match self.family(ast, &env, &owners, id, first) {
                Ok(family) => family,
                Err(Failure::InvalidPlan(reason)) => {
                    out.notes.push(format!(
                        "CustomRisk\t{}\t{} {} ({reason})",
                        target.line, self.paths[target.file], target.name
                    ));
                    continue;
                }
                Err(other) => return Err(other),
            };
            for (slot, name, pre, _) in &family.workers {
                if pre.is_some() {
                    owners.insert(name.clone(), *slot);
                }
            }
            first += family.bindings.len();
            out.workers.extend(family.workers);
            out.notes.extend(family.notes);
            out.bindings.push((target.name.clone(), family.bindings));
            patches.entry(target.file).or_default().extend(family.edits);
        }
        for (file, edits) in patches {
            out.updates.push((
                file,
                patch(&self.files[file].0, edits).map_err(Failure::InvalidPlan)?,
            ));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn later_failure_discards_earlier_registration_and_allows_owner_reuse() {
        let handles = ["first".to_owned(), "second".to_owned()];
        let mut visited = vec![];
        let result = stage(&handles, 8, |id, name| {
            visited.push(id);
            if name == "second" {
                return Err(Failure::InvalidPlan("second registration".into()));
            }
            Ok((id, "tentative widget"))
        });
        assert!(matches!(result, Err(Failure::InvalidPlan(_))));
        assert_eq!(visited, [8, 9]);
        let retry = stage(&handles, 8, |id, _| Ok(id)).unwrap();
        assert_eq!(retry, [8, 9]);
    }
}
