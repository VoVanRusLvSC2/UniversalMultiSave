//! Match source ownership against actual worker registrations after lowering.
//! Proofs only describe the sites instrumented in this compilation.
use super::{expanded, Analysis, Failure};
use ums_galaxy::transfer::{
    listeners::{circles, Circle},
    Names,
};
use ums_recovery::analysis::region_origins::Regions;

#[derive(Default)]
pub struct Journal {
    pub named_inputs: ums_galaxy::events::named::Bindings,
    pub key_inputs: ums_galaxy::events::selectors::Bindings,
    pub unit_inputs: ums_galaxy::events::selectors::Bindings,

    pub shared: Names,
    pub delivery:
        std::collections::HashMap<String, ums_galaxy::transfer::listeners::order::Delivery>,
    pub circles: Vec<(String, Circle)>,
    pub filters: ums_galaxy::transfer::listeners::unit_filters::Filters,
    pub batches: Vec<usize>,
    pub unions: Vec<String>,
}

pub(super) struct Sources<'a> {
    pub clocks: Vec<String>,
    pub original: &'a str,
    pub regions: &'a Regions,
    pub included: Names,
    pub private: Names,
    pub reserved: Names,
}

impl Sources<'_> {
    pub fn instrument(
        self,
        ast: &mut Analysis,
        output: &mut expanded::Output,
        includes: &mut [(String, String)],
    ) -> Result<Journal, Failure> {
        let runtime = &mut output.runtime.frames.script;
        let mut journal = Journal::default();
        if circles::eligible(self.original, runtime) {
            let inputs = circles::Inputs {
                calls: Default::default(),
                plans: Default::default(),
                libraries: includes.iter().map(|(_, body)| body.clone()).collect(),
                included: self.included,
                private: self.private,
                reserved: self.reserved,
            };
            if let Some((text, entries)) =
                ast.circles(self.original, runtime, self.clocks, inputs)?
            {
                *runtime = text;
                journal.circles = entries;
            }
        }
        let batches = &self.regions.batches.batches;
        let unions = &self.regions.listeners.unions;
        if batches.is_empty() && unions.is_empty() {
            return Ok(journal);
        }
        let owned = journal.circles.iter().map(|(key, _)| key.clone()).collect();
        let texts = std::iter::once(runtime.clone())
            .chain(includes.iter().map(|(_, body)| body.clone()))
            .collect::<Vec<_>>();
        let edits = ast.observe_regions(&texts, batches, unions, &owned)?;
        // Component zero is the worker. Include indices in Output::files
        // are zero-based and only changed includes appear there.
        let mut seen = std::collections::HashSet::new();
        for (index, text) in edits.text {
            if index >= texts.len() || !seen.insert(index) {
                return Err(Failure::InvalidPlan(
                    "Invalid region journal component".into(),
                ));
            }
            if index == 0 {
                *runtime = text;
                continue;
            }
            super::replace_include(includes, &mut output.files, index - 1, text)?;
        }
        journal.batches = edits.batches;
        journal.unions = edits.unions;
        if batches.iter().any(|b| b.handlers.len() > 1) {
            use ums_galaxy::transfer::listeners::unit_filters::Filters;
            let handlers = || {
                batches
                    .iter()
                    .flat_map(|b| b.handlers.iter())
                    .map(|(field, cb)| (cb.as_str(), field.as_str()))
            };
            let original = Filters::inspect(handlers(), std::iter::once(self.original), true);
            let sources = std::iter::once(output.code.as_str())
                .chain(std::iter::once(runtime.as_str()))
                .chain(includes.iter().map(|(_, code)| code.as_str()));
            journal.filters = Filters::inspect(handlers(), sources, false);
            journal.filters.retain_matching(&original);
        }
        Ok(journal)
    }
}

impl Journal {
    /// Replace the raw startup row only after the emission pass accepted
    /// the registrations. Preserve the same precedence as the host adapter.
    pub fn register(
        &mut self,
        regions: &Regions,
        startup: &mut serde_json::Value,
    ) -> Result<(), Failure> {
        use ums_galaxy::inventory::startup::Source;
        let table = startup
            .get_mut("triggers")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| Failure::Query("Missing startup subscriptions".into()))?;
        self.shared.clear();
        let mut order = ums_galaxy::transfer::listeners::order::Plan::default();
        let mut put = |field: &str, callback: &str, kind: Source, count: usize| {
            if matches!(kind, Source::Shared) {
                self.shared.insert(field.to_owned());
            }
            table.insert(
                field.into(),
                serde_json::json!([callback, kind.events(count)]),
            );
        };
        for (field, (_, callback, count, _)) in &self.named_inputs {
            put(field, callback, Source::Named, *count);
        }
        for (field, (_, callback, args)) in &self.unit_inputs {
            let event = if args.starts_with("TriggerAddEventUnitRangePoint(") {
                Source::RangePoint
            } else if args.starts_with("TriggerAddEventUnitDied(") {
                Source::Died
            } else if args.starts_with("TriggerAddEventUnitCreated(") {
                Source::Created
            } else if args.starts_with("TriggerAddEventUnitGainLevel(") {
                Source::GainLevel
            } else if args.starts_with("TriggerAddEventUnitDamaged(") {
                Source::Damaged
            } else {
                Source::Unit
            };
            put(field, callback, event, 1);
        }
        for (field, (_, callback, _)) in &self.key_inputs {
            put(field, callback, Source::Key, 1);
        }
        for (index, batch) in regions.batches.batches.iter().enumerate() {
            order
                .batch(
                    &batch.ops,
                    &batch.handlers,
                    self.batches.contains(&(index + 1)),
                )
                .map_err(Failure::InvalidPlan)?;
            for (field, callback) in &batch.handlers {
                put(field, callback, Source::Shared, 1);
            }
        }
        for (area, (field, callback, enter, ..)) in &regions.listeners.unions {
            if self.unions.contains(area) {
                order.union(area, field, callback, enter);
                put(field, callback, Source::Shared, 1);
            }
        }
        for (_, (field, callback, ..)) in &regions.listeners.local {
            order.local(field, callback);
            put(field, callback, Source::Shared, 1);
        }
        for (field, circle @ (_, callback, ..)) in &self.circles {
            order.circles(field, circle);
            put(field, callback, Source::Circle, 1);
        }
        self.delivery = order.finish_filtered(&self.filters);
        Ok(())
    }

    /// Use the same startup numbering as the wait-frame codec. Never install
    /// a union listener unless the final worker actually records its owner.
    pub fn replay<'a>(
        &self,
        regions: &Regions,
        tables: Vec<ums_galaxy::transfer::dispatch::Table>,
        placed: &[i32],
        fields: impl Iterator<Item = &'a ums_galaxy::storage::Field>,
    ) -> Result<ums_galaxy::transfer::listeners::Output, Failure> {
        use ums_galaxy::{inventory::region_keys::Keys, transfer::listeners::Schedule};
        let mut schedule = Schedule {
            tables,
            triggers: fields
                .filter(|(_, kind, dims)| kind == "trigger" && dims.is_empty())
                .map(|(key, _, _)| key.clone())
                .collect(),
            circles: self.circles.clone(),
            local: regions.listeners.local.iter().cloned().collect(),
            unions: regions
                .listeners
                .unions
                .iter()
                .filter(|(area, _)| self.unions.contains(area))
                .cloned()
                .collect(),
            observed: self.batches.iter().copied().collect(),
            ..Default::default()
        };
        if !regions.batches.batches.is_empty() {
            let keys = Keys::new(placed.to_vec(), regions.startup.clone())
                .map_err(Failure::InvalidPlan)?;
            schedule.codes = keys
                .startup
                .into_iter()
                .map(|(name, _, code)| (name, code))
                .collect();
            schedule.batches = regions.batches.batches.clone();
        }
        schedule.emit().map_err(Failure::InvalidPlan)
    }
}

/// The raw schedule is also consumed by the legacy host, which applies
/// these passes later to its whole adapter. Emit package-ready bodies here.
pub(super) fn publish(
    ast: &mut Analysis,
    replay: &mut ums_galaxy::transfer::listeners::Output,
) -> Result<(), Failure> {
    use ums_galaxy::{
        observers,
        presentation::{rewrite, Pass},
    };
    if replay.lines.is_empty() {
        return Ok(());
    }
    let wanted = observers::targets().map(String::from).collect();
    for line in &mut replay.lines {
        let body = rewrite(line, Pass::Table).map_err(Failure::InvalidPlan)?;
        let sites = ast.observer_sites(&body, &wanted)?;
        *line = observers::route(&body, &sites).map_err(Failure::InvalidPlan)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sound_stops_preserve_arguments_and_skip_user_definitions() {
        use ums_recovery::query::{Cache, Policy, Session};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut vm = Session::new(api.bundle("worker").unwrap(), false);
        let mut ast = Analysis {
            frontend: &api,
            worker: &mut vm,
            cache: &cache,
            policy: Policy::Memory,
        };
        let original = r#"void End() {
    // SoundStop(null, false)
    string example = "SoundStopAllTriggerSounds(false)";
    SoundStop /* retire */ (GetVoice(), ShouldFade());
    SoundStopAllTriggerSounds(false);
}"#;
        let observed = ast.observed_calls(original).unwrap();
        assert_eq!(
            observed,
            original
                .replace("SoundStop /*", "UMSX_SoundStop /*")
                .replace(
                    "    SoundStopAllTriggerSounds(",
                    "    UMSX_SoundStopAllTriggerSounds("
                )
        );
        assert_eq!(ast.observed_calls(&observed).unwrap(), observed);
        let shadow = "void SoundStop(sound v,bool fade){} void End(sound a){ SoundStop(a,true); }";
        assert_eq!(ast.observed_calls(shadow).unwrap(), shadow);
    }

    #[test]
    fn replay_needs_live_union_evidence_and_scalar_trigger_identity() {
        let mut regions = Regions::default();
        regions.listeners.unions.push((
            "area".into(),
            (
                "gate".into(),
                "OnGate".into(),
                "true".into(),
                "RegionEntireMap()".into(),
                "RegionCircle(center,1.0)".into(),
            ),
        ));
        let mut journal = Journal::default();
        let fields = [("gate".into(), "trigger".into(), vec![])];
        assert!(journal
            .replay(&regions, vec![], &[], fields.iter())
            .unwrap()
            .lines
            .is_empty());
        let mut startup = serde_json::json!({"triggers":{"other":["existing",[]]}});
        journal
            .named_inputs
            .insert("named".into(), (1, "OnNamed".into(), 2, "id".into()));
        journal.register(&regions, &mut startup).unwrap();
        assert!(startup["triggers"].get("gate").is_none());
        assert_eq!(startup["triggers"]["named"][1].as_array().unwrap().len(), 2);
        journal.unions.push("area".into());
        journal.register(&regions, &mut startup).unwrap();
        assert_eq!(
            startup["triggers"]["gate"],
            serde_json::json!(["OnGate", []])
        );
        assert_eq!(startup["triggers"]["other"][0], "existing");
        let replay = journal
            .replay(&regions, vec![], &[], fields.iter())
            .unwrap();
        assert_eq!(replay.lines.len(), 1);
        assert!(replay.lines[0].contains("OnGate"));
        journal.circles.push((
            "circle".into(),
            (
                1,
                "OnCircle".into(),
                "RegionCircle".into(),
                vec![vec!["center".into(), "1.0".into(), "true".into()]],
            ),
        ));
        let mut handles = [(
            "circle".into(),
            "trigger".into(),
            vec![("i0".into(), "2".into())],
        )];
        assert!(journal
            .replay(&regions, vec![], &[], fields.iter().chain(&handles))
            .is_err());
        handles[0].2.clear();
        let replay = journal
            .replay(&regions, vec![], &[], fields.iter().chain(&handles))
            .unwrap();
        assert_eq!(replay.lines.len(), 2);
        assert!(replay.lines[0].contains("OnCircle"));
    }
}
