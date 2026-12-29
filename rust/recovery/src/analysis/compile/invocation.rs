//! Entry-to-continuation orchestration. Commit screen and overlay recipes only
//! after the emitted handler passes the isolated Recovery syntax check.
use super::{Analysis, Body, Compiled, Failure, Frame, Names, Scalar, ScreenPlan};
use crate::{
    parse::{decode, input},
    query::Session,
};
use std::sync::Mutex;
use ums_galaxy::frames::{action_section, barriers, cinema, timers};

#[derive(Clone, Default)]
pub struct Features {
    pub markers: Names,
    pub timed: Names,
    pub screen_plans: bool,
    pub overlays: bool,
}

pub struct ResultFrame {
    pub worker: Compiled,
    pub screen: Option<ScreenPlan>,
    pub overlay: Option<(String, String)>,
}

#[derive(Default)]
pub struct Validator(Mutex<Option<Session>>);

impl Validator {
    pub fn check(&self, ast: &Analysis<'_>, script: &str) -> Result<(), Failure> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| Failure::Query("Worker validator failed".into()))?;
        let vm = match guard.as_mut() {
            Some(vm) => vm,
            None => guard.insert(Session::new(
                ast.frontend
                    .bundle("worker_analysis")
                    .map_err(Failure::Query)?,
                false,
            )),
        };
        let value = vm.query(
            ast.cache,
            ast.policy,
            "umsWorkerErrors",
            &[Scalar::Text(input(script.into()))],
        )?;
        let Scalar::Text(raw) = value else {
            return Err(Failure::Query("Missing worker validation".into()));
        };
        let errors = decode(&raw)?;
        let rows = errors
            .as_array()
            .ok_or_else(|| Failure::Query("Invalid worker validation".into()))?;
        if let Some(first) = rows.first() {
            let reason = first
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| first.to_string());
            return Err(Failure::InvalidPlan(format!(
                "Recovery rejected generated worker: {reason}"
            )));
        }
        Ok(())
    }
}

impl Analysis<'_> {
    pub fn invocation(
        &mut self,
        frame: Frame<'_>,
        features: Features,
    ) -> Result<ResultFrame, Failure> {
        let code = &frame.source.code;
        let (mut declarations, initial, actions, cursor) =
            action_section::parts(frame.body).map_err(Failure::InvalidPlan)?;
        let (actions, marker) = if cursor {
            (actions, false)
        } else {
            self.delayed_marker(&actions, &features.markers, &features.timed)?
        };
        let series = marker && actions.contains("uwMarkerSerial") && !features.timed.is_empty();
        let (actions, screen_bound, screen) = self.screen_button(
            &actions,
            frame.source,
            features.screen_plans && frame.owner != 0,
        )?;
        let (actions, _) = timers::lower(&actions, code).map_err(Failure::InvalidPlan)?;
        let (actions, parent) = self.parked_parent(&actions, code, frame.owner)?;
        let lowered = self.lower_worker(frame.effects, &actions, frame.body, frame.film)?;
        let mut actions = lowered.actions;
        let mut timer_init = vec![];
        if !lowered.direct_timer && actions.contains("EventTimer(") {
            (actions, timer_init) = timers::context(&actions, frame.source.widths(self)?)
                .map_err(Failure::InvalidPlan)?;
        }
        if frame.film {
            let film = cinema::instrument(&actions).map_err(Failure::InvalidPlan)?;
            actions = cinema::waits(&film, false).map_err(Failure::InvalidPlan)?;
        }
        let (mut actions, initial) =
            action_section::checked(&actions, &initial, lowered.direct_timer)
                .map_err(Failure::InvalidPlan)?;
        if declarations.contains('[') {
            let constants = if code.contains("const") {
                frame.source.facts(self)?.constants.clone()
            } else {
                Default::default()
            };
            declarations = barriers::extents(&declarations, constants);
        }
        let mut overlay = None;
        if features.overlays {
            (actions, declarations, overlay) =
                self.wait_overlay(&actions, &declarations, frame.owner, code, &initial)?;
        }
        let body = Body {
            actions,
            initial,
            declarations,
            inline: lowered.inline,
            parked: lowered.parked,
            direct_timer: lowered.direct_timer,
            timer_init,
            parent,
            screen: screen_bound,
            marker: marker && !series,
            series,
        };
        let source = frame.source;
        let mut worker = self.compile_frame(frame, body)?;
        let overlay = overlay
            .as_deref()
            .map(|raw| ums_galaxy::frames::overlay::bind(raw, &worker.fields, &mut worker.script))
            .transpose()
            .map_err(Failure::InvalidPlan)?;
        source.validator.check(self, &worker.script)?;
        Ok(ResultFrame {
            worker,
            screen,
            overlay,
        })
    }
}
