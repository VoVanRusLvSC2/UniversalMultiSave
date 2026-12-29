//! Worker passes run on the currently compiled callback. Do not mix entry
//! values and live event handles, or run the author's initializer twice.
use super::{input, literal, Analysis, Failure, Scalar};
use serde_json::json;
use std::collections::HashSet;
use ums_galaxy::{
    effects::Effects,
    frames::{audio, barriers, control_slots, cursor, entry, players, popup},
    inline,
    liveness::locals::Pair,
    statements,
};

type Names = HashSet<String>;
pub type Initial = (String, Names);
pub type Parked = (String, Vec<Pair>);
pub struct Lowered {
    pub actions: String,
    pub inline: Vec<String>,
    pub parked: Vec<Pair>,
    pub direct_timer: bool,
}

fn function(body: &str) -> Scalar {
    Scalar::Text(input(format!("bool Test(){{\n{body}\n}}")))
}
fn decode(error: serde_json::Error) -> Failure {
    Failure::Query(error.to_string())
}
fn invalid(reason: &str) -> Failure {
    Failure::InvalidPlan(reason.into())
}

impl Analysis<'_> {
    pub fn lower_worker(
        &mut self,
        engine: &Effects,
        actions: &str,
        body: &str,
        film: bool,
    ) -> Result<Lowered, Failure> {
        let statements = statements::parse(actions).map_err(Failure::InvalidPlan)?;
        let canonical = statements::canonical(&statements)
            .map_err(Failure::InvalidPlan)?
            .join("\n");
        let (mut inline, actions) =
            inline::locals::hoist(&canonical).map_err(Failure::InvalidPlan)?;
        let (actions, locals) =
            players::lower(engine, &actions, body).map_err(Failure::InvalidPlan)?;
        inline.extend(locals);
        let actions = audio::waits(&actions).map_err(Failure::InvalidPlan)?;
        let (actions, mut parked) = self.idle_calls(&actions, body)?;
        let (actions, bounds) = self.loop_bounds(&actions, body)?;
        parked.extend(bounds);
        barriers::validate(engine, &actions, film).map_err(Failure::InvalidPlan)?;
        let direct_timer = entry::direct_timer(&actions, engine).map_err(Failure::InvalidPlan)?;
        Ok(Lowered {
            inline,
            actions,
            parked,
            direct_timer,
        })
    }

    pub fn idle_calls(&mut self, actions: &str, body: &str) -> Result<Parked, Failure> {
        if !actions.contains("WaitUntilIdle") && !actions.contains("SoundWait") {
            return Ok((actions.into(), vec![]));
        }
        let raw = self
            .request("umsIdleStatements", &[function(actions)])?
            .ok_or_else(|| invalid("unresolved idle barrier"))?;
        let calls = serde_json::from_str(&raw).map_err(decode)?;
        barriers::pin(actions, body, calls).map_err(Failure::InvalidPlan)
    }

    pub fn loop_bounds(&mut self, actions: &str, body: &str) -> Result<Parked, Failure> {
        if !actions.contains("IntLoopBegin") {
            return Ok((actions.into(), vec![]));
        }
        let raw = self.request("umsLoopBounds", &[function(actions)])?;
        let bounds = serde_json::from_str(raw.as_deref().unwrap_or("[]")).map_err(decode)?;
        cursor::pin(actions, body, bounds).map_err(Failure::InvalidPlan)
    }

    pub fn private_timers(
        &mut self,
        decl: &str,
        initial: &str,
        actions: &str,
    ) -> Result<Names, Failure> {
        if !initial.contains("TimerCreate") || !decl.contains("timer") {
            return Ok(Names::new());
        }
        let src = input(format!(
            "bool TimerWorker(){{\n{decl}\n{initial}\n{actions}\n}}"
        ));
        let raw = self.request("umsPrivateTimers", &[Scalar::Text(src)])?;
        serde_json::from_str(raw.as_deref().unwrap_or("[]")).map_err(decode)
    }

    pub fn initialize(
        &mut self,
        worker: (&str, u32),
        decl: &str,
        initial: &str,
        actions: &str,
        timers: &Names,
        rectangles: bool,
    ) -> Result<Initial, Failure> {
        let (name, owner) = worker;
        let mut areas = Names::new();
        if !initial.contains('(') {
            return Ok((initial.into(), areas));
        }
        if !name.starts_with("gt_") {
            return Err(invalid("dynamic local initializer"));
        }
        let source = format!("bool Entry(){{\n{decl}\n{initial}\n}}");
        let parsed = self
            .request(
                "umsEntryAssignments",
                &[Scalar::Text(input(source.clone()))],
            )?
            .ok_or_else(|| invalid("dynamic local initializer"))?;
        if rectangles && initial.contains("RegionRect") {
            let both = input(format!("{source}\nbool Worker(){{\n{actions}\n}}"));
            if let Some(raw) = self.request("umsEntryRectangles", &[Scalar::Text(both)])? {
                areas = serde_json::from_str(&raw).map_err(decode)?;
            }
        }
        let init = entry::initialize(owner, actions, &parsed, timers, &areas)
            .map_err(Failure::InvalidPlan)?;
        Ok((init, areas))
    }

    pub fn guarded_entry(
        &mut self,
        kind: &str,
        args: &str,
        body: &str,
    ) -> Result<(String, entry::Prologue), Failure> {
        let (check, run) = entry::flags(kind, args).map_err(Failure::InvalidPlan)?;
        let raw = self
            .request(
                "umsGuardedEntry",
                &[
                    function(body),
                    Scalar::Text(check.clone()),
                    Scalar::Text(run.clone()),
                ],
            )?
            .ok_or_else(|| invalid("unresolved callback initialization"))?;
        entry::guard(&raw, check, run).map_err(Failure::InvalidPlan)
    }

    pub fn bank_aliases(
        &mut self,
        actions: &str,
        decl: &str,
        source: &str,
    ) -> Result<String, Failure> {
        let mut result = actions.to_owned();
        if !decl.contains("bank") || !source.contains("BankLastCreated") {
            return Ok(result);
        }
        for name in barriers::bank_locals(decl).map_err(Failure::InvalidPlan)? {
            let Some(raw) =
                self.request("umsBorrowedBank", &[function(&result), Scalar::Text(name)])?
            else {
                continue;
            };
            let (base, rebound): Pair = serde_json::from_str(&raw).map_err(decode)?;
            let origin = self.worker.analyze(
                self.cache,
                self.policy,
                "umsProfileOrigin",
                &[Scalar::Text(input(source.into())), Scalar::Text(base)],
            )?;
            if origin == Scalar::Boolean(true) {
                result = rebound
                    .strip_prefix("bool Test(){\n")
                    .and_then(|s| s.strip_suffix("\n}"))
                    .ok_or_else(|| invalid("Invalid profile wrapper"))?
                    .to_owned()
            }
        }
        Ok(result)
    }

    pub fn unit_cells(
        &mut self,
        actions: &str,
        aliases: &[Pair],
    ) -> Result<Option<(String, Vec<String>)>, Failure> {
        let raw = self.request(
            "umsUnitCells",
            &[
                Scalar::Text(input(actions.into())),
                Scalar::Text(literal(&json!(aliases))),
            ],
        )?;
        serde_json::from_str(raw.as_deref().unwrap_or("null")).map_err(decode)
    }

    pub fn dialog_group(
        &mut self,
        declarations: &str,
        actions: &str,
    ) -> Result<Option<popup::Popup>, Failure> {
        let group = self.popup(declarations, actions, false)?;
        if group.is_null() {
            return Ok(None);
        }
        popup::Popup::from_query(group)
            .map(Some)
            .map_err(Failure::InvalidPlan)
    }

    pub fn floating_image(
        &mut self,
        declarations: &str,
        actions: &str,
        source: &str,
    ) -> Result<Option<popup::FloatingImage>, Failure> {
        let record = self.popup(declarations, actions, true)?;
        if record.is_null() {
            return Ok(None);
        }
        let mut image =
            popup::FloatingImage::from_query(record, source).map_err(Failure::InvalidPlan)?;
        if let Some(parent) = &image.parent {
            let recipe = self.parent(source.to_owned(), parent)?;
            image
                .register(serde_json::from_value(recipe).map_err(decode)?)
                .map_err(Failure::InvalidPlan)?;
        }
        Ok(Some(image))
    }

    pub fn control_aliases(
        &mut self,
        actions: &str,
        query: control_slots::Query,
    ) -> Result<control_slots::Bindings, Failure> {
        let source = format!("void CheckFrame(){{\n{actions}\n}}");
        let raw = self.request(
            "umsFrameControls",
            &[
                Scalar::Text(source),
                Scalar::Text(literal(&json!(query.variables))),
                Scalar::Text(literal(&json!(query.controls))),
                Scalar::Text(literal(&json!(query.hidden))),
            ],
        )?;
        let aliases: Vec<Pair> =
            serde_json::from_str(raw.as_deref().unwrap_or("[]")).map_err(decode)?;
        let mut bindings = control_slots::Bindings::new();
        for (alias, field) in aliases {
            if !query.variables.contains(&alias)
                || query.controls.binary_search(&field).is_err()
                || bindings.insert(alias, field).is_some()
            {
                return Err(Failure::InvalidPlan("unresolved control alias".into()));
            }
        }
        Ok(bindings)
    }
    pub fn sound_references(&mut self, actions: &str, decl: &str) -> Result<audio::Bound, Failure> {
        if !actions.contains("SoundLastPlayed") || !decl.contains("sound") {
            return Ok((actions.into(), Names::new(), vec![]));
        }
        let Some(raw) = self.request("umsSoundRefs", &[function(actions)])? else {
            return Ok((actions.into(), Names::new(), vec![]));
        };
        audio::references(actions, decl, serde_json::from_str(&raw).map_err(decode)?)
            .map_err(Failure::InvalidPlan)
    }
}
