//! Assemble startup, recursive, library and editor workers in one namespace.
//! Delay returning library ownership until the runtime and dispatcher verify.
//! Declaration order is observable in the bank schema and the editor export.
use super::{
    receipts::Receipt,
    runtime::{self, Dispatch, Published, Runtime},
    workers,
};
use crate::library::lower;
use std::collections::BTreeSet;
use ums_galaxy::frames::publish;
use ums_recovery::{analysis::Analysis, mirrors, Failure};

pub struct Assembly<'a> {
    pub runtime: Runtime,
    pub dispatch: Dispatch,
    pub receipts: Vec<Receipt>,
    pub extra: Vec<workers::Worker>,
    pub lazy: BTreeSet<String>,
    pub bindings: Vec<(String, Vec<(u32, String)>)>,
    pub compiler: lower::Compiler<'a>,
    pub candidates: lower::Candidates,
}

pub struct ResultSet {
    pub frames: Published,
    pub owners: Vec<(String, u32)>,
}

impl Assembly<'_> {
    pub fn finish(mut self, ast: &mut Analysis<'_>) -> Result<ResultSet, Failure> {
        let input = &mut self.runtime.input;
        let occupied = input.workers.iter().map(|w| w.0).collect();
        let startup = runtime::extras(occupied, self.extra).map_err(Failure::InvalidPlan)?;
        input.workers.extend(startup.workers);
        input.install.extend(startup.install);
        self.dispatch.callbacks.extend(startup.callbacks);
        let mut notes = startup.notes;
        let mut owners = vec![];
        if !self.candidates.is_empty() {
            // The caller list is frozen until the complete proof succeeds.
            let callers = input
                .workers
                .iter()
                .map(|w| (w.0, w.2.clone()))
                .collect::<Vec<_>>();
            let proof = ast.in_project(|tree| {
                lower::Plan::discover(tree, &self.dispatch.code, &callers, &self.candidates)
            })?;
            let first = self.dispatch.evidence.names.len() as u32 + 1;
            let out = self
                .compiler
                .lower(ast, &callers, first, self.candidates, proof)?;
            for (id, text) in out.edits {
                let target = input
                    .workers
                    .iter_mut()
                    .find(|w| w.0 == id)
                    .ok_or_else(|| Failure::InvalidPlan(format!("Missing library caller {id}")))?;
                target.2 = text;
            }
            for (owner, name, body, count, widths) in out.workers {
                input.workers.push(
                    runtime::schema_worker(owner, name, body, count, widths)
                        .map_err(Failure::InvalidPlan)?,
                );
            }
            input.install.extend(out.install);
            self.dispatch.callbacks.extend(out.callbacks);
            self.dispatch.declarations.extend(out.declarations);
            notes.extend(out.notes);
            owners = out.owners;
        }

        if input.workers.is_empty()
            && self.receipts.is_empty()
            && !self.dispatch.guarded
            && input.unsafe_handles.is_empty()
            && !input.observed
        {
            return Ok(ResultSet {
                frames: Published {
                    script: String::new(),
                    screen: None,
                    sites: Default::default(),
                    notes,
                },
                owners,
            });
        }

        let mut bindings = publish::Bindings::new();
        for (name, group) in self.bindings {
            input.refresh.extend(group.iter().cloned());
            if bindings.insert(name.clone(), group).is_some() {
                return Err(Failure::InvalidPlan(format!(
                    "Repeated callback group {name}"
                )));
            }
        }
        input.install = mirrors::install(std::mem::take(&mut input.install), self.lazy, &bindings);
        self.runtime
            .attach(&mut self.dispatch, self.receipts)
            .map_err(Failure::InvalidPlan)?;
        let mut frames = self.runtime.emit(ast, Some(self.dispatch))?;
        notes.append(&mut frames.notes);
        frames.notes = notes;
        Ok(ResultSet { frames, owners })
    }
}
