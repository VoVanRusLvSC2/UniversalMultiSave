//! Choose one complete expansion for a helper call tree. Newly allocated
//! owners and UI facts leave this pass only when every child compiled.
use super::{Analysis, Failure, Features, Frame, ResultFrame};
use ums_galaxy::{
    frames::{
        recursive::{HelpersIndex, Owners, Plan},
        resume::MAX_WORKER_BYTES,
    },
    inline::{expansion_limit, Sites},
};

pub struct Children<'a> {
    pub helpers: &'a HelpersIndex,
    pub owners: Owners,
    pub partition: bool,
    pub allow_doodads: bool,
}

pub type Child = (u32, String, String, ResultFrame);
pub type Batch = (String, Sites, Vec<Child>);

impl Analysis<'_> {
    pub fn children(
        &mut self,
        root: Frame<'_>,
        features: Features,
        request: Children<'_>,
    ) -> Result<Batch, Failure> {
        let plan = |split| {
            request
                .helpers
                .plan(
                    root.body,
                    root.owner,
                    request.owners.clone(),
                    split,
                    root.catalog,
                )
                .map_err(Failure::InvalidPlan)
        };
        let mut compile = |(code, sites, entries): Plan| {
            let mut workers = Vec::with_capacity(entries.len());
            for (name, owner, prologue, body) in entries {
                let key = format!("uwMap[{owner}]");
                let worker = self.invocation(
                    Frame {
                        name: &key,
                        owner,
                        body: &body,
                        ..root.clone()
                    },
                    features.clone(),
                )?;
                if !request.allow_doodads
                    && worker
                        .worker
                        .sizes
                        .iter()
                        .any(|(kind, n)| kind == "doodad" && *n > 0)
                {
                    return Err(Failure::InvalidPlan("unresolved placed doodad".into()));
                }
                if worker.worker.script.len() > MAX_WORKER_BYTES {
                    return Err(Failure::InvalidPlan(
                        "recursive worker exceeds 256 KiB".into(),
                    ));
                }
                workers.push((owner, name, prologue, worker));
            }
            Ok((code, sites, workers))
        };
        if request.partition {
            return compile(plan(true)?);
        }
        let inline = match plan(false) {
            Ok(p) => p,
            Err(Failure::InvalidPlan(e)) if e == expansion_limit() => return compile(plan(true)?),
            Err(e) => return Err(e),
        };
        // This is the editor's soft split hint in source characters. The
        // hard expansion and per-worker budgets are both in encoded bytes.
        if !inline.1.is_empty() && inline.0.chars().count() > 40_000 {
            match plan(true).and_then(&mut compile) {
                Err(Failure::InvalidPlan(_)) => {}
                other => return other,
            }
        }
        compile(inline)
    }
}
