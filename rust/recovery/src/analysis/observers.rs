//! Resolve observer calls in the same Recovery session as handler compilation.
//! Only rewrite callee spans. Parameter evaluation remains in the original code.
use super::{Analysis, Failure, Scalar};
use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;
use ums_galaxy::{
    frames::registrations::patch,
    observers,
    presentation::{
        journal,
        replay::{self, Journal},
        rewrite, Pass,
    },
    recovery::{Error, Site},
};

const ROUTES: &[(&str, &str)] = &[
    ("DialogControlAddItem", "UMSX_AddItem"),
    ("DialogControlRemoveItem", "UMSX_RemoveItem"),
    ("DialogControlRemoveAllItems", "UMSX_RemoveAllItems"),
    ("DialogControlFadeTransparency", "UMSX_Fade"),
    ("TimerStart", "UMSX_Start"),
    ("TimerRestart", "UMSX_Restart"),
];
static JOURNAL: LazyLock<HashSet<String>> =
    LazyLock::new(|| ROUTES.iter().map(|r| r.0.into()).collect());
static TARGETS: LazyLock<HashSet<String>> =
    LazyLock::new(|| observers::targets().map(String::from).collect());

impl Analysis<'_> {
    pub fn observer_sites(
        &mut self,
        source: &str,
        wanted: &HashSet<String>,
    ) -> Result<Vec<Site>, Failure> {
        observers::sites(source, wanted, |part| {
            let rows = self.calls(part.to_owned(), wanted.iter().cloned().collect(), true)?;
            serde_json::from_value(rows).map_err(|e| Failure::Query(e.to_string()))
        })
        .map_err(|e| match e {
            Error::Host(err) => err,
            Error::Invalid(message) => Failure::InvalidPlan(message),
        })
    }

    pub fn observed_calls(&mut self, source: &str) -> Result<String, Failure> {
        let text = rewrite(source, Pass::Observed).map_err(Failure::InvalidPlan)?;
        let sites = self.observer_sites(&text, &TARGETS)?;
        observers::route(&text, &sites).map_err(Failure::InvalidPlan)
    }

    /// Count calls before rewriting and reuse their Recovery spans whenever
    /// the property pass leaves the code unchanged. Embedded loader controls
    /// and movie helpers must never journal their own restore operations.
    pub fn observe_export(
        &mut self,
        code: &str,
        adapter: &str,
        campaign: Option<bool>,
        snippets: Vec<String>,
    ) -> Result<(String, String, Vec<String>, String), Failure> {
        use std::{collections::BTreeMap, fmt::Write};
        use ums_galaxy::frames::{cinema, dynamic};

        let mut installed = self.observed_adapter(adapter)?;
        if let Some(flag) = campaign {
            let film = cinema::module(flag);
            let observed = self.observed_calls(&film)?;
            installed = installed.replace(&observed, &film);
        }
        let custom = snippets
            .iter()
            .map(|s| self.observed_calls(s))
            .collect::<Result<Vec<_>, _>>()?;
        let (libraries, body) = dynamic::map_body(code).map_err(Failure::InvalidPlan)?;
        let sites = self.observer_sites(body, &TARGETS)?;
        let mut counts = BTreeMap::new();
        for (_, _, name) in &sites {
            *counts.entry(name).or_insert(0usize) += 1;
        }
        let mut report = String::new();
        for (name, count) in counts {
            writeln!(report, "ObservedCall\t{count}\t{name}").unwrap();
        }
        let rewritten = rewrite(body, Pass::Observed).map_err(Failure::InvalidPlan)?;
        let sites = if body == rewritten {
            sites
        } else {
            self.observer_sites(&rewritten, &TARGETS)?
        };
        let routed = observers::route(&rewritten, &sites).map_err(Failure::InvalidPlan)?;
        Ok((libraries.to_owned() + &routed, installed, custom, report))
    }

    pub fn observed_adapter(&mut self, source: &str) -> Result<String, Failure> {
        // Preserve only the exact compiler-owned native clock shim. Calls in
        // author code and in the surrounding adapter still use logical time.
        let raw = ums_galaxy::transfer::PROVIDER_TIME;
        if let Some((before, after)) = source.split_once(raw) {
            if after.contains(raw) {
                return Err(Failure::InvalidPlan("Duplicate provider clock shim".into()));
            }
            return Ok(self.observed_adapter(before)? + raw + &self.observed_adapter(after)?);
        }
        if !source.contains("void UMSF49_RestoreTransparent(") {
            return self.observed_calls(source);
        }
        // The layout reset is an implementation detail. Logging it would
        // overwrite the original fade that should resume after the rollback.
        let reset = ums_galaxy::presentation::transparent_reset();
        let (before, after) = source
            .split_once(reset)
            .filter(|(_, b)| !b.contains(reset))
            .ok_or_else(|| {
                Failure::InvalidPlan(
                    "Missing or ambiguous transparent layout restore helper".into(),
                )
            })?;
        Ok(self.observed_calls(before)? + reset + &self.observed_calls(after)?)
    }

    pub fn presentation_token(
        &mut self,
        name: &str,
        args: &[String],
    ) -> Result<Option<String>, Failure> {
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        self.with_operand_check(|check| replay::token(name, &args, &mut |s| check(s)))
    }

    pub fn verify_doodad_actions(&mut self, script: &str, rows: &[String]) -> Result<(), Failure> {
        self.with_operand_check(|check| {
            ums_galaxy::presentation::doodads::verify(script, rows, check)
        })
    }

    // Keep host/VM failures distinct from rejection of an unsupported operand.
    fn with_operand_check<T>(
        &mut self,
        apply: impl FnOnce(&mut dyn FnMut(&str) -> Result<bool, String>) -> Result<T, String>,
    ) -> Result<T, Failure> {
        let mut failure = None;
        let result = apply(&mut |body| {
            let value = self.worker.analyze(
                self.cache,
                self.policy,
                "umsReplayOperand",
                &[Scalar::Text(body.into())],
            );
            match value {
                Ok(Scalar::Boolean(ok)) => return Ok(ok),
                Err(err) => failure = Some(err),
                _ => failure = Some(Failure::Query("Expected a boolean replay verdict".into())),
            }
            Err("Replay operand analysis failed".into())
        });
        if let Some(err) = failure {
            return Err(err);
        }
        result.map_err(Failure::InvalidPlan)
    }

    pub fn observe_actions(
        &mut self,
        source: &str,
        vision: bool,
        doodads: &BTreeSet<i32>,
    ) -> Result<(String, Journal), Failure> {
        let body = rewrite(source, Pass::Placed).map_err(Failure::InvalidPlan)?;
        let mut names = vec![];
        let mut edits = vec![];
        for (start, end, name) in self.observer_sites(&body, &JOURNAL)? {
            let target = ROUTES
                .iter()
                .find(|r| r.0 == name)
                .expect("validated journal target")
                .1;
            edits.push((start, end, target.to_owned()));
            names.push(name);
        }
        let body = if edits.is_empty() {
            body
        } else {
            patch(&body, edits).map_err(Failure::InvalidPlan)?
        };
        let statements = self.statements(&body).map_err(|e| match e {
            Failure::Query(s) if s.starts_with("Invalid visual action syntax") => {
                Failure::InvalidPlan(s)
            }
            other => other,
        })?;
        let (instrumented, mut log) = self.with_operand_check(|check| {
            journal::observe(&body, &statements, vision, doodads, check)
        })?;
        names.append(&mut log.counts);
        log.counts = names;
        Ok((self.observed_calls(&instrumented)?, log))
    }
}
