//! Finish the generated executable before publication. Source order matters:
//! an include may reference a binding declared by an earlier file.
use super::{library_observers::Sources, optional, Analysis, Failure, Scalar, Session};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use ums_galaxy::{
    effects::Effects,
    frames::cinema,
    recovery::{BindingOrder, Error},
    transfer::retirements,
};

pub struct Input {
    pub code: String,
    pub review: String,
    pub locals: Sources,
    pub originals: Sources,
    pub helpers: HashSet<String>,
    pub expanded: bool,
    pub strict: bool,
}
pub struct Output {
    pub code: String,
    pub review: String,
    pub locals: BTreeMap<String, String>,
}

fn require_strict(review: &str) -> Result<(), Failure> {
    let mut examples = Vec::new();
    let mut count = 0;
    for line in review.lines() {
        if matches!(
            line.split('\t').next(),
            Some(
                "Blocked"
                    | "AdapterBypass"
                    | "GuardedWait"
                    | "NativeWait"
                    | "LibraryWait"
                    | "Unstable"
                    | "Unsupported"
            )
        ) {
            count += 1;
            if examples.len() < 8 {
                examples.push(line)
            }
        }
    }
    if count != 0 {
        // Surface why the continuation compiler declined these bindings.
        // Keep the risk count independent of diagnostic notes.
        let reasons = review
            .lines()
            .filter(|line| {
                matches!(
                    line.split('\t').next(),
                    Some("LibraryBindingDeferred" | "LibraryDispatchDeferred")
                ) && examples.iter().any(|risk| {
                    risk.starts_with("LibraryWait\t")
                        && risk
                            .split('\t')
                            .nth(2)
                            .is_some_and(|handle| line.split('\t').take(3).any(|s| s == handle))
                })
            })
            .take(8)
            .collect::<Vec<_>>();
        examples.extend(reasons);
        return Err(Failure::InvalidPlan(format!(
            "Strict coverage rejected {count} risks: {}",
            examples.join(" | ")
        )));
    }
    Ok(())
}

impl Analysis<'_> {
    pub fn close_releases(&mut self, code: &str, report: &str) -> Result<String, Failure> {
        let mut failure = None;
        let output = retirements::close(code, report, |fragment, paths, op| {
            let params = [
                Scalar::Text(fragment.into()),
                Scalar::Text(serde_json::to_string(paths).map_err(|e| e.to_string())?),
                Scalar::Text(op.into()),
            ];
            let rows = self
                .request("umsWindowRetirements", &params)
                .map_err(|err| {
                    failure = Some(err);
                    "Window retirement query failed"
                })?
                .ok_or("Cannot verify owned handle releases in the game script")?;
            serde_json::from_str(&rows).map_err(|e| e.to_string())
        });
        output.map_err(|message| failure.unwrap_or(Failure::InvalidPlan(message)))
    }

    pub fn binding_order(&self, files: &[(String, String)]) -> Result<String, Failure> {
        let mut order = BindingOrder::default();
        let mut report = String::new();
        for (path, source) in files {
            let part = order
                .check(path, source, |chunk| {
                    // Keep a fresh validation VM per chunk. Only the declaration
                    // index spans files, never a possibly exhausted JS heap.
                    let bundle = self
                        .frontend
                        .bundle("worker_analysis")
                        .map_err(Failure::Query)?;
                    optional(Session::new(bundle, true).query(
                        self.cache,
                        self.policy,
                        "umsBindingOrder",
                        &[Scalar::Text(chunk.into())],
                    )?)
                })
                .map_err(|e| match e {
                    Error::Host(err) => err,
                    Error::Invalid(message) => Failure::InvalidPlan(message),
                })?;
            report.push_str(&part);
        }
        Ok(report)
    }

    pub fn finish(&mut self, effects: &Effects, input: Input) -> Result<Output, Failure> {
        let Input {
            mut code,
            mut review,
            locals,
            originals,
            helpers,
            expanded,
            strict,
        } = input;
        let mut emitted = Vec::with_capacity(locals.len() + 1);
        let mut paths = HashSet::new();
        for (path, source) in locals {
            if path.eq_ignore_ascii_case("MapScript.galaxy") || !paths.insert(path.clone()) {
                return Err(Failure::InvalidPlan(format!(
                    "Duplicate script in output: {path}"
                )));
            }
            let film = cinema::instrument(&source).map_err(Failure::InvalidPlan)?;
            emitted.push((path, self.observed_calls(&film)?));
        }
        if expanded {
            code = self.close_releases(&code, &review)?;
            emitted.insert(0, ("MapScript.galaxy".into(), code));
            for (file, script) in &emitted {
                if script.contains("uwCaptionResumed=true;") {
                    writeln!(review,"Estimated\tTextTag\t{file}\tUnowned or animated text tags. Resumed cleanup cannot target an unrelated last-created tag.").unwrap();
                }
                if script.contains("UMSW_CaptionPin(uwSlot,uwCaptionId)") {
                    writeln!(review,"Estimated\tTextTag\t{file}\tInvocation-owned text tag recreated with remaining time. Fade phase estimated.").unwrap();
                }
            }
            review.push_str(&self.binding_order(&emitted)?);
            review.push_str(&self.observer_audit(effects, originals, &emitted, &helpers)?);
            code = emitted.remove(0).1;
        }
        if strict {
            require_strict(&review)?
        }
        for (path, _) in &emitted {
            writeln!(
                review,
                "LocalScript\t{path}\tRead and instrument local calls"
            )
            .unwrap();
        }
        Ok(Output {
            code,
            review,
            locals: emitted.into_iter().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_diagnostics_count_every_risk_and_bound_the_preview() {
        assert_eq!(
            require_strict("Partial\tControl\tbutton\nSupported\tint\tcounter\n"),
            Ok(())
        );
        let input = (0..10)
            .map(|i| format!("Blocked\tf{i}\n"))
            .collect::<String>();
        let Err(Failure::InvalidPlan(message)) = require_strict(&input) else {
            panic!("missing risk")
        };
        assert!(message.contains("10 risks") && message.ends_with("f7") && !message.contains("f8"));
    }
}
