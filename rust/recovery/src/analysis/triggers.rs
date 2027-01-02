//! Trigger sites are authored coordinates, not offsets in a wrapped fragment.
//! Recheck the callee before instrumentation and keep event evidence keyed by
//! the trigger whose entire registration lifetime was proved.
use super::{input, invalid, literal, Analysis};
use crate::{Failure, Scalar};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use ums_galaxy::{calls::Syntax, positions::Positions};

pub use ums_galaxy::events::{clocks::Periodic, EventSite};

impl Analysis<'_> {
    pub fn binding_sites(
        &mut self,
        source: &str,
        snippet: bool,
    ) -> Result<Vec<EventSite>, Failure> {
        if !source.contains("TriggerAddEvent") {
            return Ok(Vec::new());
        }
        let masked = input(source.into());
        let positions = Positions::new(&masked);
        let raw = self
            .request(
                "umsBindingSites",
                &[Scalar::Text(masked), Scalar::Boolean(snippet)],
            )?
            .ok_or_else(|| invalid("Missing event binding sites"))?;
        let mut sites: Vec<EventSite> =
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        if sites.is_empty() {
            return Ok(sites);
        }
        let syntax = Syntax::parse(source).map_err(Failure::Query)?;
        let mut last = 0;
        for (start, end, name, args) in &mut sites {
            *start = positions.scalar(*start);
            if *start < last
                || !matches!(
                    name.as_str(),
                    "TriggerAddEventTimer" | "TriggerAddEventDialogControl"
                )
                || args.len() < 2
            {
                return Err(invalid("Invalid or overlapping event bindings"));
            }
            *end = syntax
                .statement_end(*start, positions.scalar(*end), name)
                .map_err(Failure::Query)?;
            last = *end;
        }
        Ok(sites)
    }

    pub fn periodic_site(
        &mut self,
        source: &str,
        owner: &str,
        event: &str,
    ) -> Result<Option<Periodic>, Failure> {
        // The SDK accepts line comments but needs a masked view of block
        // comments. Measure UTF-16 offsets on that same view before using
        // scalar positions to validate the original source.
        let masked = input(source.into());
        let positions = Positions::new(&masked);
        let Some(raw) = self.request(
            "umsPeriodicSite",
            &[
                Scalar::Text(masked),
                Scalar::Text(owner.into()),
                Scalar::Text(event.into()),
            ],
        )?
        else {
            return Ok(None);
        };
        let (start, end, period, computed, clock): Periodic =
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        if !computed {
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            let decimal = period.split_once('.').map_or_else(
                || digits(&period),
                |(left, right)| digits(left) && digits(right),
            );
            if !decimal || !period.parse::<f64>().is_ok_and(|v| v > 0.0) {
                return Ok(None);
            }
        }
        let start = positions.scalar(start);
        let syntax = Syntax::parse(source).map_err(Failure::Query)?;
        let stop = syntax
            .statement_end(start, positions.scalar(end), event)
            .map_err(Failure::Query)?;
        Ok(Some((start, stop, period, computed, clock)))
    }
}

pub type Site = (usize, String, Option<String>);
pub type Registrations = (Vec<Site>, Vec<String>);

#[derive(Default)]
pub struct Startup {
    pub clocks: Vec<String>,
    pub regions: Vec<i64>,
    pub points: Vec<i64>,
    pub names: Vec<String>,
    pub variable_units: bool,
    pub timers: Vec<String>,
    pub listeners: Vec<ums_galaxy::events::rewind::Listener>,
    pub units: Vec<i64>,
    pub unused: Vec<String>,
    pub linked_unused: BTreeSet<String>,
    pub screens: Vec<String>,
    pub observe_timers: bool,
    pub observe_ranges: bool,
    pub observe_players: bool,
    pub observe_event_player: bool,
    pub observe_bounds: bool,
    pub library: bool,
    pub modes: bool,
    pub dynamic_circles: bool,
    pub replacement_owners: bool,
    pub filters: bool,
}

fn flag(enabled: bool) -> Value {
    if enabled {
        json!([1])
    } else {
        json!([])
    }
}

impl Startup {
    fn manifest(&mut self, source: &str) -> Value {
        let mut options = json!({});
        for (key, value) in [
            ("libraryStartup", self.library),
            ("modeGates", self.modes),
            ("dynamicCircles", self.dynamic_circles),
            ("replacementOwners", self.replacement_owners),
        ] {
            if value {
                options[key] = flag(true);
            }
        }
        // Added instrumentation may introduce a new use. Never trust either
        // tree in isolation when hiding an otherwise unobserved callback.
        if source.contains("libNtve_gf_DisplayScreenButton") {
            self.unused.retain(|n| self.linked_unused.contains(n));
            self.unused.sort();
            self.unused.dedup();
        } else {
            self.unused.clear();
        }
        self.screens.sort();
        self.timers.sort();
        self.units.sort();
        options["unusedActions"] = json!(self.unused);
        options["screenCallbacks"] = json!(self.screens);
        options["RegionFromId"] = json!(self.regions);
        options["PointFromId"] = json!(self.points);
        options["RegionFromName"] = json!(self.names);
        options["observeBounds"] = flag(self.observe_bounds);
        options["observePlayers"] = flag(self.observe_players);
        if self.observe_players && self.observe_event_player {
            options["observeEventPlayer"] = flag(true);
        }
        if self.filters && self.observe_timers {
            options["timerFilters"] = flag(true);
        }
        options["timerFields"] = json!(self.timers);
        options["rangeUnits"] = if self.observe_ranges {
            json!(self.units)
        } else {
            json!([])
        };
        options
    }

    fn project(&self, mut value: Value) -> Result<Value, Failure> {
        if value.is_object() {
            return Ok(json!({"triggers":value}));
        }
        let mut rows = value
            .as_array_mut()
            .filter(|v| v.len() == if self.modes { 2 } else { 6 })
            .ok_or_else(|| invalid("Invalid startup trigger response"))?
            .iter_mut()
            .map(Value::take);
        let mut result = json!({"triggers":rows.next().unwrap()});
        let known = result["triggers"]
            .as_object()
            .ok_or_else(|| invalid("Expected startup trigger registry"))?;
        if self.modes {
            result["modes"] = rows.next().unwrap();
            return Ok(result);
        }
        let mut fields = json!({});
        for name in ["timers", "ranges", "players", "bounds", "filters"] {
            let mut field = rows.next().unwrap();
            if name != "timers" {
                let map = field
                    .as_object_mut()
                    .ok_or_else(|| invalid("Invalid startup registration table"))?;
                map.retain(|key, value| {
                    known.contains_key(key)
                        && (name != "filters"
                            || match value {
                                Value::Null | Value::Bool(false) => false,
                                Value::String(s) => !s.is_empty(),
                                Value::Number(n) => n.as_f64() != Some(0.0),
                                Value::Array(a) => !a.is_empty(),
                                Value::Object(o) => !o.is_empty(),
                                _ => true,
                            })
                });
            }
            fields[name] = field;
        }
        fields["triggers"] = result["triggers"].take();
        Ok(fields)
    }
}

impl Analysis<'_> {
    pub fn trigger_sites(&mut self, source: &str) -> Result<Registrations, Failure> {
        if !(source.contains("TriggerCreate") || source.contains("TriggerDestroy")) {
            return Ok((vec![], vec![]));
        }
        let masked = input(source.into());
        let positions = Positions::new(&masked);
        let raw = self
            .request("umsTriggerSites", &[Scalar::Text(masked)])?
            .ok_or_else(|| invalid("Recovery could not parse trigger registrations"))?;
        let (mut sites, defs): Registrations =
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        let mut start = 0;
        let mut chars = source.char_indices();
        for (offset, name, _) in &mut sites {
            let target = positions.scalar(*offset);
            let mismatch = || Failure::Query(format!("Recovery trigger span mismatch at {target}"));
            let (byte, _) = chars
                .nth(target.checked_sub(start).ok_or_else(mismatch)?)
                .ok_or_else(mismatch)?;
            if !matches!(name.as_str(), "TriggerCreate" | "TriggerDestroy")
                || !source[byte..].starts_with(name.as_str())
            {
                return Err(mismatch());
            }
            start = target + 1;
            *offset = target;
        }
        Ok((sites, defs))
    }

    pub fn factories(&mut self, source: String, mut clocks: Vec<String>) -> Result<Value, Failure> {
        if !source.contains("TriggerDestroy") {
            return Ok(json!({}));
        }
        clocks.sort();
        self.result(
            "umsTriggerFactories",
            &[
                Scalar::Text(input(source)),
                Scalar::Text(literal(&json!(clocks))),
            ],
        )
    }

    pub fn startup_input(
        &mut self,
        source: String,
        regions: Option<Vec<i64>>,
    ) -> Result<Value, Failure> {
        self.startup_input_with_points(source, regions, None)
    }

    pub(super) fn startup_input_with_points(
        &mut self,
        source: String,
        regions: Option<Vec<i64>>,
        points: Option<&[i32]>,
    ) -> Result<Value, Failure> {
        let options = if let Some(mut region_ids) = regions {
            let groups = points.is_some() && source.contains("UnitGroupUnit");
            let region = !region_ids.is_empty() && source.contains("TriggerAddEventUnitRegion");
            let gain = source.contains("TriggerAddEventUnitGainLevel");
            let effect = source.contains("TriggerAddEventUnitDamaged")
                && source.contains("EventUnitDamageEffect");
            if !effect && (!(region || gain || groups) || !source.contains("UnitRefFromUnit")) {
                return Ok(json!({}));
            }
            region_ids.sort();
            let mut manifest = json!({"unitInputs":[1],"RegionFromId":region_ids});
            if groups {
                manifest["groupInputs"] = json!([1]);
                manifest["PointFromId"] = json!(points);
            }
            literal(&manifest)
        } else {
            if !source.contains("TriggerAddEventKeyPressed") || !source.contains("EventKeyPressed")
            {
                return Ok(json!({}));
            }
            r#"{"keyInputs":[1]}"#.into()
        };
        self.result(
            "umsTriggerFactories",
            &[
                Scalar::Text(input(source)),
                Scalar::Text("[]".into()),
                Scalar::Text(self.frontend.events().into()),
                Scalar::Text(options),
            ],
        )
    }

    pub fn startup(&mut self, source: String, mut facts: Startup) -> Result<Value, Failure> {
        if !source.contains("TriggerCreate")
            && !(facts.observe_timers && !facts.timers.is_empty() && source.contains("TimerCreate"))
        {
            return Ok(json!({"triggers":{}}));
        }
        let options = facts.manifest(&source);
        facts.clocks.sort();
        let detailed = facts.observe_timers
            || facts.observe_ranges
            || facts.observe_players
            || facts.observe_bounds;
        let result = self.result(
            "umsTriggerFactories",
            &[
                Scalar::Text(input(source)),
                Scalar::Text(literal(&json!(facts.clocks))),
                Scalar::Text(self.frontend.events().into()),
                Scalar::Text(literal(&options)),
                Scalar::Boolean(facts.variable_units),
                Scalar::Text(literal(&json!(facts.listeners))),
                Scalar::Boolean(detailed),
            ],
        )?;
        facts.project(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_observations_by_certified_trigger() {
        let x=Startup::default().project(json!([
            {"keep":[]},["clock"],{"other":1},{"keep":[1],"other":2},{"other":3},{"keep":[],"other":[2]}
        ])).unwrap();
        assert_eq!(
            x,
            json!({"triggers":{"keep":[]},"timers":["clock"],"ranges":{},"players":{"keep":[1]},"bounds":{},"filters":{}})
        );
    }
    #[test]
    fn callback_requires_agreement_across_the_two_trees() {
        let mut scope = Startup {
            unused: vec!["one".into(), "two".into()],
            linked_unused: BTreeSet::from(["two".into(), "three".into()]),
            ..Default::default()
        };
        assert_eq!(
            scope.manifest("libNtve_gf_DisplayScreenButton")["unusedActions"],
            json!(["two"])
        );
        assert_eq!(scope.manifest("")["unusedActions"], json!([]));
    }
}
