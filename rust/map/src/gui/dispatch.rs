//! Publish editor workers and fallback guards as one paired Galaxy/XML pass.
//! Keep source offsets in declaration order until all workers are audited.
//! A rejected handler must not contribute helper coverage or dispatch IDs.
pub mod local;
use super::{
    document::handlers::{Handlers, Owners as MapOwners},
    transaction::Transaction,
};
use ums_galaxy::{
    frames::{
        editor::{Job, Libraries},
        gui::Edit,
        publish::independent_screen,
        recursive::{HelpersIndex, Owners},
        registrations::{patch, Names},
    },
    inline::Sites,
};
use ums_recovery::{
    analysis::{
        compile::{Children, Features, Frame, ResultFrame, Source},
        Analysis,
    },
    Failure,
};

pub type Worker = (u32, String, Option<String>, ResultFrame);

/// The map body and the pre-rewrite project have different symbol scopes.
/// A recursive child sees the original project, including local libraries.
pub struct Environment<'a> {
    pub frame: Frame<'a>,
    pub features: Features,
    pub original: &'a Source,
    pub local: &'a str,
    pub helpers: &'a HelpersIndex,
    pub floor: u32,
    pub allow_doodads: bool,
}

struct Attempt {
    children: Vec<(u32, String, String, ResultFrame)>,
    main: ResultFrame,
    chain: Sites,
    notes: Vec<String>,
}

impl Environment<'_> {
    fn expand(
        &self,
        ast: &mut Analysis<'_>,
        body: &str,
        nested: bool,
        owners: &Owners,
    ) -> Result<ums_recovery::analysis::compile::Batch, Failure> {
        if nested {
            let frame = Frame {
                body,
                source: self.original,
                owner: self.floor,
                ..self.frame.clone()
            };
            let features = Features {
                screen_plans: false,
                ..self.features.clone()
            };
            ast.children(
                frame,
                features,
                Children {
                    helpers: self.helpers,
                    owners: owners.clone(),
                    partition: false,
                    allow_doodads: self.allow_doodads,
                },
            )
        } else {
            Ok((body.to_owned(), vec![], vec![]))
        }
    }

    fn build(
        &self,
        ast: &mut Analysis<'_>,
        job: &mut Job,
        owners: &Owners,
    ) -> Result<Attempt, Failure> {
        let effects = self.frame.effects;
        let code = &self.frame.source.code;
        job.check(effects, self.helpers)
            .map_err(Failure::InvalidPlan)?;
        let (body, chain, children) = self.expand(ast, &job.body, job.nested, owners)?;
        let plan = job
            .prepare(effects, code, &body)
            .map_err(Failure::InvalidPlan)?;
        let frame = Frame {
            name: &job.name,
            owner: job.owner as u32,
            body: &plan.actions,
            ..self.frame.clone()
        };
        let mut features = self.features.clone();
        features.screen_plans &= independent_screen(self.local, &plan.actions);
        let main = ast.invocation(frame, features)?;
        let worker = &main.worker;
        let width = |key: &str| {
            worker
                .sizes
                .iter()
                .find(|(k, _)| k == key)
                .map_or(0, |(_, n)| *n)
        };
        if !self.allow_doodads && width("doodad") > 0 {
            return Err(Failure::InvalidPlan("unresolved placed doodad".into()));
        }
        let notes = job
            .audit(
                code,
                plan,
                &worker.script,
                worker.count,
                width("actor"),
                &chain,
            )
            .map_err(Failure::InvalidPlan)?;
        Ok(Attempt {
            main,
            children,
            chain,
            notes,
        })
    }
}

#[derive(Default)]
pub struct Published {
    pub workers: Vec<Worker>,
    pub blocked: Vec<String>,
    pub skipped: usize,
    pub guarded: usize,
    pub notes: Vec<String>,
}

pub struct Batch {
    handlers: Option<Handlers>,
    patches: Vec<Edit>,
    converted: Names,
    output: Published,
}

impl Batch {
    pub fn new(xml: Option<&str>, owners: &MapOwners) -> Result<Self, String> {
        let handlers = xml
            .map(|text| Handlers::checked(text, owners))
            .transpose()?;
        Ok(Self {
            handlers,
            patches: vec![],
            converted: Names::new(),
            output: Published::default(),
        })
    }

    fn handlers(&mut self) -> Result<&mut Handlers, String> {
        self.handlers
            .as_mut()
            .ok_or_else(|| "Missing editor document for trigger publication".into())
    }

    pub fn compile(
        &mut self,
        ast: &mut Analysis<'_>,
        env: Environment<'_>,
        jobs: Vec<Job>,
        recursive: &mut Vec<(String, u32)>,
    ) -> Result<(), Failure> {
        let mut owners: Owners = recursive.iter().cloned().collect();
        for mut job in jobs {
            let attempt = match env.build(ast, &mut job, &owners) {
                Ok(value) => value,
                // VM failures invalidate the analysis. Only a rejected plan can fall back.
                Err(Failure::InvalidPlan(reason)) => {
                    self.reject(job, &reason).map_err(Failure::InvalidPlan)?;
                    continue;
                }
                Err(other) => return Err(other),
            };
            let Attempt {
                children,
                mut main,
                chain,
                notes,
            } = attempt;
            let accepted = job
                .accept(&main.worker.script)
                .map_err(Failure::InvalidPlan)?;
            self.handlers()
                .and_then(|h| h.publish(&job.name, &accepted.uid, &accepted.invoke))
                .map_err(Failure::InvalidPlan)?;
            // No child owner or UI evidence is visible until the parent has
            // passed its site audit and both dispatch edits are available.
            for (slot, name, prologue, child) in children {
                owners.insert(name.clone(), slot);
                recursive.push((name.clone(), slot));
                self.output
                    .workers
                    .push((slot, name, Some(prologue), child));
            }
            main.worker.script = accepted.worker;
            self.patches.push(accepted.edit);
            self.converted
                .extend(chain.into_iter().map(|(name, _)| name));
            self.output
                .workers
                .push((job.owner as u32, job.name, None, main));
            self.output.notes.extend(notes);
        }
        Ok(())
    }

    fn reject(&mut self, job: Job, reason: &str) -> Result<(), String> {
        let (body, guarded) = if job.body.contains("LoadUMS(") {
            (String::new(), 0)
        } else {
            self.handlers()?.guard(&job.name, &job.body)?
        };
        let (count, edit, notes) = job.reject(reason, body, guarded);
        self.output.skipped += count;
        self.output.guarded += guarded;
        self.output.blocked.push(job.name);
        self.patches.extend(edit);
        self.output.notes.extend(notes);
        Ok(())
    }

    pub fn finish(
        mut self,
        ast: &mut Analysis<'_>,
        source: &str,
        includes: &[String],
        recursive: Vec<(String, u32)>,
        libraries: Libraries,
    ) -> Result<(String, Transaction, Published), Failure> {
        self.patches.sort_by_key(|e| (e.0, e.1));
        let ranges = self.patches.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>();
        self.converted
            .extend(recursive.iter().map(|(name, _)| name.clone()));
        let out = &mut self.output;
        for (status, n, helper, reason) in
            ast.residual_waits(source, includes, &ranges, &self.converted)?
        {
            out.notes
                .push(format!("{status}\t{n}\t{helper} ({reason})"));
            if status == "NativeWait" {
                out.skipped += n;
            }
        }
        let code = patch(source, self.patches).map_err(Failure::InvalidPlan)?;
        for (handle, n) in libraries {
            out.notes
                .push(format!("LibraryWait\t{n}\t{handle} (outside map triggers)"));
            out.blocked.push(handle);
            out.skipped += n;
        }
        for (name, owner) in recursive {
            out.notes.push(format!("RecursiveEntry\t{owner}\t{name}"));
        }
        let edits = self.handlers.map(|mut h| h.finish()).unwrap_or_default();
        Ok((code, edits, self.output))
    }
}
