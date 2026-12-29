//! Use one Recovery projection for panel ownership and one ordered pass for
//! capture, preflight and retirement. Host APIs can request the same evidence.
use super::{invalid, objects::Objects, Analysis, Failure};
use crate::{
    parse::{decode, input},
    Scalar,
};
use std::collections::BTreeMap;
use ums_galaxy::frames::{self, handoff::stage, overlay, visual::hooks::Hooks, Input};
use ums_galaxy::{
    frames::window::{Window, WindowsPlan},
    schema::Worker,
};

pub type PublishedUi = (Vec<u32>, Option<(String, String)>, Vec<String>);

impl Analysis<'_> {
    pub fn frame_ui(
        &mut self,
        workers: Vec<(u32, String)>,
        overlays: Vec<(u32, String)>,
        screens: std::collections::HashMap<u32, frames::publish::Screen>,
    ) -> Result<PublishedUi, Failure> {
        let ui = frames::publish::ui(workers, overlays, screens).map_err(Failure::InvalidPlan)?;
        let mut notes = Vec::new();
        for (owner, body) in ui.review {
            let Scalar::Boolean(review) = self.worker.analyze(
                self.cache,
                self.policy,
                "umsOverlayReview",
                &[Scalar::Text(body)],
            )?
            else {
                return Err(invalid("Invalid overlay review result"));
            };
            if review {
                notes.push(format!(
                    "OverlayReview48\t{owner}\tImplicit image parent after a wait in source order"
                ));
            }
        }
        let owners = ui
            .overlays
            .into_iter()
            .map(|(owner, slot)| {
                notes.push(format!("Overlay48\t{owner}\t{slot}"));
                owner
            })
            .collect();
        let screen = ui.screen.map(|(owner, slot, callback, code)| {
            notes.push(format!("ScreenSlot50\t{owner}\t{slot}\t{callback}"));
            (callback, code)
        });
        Ok((owners, screen, notes))
    }

    pub fn projection<'a>(
        &mut self,
        workers: impl IntoIterator<Item = (u32, &'a str)>,
    ) -> Result<Hooks, Failure> {
        let mut hooks = Hooks::default();
        for (owner, code) in workers {
            let (owns, needs): (Vec<String>, Vec<String>) = if code.contains("\"UMS47.Sequence.\"")
            {
                let tree = self.objects(code.into(), Objects::PanelStamps)?;
                serde_json::from_value(tree)
                    .map_err(|_| invalid("Invalid sequence ownership index"))?
            } else {
                Default::default()
            };
            hooks
                .add(owner, code, &owns, &needs)
                .map_err(Failure::InvalidPlan)?;
        }
        Ok(hooks)
    }

    pub fn windows(
        &mut self,
        workers: &mut [Worker],
        recreate: bool,
    ) -> Result<WindowsPlan, Failure> {
        let mut result = WindowsPlan::default();
        for (owner, name, body, _, widths) in workers {
            if ![
                "UMSL47_Claim(",
                "DialogLastCreated(",
                "UMSL47_DialogDestroy(",
                "uwDataint",
            ]
            .iter()
            .all(|s| body.contains(s))
            {
                continue;
            }
            let parsed = Scalar::Text(input(body.clone()));
            let Some(raw) = self
                .request("umsWaitWindow", std::slice::from_ref(&parsed))?
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let Scalar::Text(text) = &parsed else {
                unreachable!()
            };
            let width = widths
                .iter()
                .find(|(kind, _)| kind == "int")
                .map_or(0, |v| v.1 as usize);
            let plan = Window::resolve(&decode(&raw)?, body, text, name, width)
                .map_err(Failure::InvalidPlan)?;
            let recipe = if recreate {
                self.request(
                    "umsWindowRecipe",
                    &[parsed, Scalar::Text(plan.local.clone())],
                )?
                .filter(|s| !s.is_empty())
                .as_deref()
                .map(decode)
                .transpose()?
            } else {
                None
            };
            plan.bind(*owner, body, recipe, &mut result)
                .map_err(Failure::InvalidPlan)?;
        }
        Ok(result)
    }

    pub fn runtime(
        &mut self,
        mut input: Input,
        plans: stage::Plans,
        overlays: BTreeMap<u32, String>,
    ) -> Result<(String, Vec<String>, Vec<String>), Failure> {
        let windows = self.windows(&mut input.workers, true)?;
        input.bindings.windows = windows.bindings;
        input.bindings.factories = windows.factories.iter().map(|(owner, _)| *owner).collect();
        input.window_factories = windows
            .factories
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n");
        let hooks = self.projection(input.workers.iter().map(|w| (w.0, w.2.as_str())))?;
        (input.io, input.safety) = hooks
            .runtime(!input.screen.is_empty())
            .map_err(Failure::InvalidPlan)?;
        input.parents = hooks.parents;
        if input
            .workers
            .iter()
            .any(|w| w.2.contains("int uwHandoffNew;"))
        {
            let workers: BTreeMap<_, _> = input
                .workers
                .iter()
                .map(|w| (w.0 as usize, w.2.clone()))
                .collect();
            input.staging = stage::emit(&plans, &workers).map_err(Failure::InvalidPlan)?;
            input.stage_checks = stage::checks(&plans, &workers.keys().copied().collect())
                .map_err(Failure::InvalidPlan)?;
        }
        if !overlays.is_empty() {
            input.overlay = overlay::emit(overlays).map_err(Failure::InvalidPlan)?;
        }
        let (module, entries) = frames::compile(input).map_err(Failure::InvalidPlan)?;
        Ok((module, entries, windows.notes))
    }
}
