//! Evidence for editor lookups and event context. Diagnostics must never
//! modify the caller's Galaxy or claim ownership of a shadowed declaration.
use super::{input, Analysis};
use crate::{Failure, Scalar};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

pub type Lookup = (Option<usize>, usize, String, String, Option<String>);
pub type Call = (usize, usize, usize, String, usize);

pub fn lookups(
    path: &str,
    functions: &[String],
    sites: Vec<Lookup>,
    ids: HashSet<i64>,
    names: HashSet<String>,
) -> String {
    let local: HashSet<_> = functions.iter().map(String::as_str).collect();
    let mut report = String::new();
    for (owner, line, method, literal, listener) in sites {
        if local.contains(method.as_str()) {
            continue;
        }
        let detail = match method.as_str() {
            "RegionFromId" if !literal.parse::<i64>().is_ok_and(|n| ids.contains(&n)) => {
                "no matching ID"
            }
            "RegionFromName"
                if !literal
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .is_some_and(|s| names.contains(s)) =>
            {
                "no unique exact label"
            }
            _ => continue,
        };
        let function = owner
            .and_then(|i| functions.get(i))
            .map_or("<global>", String::as_str);
        let call = format!("{method}({literal})").replace(['\t', '\n', '\r'], " ");
        let binding = listener
            .filter(|_| !local.contains("TriggerAddEventUnitRegion"))
            .map_or(String::new(), |s| format!(" Listener {s}."));
        writeln!(report,"RegionLookupUnproven\t{path}:{line}\t{function}\t{call} has {detail} in Regions.{binding} Original call retained.").unwrap();
    }
    report
}

impl Analysis<'_> {
    pub fn startup_chain(
        &mut self,
        source: &str,
        entry: String,
    ) -> Result<HashSet<String>, Failure> {
        let raw = self.result(
            "umsStartupChain",
            &[Scalar::Text(input(source.into())), Scalar::Text(entry)],
        )?;
        serde_json::from_value(raw).map_err(|e| Failure::Query(e.to_string()))
    }

    pub fn startup_diagnostics(
        &mut self,
        path: &str,
        source: &str,
        functions: &[String],
        calls: Vec<Call>,
    ) -> Result<String, Failure> {
        let local: HashSet<_> = functions.iter().map(String::as_str).collect();
        let mut listeners = HashMap::<_, Vec<_>>::new();
        let mut getters = vec![];
        for (start, end, owner, name, arity) in calls {
            if owner >= functions.len() || local.contains(name.as_str()) {
                continue;
            }
            if name.starts_with("TriggerAddEvent") {
                listeners.entry(owner).or_default().push((start, end, name));
            } else if arity == 0
                && matches!(
                    name.as_str(),
                    "EventUnit"
                        | "EventPlayer"
                        | "EventDialogControl"
                        | "EventTimer"
                        | "EventKeyPressed"
                )
            {
                getters.push((start, end, owner, name));
            }
        }
        let mut candidates = vec![];
        for (start, end, owner, getter) in &getters {
            if let Some(sites) = listeners.get(owner) {
                for (left, right, name) in sites {
                    if left < start && end < right {
                        candidates.push((*start, *owner, name, getter))
                    }
                }
            }
        }
        if candidates.is_empty() {
            return Ok(String::new());
        }
        let startup = self.startup_chain(source, "InitMap".into())?;
        let breaks: Vec<_> = source
            .chars()
            .enumerate()
            .filter_map(|(i, c)| (c == '\n').then_some(i))
            .collect();
        candidates.sort_unstable();
        let mut report = String::new();
        for (start, owner, registration, getter) in candidates {
            let function = &functions[owner];
            if startup.contains(function) {
                let line = breaks.partition_point(|p| *p < start) + 1;
                writeln!(report,"StartupEventContext\t{path}\tline {line}\t{function} calls {registration} with {getter}() during InitMap. Event context unproven. Original registration preserved.").unwrap();
            }
        }
        Ok(report)
    }

    pub fn motion_ids(
        &mut self,
        sources: &[String],
        ids: BTreeSet<i64>,
    ) -> Result<Vec<i64>, Failure> {
        let mut targets = BTreeSet::new();
        for text in sources {
            if !["RegionAttachToUnit", "RegionSetCenter", "RegionSetOffset"]
                .iter()
                .any(|name| text.contains(name))
            {
                continue;
            }
            let raw = self.result("umsMovedRegions", &[Scalar::Text(input(text.clone()))])?;
            if raw.is_null() {
                return Ok(ids.into_iter().collect());
            }
            let direct: Vec<i64> =
                serde_json::from_value(raw).map_err(|e| Failure::Query(e.to_string()))?;
            targets.extend(direct.into_iter().filter(|n| ids.contains(n)));
        }
        Ok(targets.into_iter().collect())
    }
}
