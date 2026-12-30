//! Publish editor workers and fallback guards as one paired Galaxy/XML pass.
//! Keep source offsets in declaration order until all workers are audited.
//! A rejected handler must not contribute helper coverage or dispatch IDs.
use super::{document::handlers::Handlers, transaction::Transaction};
use ums_galaxy::{
    frames::{
        allocation::Counts,
        editor::{Job, Libraries},
        gui::Edit,
        registrations::{patch, Names},
    },
    inline::Sites,
};
use ums_recovery::{analysis::Analysis, Failure};

pub type Worker = (usize, String, String, usize, Counts);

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
    pub fn new(xml: Option<&str>, names: &[String]) -> Result<Self, String> {
        let handlers = xml
            .map(|text| Handlers::new(text, names, None))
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

    pub fn accept(
        &mut self,
        job: Job,
        script: &str,
        count: usize,
        widths: Counts,
        chain: Sites,
        notes: Vec<String>,
    ) -> Result<(), String> {
        let accepted = job.accept(script)?;
        self.handlers()?
            .publish(&job.name, &accepted.uid, &accepted.invoke)?;
        self.patches.push(accepted.edit);
        self.converted
            .extend(chain.into_iter().map(|(name, _)| name));
        self.output
            .workers
            .push((job.owner, job.name, accepted.worker, count, widths));
        self.output.notes.extend(notes);
        Ok(())
    }

    pub fn reject(&mut self, job: Job, reason: &str) -> Result<(), String> {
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
        recursive: Vec<(String, usize)>,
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
