//! A library worker may replace an eventless callback only if every use
//! of the original trigger is accounted for. Validate Recovery's call spans
//! against the exact token sequence again after lowering the map workers.
use super::widgets::{ByName, Names};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{effects::Site, tokens, Kind, Token};

pub use ums_recovery::library_projection::Call;
pub type Dispatch = (usize, String);
pub type Sites = BTreeMap<String, Vec<Dispatch>>;
pub type Clocks = BTreeMap<String, Vec<(String, String, usize)>>; // timer -> handle, reader, line
pub type Observed = BTreeMap<String, Vec<Site>>;
pub struct Evidence {
    pub callbacks: ByName,
    pub creation: Vec<(String, isize)>,
    pub functions: Vec<String>,
    pub effects: BTreeMap<String, (Vec<Site>, Vec<Site>)>,
    pub local: Names,
    pub natives: Names,
    pub calls: Vec<Call>,
    pub callers: Vec<Call>,
}

pub(super) struct Source<'a> {
    pub(super) items: Vec<Token<'a>>,
    counts: HashMap<&'a str, usize>,
}
impl<'a> Source<'a> {
    pub(super) fn new(code: &'a str) -> Result<Self, String> {
        let items = tokens(code)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut counts = HashMap::new();
        for token in &items {
            *counts.entry(token.text).or_default() += 1;
        }
        Ok(Self { items, counts })
    }

    pub(super) fn count(&self, text: &str) -> usize {
        self.counts.get(text).copied().unwrap_or(0)
    }

    pub(super) fn span(&self, row: &Call) -> Option<&[Token<'a>]> {
        let (start, end, _, name, _) = row;
        let lo = self.items.partition_point(|t| t.start < *start);
        let hi = self.items.partition_point(|t| t.end <= *end);
        let slice = self.items.get(lo..hi)?;
        (slice.first()?.start == *start && slice.first()?.text == name && slice.last()?.end == *end)
            .then_some(slice)
    }

    fn dispatch(&self, rows: &[Call], handle: &str) -> Result<Vec<Dispatch>, String> {
        let mut found = vec![];
        let mut positions = HashSet::new();
        for row in rows {
            let Some(args) = self.span(row) else {
                continue;
            };
            if args.get(2).is_none_or(|t| t.text != handle) {
                continue;
            }
            let words = args.iter().map(|t| t.text).collect::<Vec<_>>();
            match (words.as_slice(), row.4) {
                (["TriggerStop", "(", _, ")"], 1)
                | (["TriggerExecute", "(", _, ",", "true" | "false", ",", "false", ")"], 3) => {}
                _ => return Err("indirect or synchronous dispatch".into()),
            }
            if !positions.insert(args[2].start) {
                return Err("duplicate dispatch span".into());
            }
            found.push((args[2].start, row.3.clone()));
        }
        if found.len() != self.count(handle) {
            return Err("handle escapes direct dispatch".into());
        }
        Ok(found)
    }
}

pub fn dispatch(source: &str, rows: &[Call], handle: &str) -> Result<Vec<Dispatch>, String> {
    Source::new(source)?.dispatch(rows, handle)
}

pub fn candidates(library: &str, source: &str, facts: Evidence) -> Result<(Sites, Clocks), String> {
    let lib = Source::new(library)?;
    let map = Source::new(source)?;
    let mut creation = HashMap::new();
    let mut disabled = HashSet::new();
    for (name, owner) in &facts.creation {
        if *owner < 0 || creation.insert(name.as_str(), *owner).is_some() {
            disabled.insert(name.as_str());
        }
    }
    let mut flags = HashMap::new();
    let mut clocks = vec![];
    for row in &facts.calls {
        let Some(args) = lib.span(row) else {
            continue;
        };
        match (row.3.as_str(), row.4, args.len()) {
            ("TriggerEnable", 2, 6)
                if creation.get(args[2].text) == Some(&row.2)
                    && matches!(args[4].text, "true" | "false") =>
            {
                *flags.entry(args[2].text).or_insert(0) += 1;
            }
            ("TimerGetElapsed", 1, 4) if args[2].kind == Kind::Name => {
                if let Some(owner) = facts.functions.get(row.2 as usize) {
                    clocks.push((owner, args[2].text, args[0].line));
                }
            }
            _ => {}
        }
    }
    let mut sites = BTreeMap::new();
    let mut accepted = HashMap::new();
    for (handle, callback) in &facts.callbacks {
        let Some((calls, waits)) = facts.effects.get(callback) else {
            continue;
        };
        if waits.is_empty() || waits.iter().any(|(name, _)| name != "Wait") {
            continue;
        }
        if !creation.contains_key(handle.as_str())
            || disabled.contains(handle.as_str())
            || lib.count(handle) != 2 + flags.get(handle.as_str()).copied().unwrap_or(0)
        {
            continue;
        }
        let quoted = format!("\"{callback}\"");
        if lib.count(callback) != 1
            || lib.count(&quoted) != 1
            || map.count(callback) != 0
            || map.count(&quoted) != 0
        {
            continue;
        }
        if calls.iter().any(|(name, _)| {
            facts.local.contains(name)
                || !facts.natives.contains(name)
                || ["Event", "AI", "DataTable"]
                    .iter()
                    .any(|p| name.starts_with(p))
                || (name.contains("Trigger")
                    && !matches!(name.as_str(), "TriggerIsEnabled" | "TriggerExecute"))
        }) {
            continue;
        }
        let Ok(found) = map.dispatch(&facts.callers, handle) else {
            continue;
        };
        if found.iter().any(|(_, name)| name == "TriggerExecute") {
            sites.insert(handle.clone(), found);
            accepted.insert(callback, handle);
        }
    }
    let mut readers = Clocks::new();
    for (owner, clock, line) in clocks {
        if let Some(handle) = accepted.get(owner) {
            readers.entry(clock.into()).or_default().push((
                handle.to_string(),
                "TimerGetElapsed".into(),
                line,
            ));
        }
    }
    Ok((sites, readers))
}

/// A single timer can have multiple calls on one source line. Match multisets.
pub fn bindings(mut readers: Clocks, observed: Observed) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::<_, Vec<_>>::new();
    for (timer, mut actual) in observed {
        let Some(rows) = readers.remove(&timer) else {
            continue;
        };
        let Some((owner, _, _)) = rows.first() else {
            continue;
        };
        if rows.iter().any(|(h, _, _)| h != owner) {
            continue;
        }
        let mut expected = rows
            .iter()
            .map(|(_, n, l)| (n.clone(), *l))
            .collect::<Vec<_>>();
        expected.sort_unstable();
        actual.sort_unstable();
        if expected == actual {
            out.entry(owner.clone()).or_default().push(timer);
        }
    }
    out
}

/// Keep library and host syntax in the project session. Only readers whose
/// complete multiset matches the independent clock analysis become portable.
pub type Eligible = BTreeMap<String, (super::lower::Candidate, Vec<String>)>;
#[derive(Default)]
pub struct Pending {
    pub candidates: BTreeMap<String, super::lower::Candidate>,
    pub readers: Clocks,
}

pub fn select(handlers: &[super::bindings::Handler], callbacks: &ByName, risks: &ByName) -> ByName {
    handlers
        .iter()
        .filter(|(h, cb, events)| {
            events.is_empty() && risks.contains_key(h) && callbacks.get(h) == Some(cb)
        })
        .map(|(h, cb, _)| (h.clone(), cb.clone()))
        .collect()
}

impl Pending {
    pub fn discover(
        tree: &mut ums_recovery::analysis::Analysis<'_>,
        engine: &ums_galaxy::effects::Effects,
        library: &str,
        source: &str,
        callbacks: ByName,
    ) -> Result<Self, ums_recovery::Failure> {
        let Some(mut facts) = tree.library_dispatch(engine, library, source, &callbacks)? else {
            return Ok(Self::default());
        };
        let effects = facts
            .definitions
            .into_iter()
            .map(|f| (f.name, (f.calls, f.waits)))
            .collect();
        let (sites, readers) = candidates(
            library,
            source,
            Evidence {
                callbacks: callbacks.clone(),
                creation: facts.creation,
                functions: facts.functions,
                effects,
                local: facts.local,
                natives: facts.natives,
                calls: facts.calls,
                callers: facts.callers,
            },
        )
        .map_err(ums_recovery::Failure::InvalidPlan)?;
        let mut out = Self {
            readers,
            ..Self::default()
        };
        for (h, rows) in sites {
            let (kind, args, body) = facts.bodies.remove(&callbacks[&h]).ok_or_else(|| {
                ums_recovery::Failure::InvalidPlan(format!(
                    "Missing unique library callback for {h}"
                ))
            })?;
            let starts = rows
                .iter()
                .filter(|(_, name)| name == "TriggerExecute")
                .count();
            out.candidates
                .insert(h, (kind, args, body, starts, rows.len() - starts));
        }
        Ok(out)
    }

    pub fn resolve(
        self,
        ast: &mut ums_recovery::analysis::Analysis<'_>,
        library: String,
        source: &str,
    ) -> Result<Eligible, ums_recovery::Failure> {
        use ums_recovery::analysis::objects::Clocks as Query;
        let mut clocks = if self.readers.is_empty() {
            BTreeMap::new()
        } else {
            let requested = self.readers.keys().cloned().collect();
            let observed = ast.clocks(library, source.into(), Query::Imported(requested))?;
            bindings(
                self.readers,
                serde_json::from_value(observed)
                    .map_err(|e| ums_recovery::Failure::Query(e.to_string()))?,
            )
        };
        Ok(self
            .candidates
            .into_iter()
            .map(|(h, candidate)| {
                let timers = clocks.remove(&h).unwrap_or_default();
                (h, (candidate, timers))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_dispatch_sites_are_required_even_after_rewriting() {
        let code = "/*界🌐*/TriggerExecute(h,true,false); TriggerStop(h);";
        let start = code.find("TriggerExecute").unwrap();
        let offset = code[..start].chars().count();
        let end = code.chars().count() - 1;
        let first = (offset, offset + 28, 0, "TriggerExecute".into(), 3);
        let last = (end - 14, end, 0, "TriggerStop".into(), 1);
        let rows = [first.clone(), last.clone()];
        let sites = dispatch(code, &rows, "h").unwrap();
        assert_eq!(sites[0].0, offset + 15);
        assert!(dispatch(code, &[first.clone(), first], "h").is_err());
        assert!(dispatch(code, &[last], "h").is_err());
        assert!(dispatch(&format!("{code}Observe(h);"), &rows, "h").is_err());
    }
    #[test]
    fn shared_and_miscounted_clock_reads_are_not_owned() {
        let read = |h: &str| (h.to_string(), "TimerGetElapsed".into(), 2);
        let site = ("TimerGetElapsed".into(), 2);
        let reads = Clocks::from([("clock".into(), vec![read("one"), read("one")])]);
        let proof = Observed::from([("clock".into(), vec![site.clone(), site.clone()])]);
        assert_eq!(bindings(reads.clone(), proof.clone())["one"], ["clock"]);
        assert!(bindings(reads, Observed::from([("clock".into(), vec![site])])).is_empty());
        assert!(bindings(
            Clocks::from([("clock".into(), vec![read("one"), read("two")])]),
            proof
        )
        .is_empty());
    }
}
