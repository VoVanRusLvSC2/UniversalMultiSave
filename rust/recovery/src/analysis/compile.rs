//! Compile a lowered trigger invocation in one pass across the Recovery and
//! Galaxy data structures. No intermediate frame crosses the host boundary.
use super::{Analysis, Failure, Scalar};
use std::collections::{BTreeMap, HashMap, HashSet};
use ums_galaxy::{
    effects::Effects,
    frames::{
        accounting,
        allocation::Counts,
        barriers,
        continuation::{self, emit::Worker, Program},
        control_slots::{Cell, Explicit, Registry, Steps},
        entry::Catalog,
        handoff::{stage::Case, Inputs, Pending},
        models::Timed,
        planning::{Captures, Entry, Reads},
        resume::{self, Input, Replay},
        visual::sequence::Sequence,
    },
    liveness::locals::{Handles, Pair, Storage},
};
mod context;
mod invocation;
mod nested;
pub use nested::{Batch, Children};
mod slots;
mod start;
pub use context::Source;
pub use invocation::{Features, ResultFrame, Validator};
pub use start::{ScreenEdit, ScreenPlan};
mod visual;
type Names = HashSet<String>;

#[derive(Clone)]
pub struct Frame<'a> {
    pub name: &'a str,
    pub owner: u32,
    pub source: &'a Source,
    pub body: &'a str,
    pub effects: &'a Effects,
    pub catalog: &'a Catalog,
    pub registry: Option<&'a Registry>,
    pub readers: Option<Names>,
    pub shapes: BTreeMap<String, String>,
    pub controls: Names,
    pub bind: bool,
    pub staging: bool,
    pub film: bool,
    pub timed: Timed,
}

struct Body {
    pub marker: bool,
    pub screen: bool,
    pub series: bool,
    pub parent: String,

    pub declarations: String,
    pub initial: String,
    pub actions: String,
    pub inline: Vec<String>,
    pub parked: Vec<Pair>,
    pub direct_timer: bool,
    pub timer_init: Vec<String>,
}

pub struct Compiled {
    pub script: String,
    pub count: usize,
    pub sizes: Counts,
    pub fields: Vec<Pair>,
    pub targets: Vec<(usize, (String, bool))>,
    pub profile: Option<String>,
    pub cases: Vec<Case>,
    pub explicit: Explicit,
    pub inferred: Vec<Cell>,
    pub steps: Steps,
}

impl Analysis<'_> {
    pub fn wait_program(&mut self, actions: &str, effects: &Effects) -> Result<Program, Failure> {
        let banks = self.bank_barriers(actions)?;
        let program =
            continuation::lower(actions, &banks, effects).map_err(Failure::InvalidPlan)?;
        let sites = program
            .rows
            .iter()
            .filter(|(_, tag, args)| {
                !args.is_empty() && matches!(tag.as_str(), "barrier" | "join" | "dialogue")
            })
            .count();
        barriers::verify(effects, actions, sites).map_err(Failure::InvalidPlan)?;
        Ok(program)
    }

    pub fn frame_sequence(
        &mut self,
        actions: &str,
        body: &str,
        p: &mut Program,
        s: &mut Storage,
    ) -> Result<Option<Sequence>, Failure> {
        if !ums_galaxy::frames::visual::sequence_candidate(actions) {
            return Ok(None);
        }
        let nodes = p.roots().map_err(Failure::InvalidPlan)?;
        let Some((seq, edits)) = self.panel(actions, &s.audiences, &nodes, &s.variables, body)?
        else {
            return Ok(None);
        };
        s.declarations
            .extend(p.apply_panel(edits).map_err(Failure::InvalidPlan)?);
        s.variables.retain(|(_, name)| !seq.samples.contains(name));
        Ok(Some(seq))
    }

    fn compile_frame(&mut self, mut frame: Frame<'_>, body: Body) -> Result<Compiled, Failure> {
        let Body {
            declarations,
            initial,
            actions,
            inline,
            mut parked,
            direct_timer,
            timer_init,
            parent,
            screen,
            marker,
            series,
        } = body;
        let code = frame.source.code.as_str();
        let timers = self.private_timers(&declarations, &initial, &actions)?;
        let (initial, areas) = self.initialize(
            (frame.name, frame.owner),
            &declarations,
            &initial,
            &actions,
            &timers,
            true,
        )?;
        let (actions, events) = frame
            .catalog
            .capture(&actions, direct_timer)
            .map_err(Failure::InvalidPlan)?;
        let actions = self.bank_aliases(&actions, &declarations, code)?;
        let (actions, decl) = self.scrolling(&actions, &declarations)?;
        let (actions, mut panel) = self.transient_panel(&actions, frame.body)?;
        if !panel.is_empty() {
            for field in ["uwPanel47Image", "uwPanel47Phase"] {
                parked.push(("int".into(), field.into()));
            }
        }
        let (actions, decl) = self.portraits(&actions, &decl)?;
        let extra = inline.join("\n");
        let context = format!("{decl}\n{extra}");
        let (actions, models) = self.frame_models(&actions, &context, &frame.timed)?;
        let borrowed = self.frame_actors(&actions, &context)?;
        let (actions, sounds, sound_flags) = self.sound_references(&borrowed.source, &context)?;
        let empty = Names::new();
        let shadow = if actions.contains("UnitLastCreated") && code.contains("UnitLastCreated") {
            &frame.source.facts(self)?.scope.functions
        } else {
            &empty
        };
        let (actions, decl) = self.frame_unit(&actions, &decl, code, shadow)?;
        let (mut actions, skip) = self.frame_skip(&actions, [&decl, &initial, code])?;
        let mut motion = self.frame_motion(&mut actions, &decl, code)?;
        let mut program = self.wait_program(&actions, frame.effects)?;
        let count = program.count;
        let decl = format!("{decl}\n{extra}");
        let group = if count == 3 {
            self.dialog_group(&decl, &actions)?
        } else {
            None
        };
        let captures = Captures {
            series,
            rectangles: areas.into_iter().collect(),
            actor_locals: borrowed.declarations,
            actor_cells: borrowed.cells,
            motion: motion
                .as_mut()
                .map(|m| (std::mem::take(&mut m.pose), std::mem::take(&mut m.inputs))),
            group: group
                .as_ref()
                .map(|g| (g.owner.clone(), g.inputs.clone(), g.replay.3.clone())),
            sound_flags,
            parked,
        };
        let handles = Handles {
            timers,
            sounds,
            borrowed: borrowed
                .origins
                .iter()
                .map(|(actor, _)| actor.clone())
                .collect(),
            ..Default::default()
        };
        let (mut store, initial) = captures
            .prepare(&decl, initial, &actions, &models, handles)
            .map_err(Failure::InvalidPlan)?;
        let image = self.floating_image(&store.declarations.join("\n"), &actions, code)?;
        let entry = Entry {
            image: image
                .as_ref()
                .map(|i| (i.replay.1.clone(), i.inputs.clone())),
            timer: !timer_init.is_empty(),
            events: events.clone(),
            skip: skip.clone(),
        };
        let use_image = entry
            .bind(&actions, &mut store)
            .map_err(Failure::InvalidPlan)?;

        // Constructors may be the last lexical use of a local before Wait.
        // Discover their dependencies before computing liveness or sharing slots.
        let pending = if !code.is_empty()
            && (actions.contains("BankLastCreated")
                || (actions.contains("LastCreated") && actions.contains("Dialog")))
        {
            let scope = &frame.source.facts(self)?.scope;
            self.pending(
                &mut program,
                code,
                frame.name,
                Inputs {
                    scope,
                    declarations: &decl,
                    scalars: &store.scalars,
                },
            )?
        } else {
            Pending::default()
        };

        let sequence = if panel.is_empty() {
            self.frame_sequence(&actions, frame.body, &mut program, &mut store)?
        } else {
            None
        };
        let reads = Reads {
            steps: count,
            handoffs: pending
                .items
                .iter()
                .map(|(pc, row)| (*pc, row.2.clone()))
                .collect(),
            profiles: pending
                .profiles
                .iter()
                .map(|(pc, (_, who))| (*pc, who.clone()))
                .collect(),
            skips: skip.iter().map(|(_, var, _)| var.clone()).collect(),
            audiences: sequence
                .as_ref()
                .map(|p| p.audiences.clone())
                .unwrap_or_default(),
            samples: sequence
                .as_ref()
                .map(|p| p.samples.iter().cloned().collect())
                .unwrap_or_default(),
        };
        let mut required = reads.finish(&mut store);
        let mut caption = Vec::new();
        if actions.contains("TextTagDestroy") {
            use ums_galaxy::frames::caption;
            caption::bind(&mut program, &mut store, &mut required, &mut caption)
                .map_err(Failure::InvalidPlan)?;
        }
        let space = slots::Space {
            data: store.variables,
            required,
            borrowed: borrowed.origins,
            models: !models.names().is_empty(),
            lines: program.sleeps,
            banks: program.banks,
            count,
        };
        let slots = space.assign(self, &mut frame, &decl, &initial, &actions)?;
        let layout = slots.plan;
        let fields: HashMap<_, _> = layout.fields.iter().cloned().collect();
        let flags = slots::variant_flags(&store.declarations, &actions)?;
        if let Some(seq) = &sequence {
            panel = seq.replay(&fields);
        }
        panel.extend(caption);
        let bookmark = frame.film
            && frame.body.contains("EventCutsceneBookmark")
            && accounting::bookmarks(code, frame.name).map_err(Failure::InvalidPlan)? != 0;
        let cases = if frame.staging && !pending.targets.is_empty() {
            self.staged(&pending, &fields, frame.body)?
        } else {
            vec![]
        };
        let replay = Replay {
            parent,
            screen,
            marker,
            profile: pending.label.is_some(),
            skip: !skip.is_empty(),
            flags,
            reset: store.resets,
            group: group.map(|g| g.replay),
            actors: borrowed.replay,
            models: models
                .replay(&layout.fields)
                .map_err(Failure::InvalidPlan)?,
            motion: motion.map(|m| m.replay),
            panel,
            image: image.filter(|_| use_image).map(|i| i.replay),
        };
        let worker = Worker {
            owner: frame.owner,
            trigger: frame.name.into(),
            fields: layout.fields.clone(),
            active: layout.active,
            live: slots.live,
            handoffs: pending
                .items
                .into_iter()
                .map(|(pc, row)| (pc, (row.0, (!frame.staging).then_some(row.1))))
                .collect(),
            claims: sequence.map(|s| s.claims()).unwrap_or_default(),
        };
        let input = Input {
            worker,
            replay,
            rows: program.rows,
            counts: layout.counts.clone(),
            movies: program.movies,
            profiles: pending.profiles,
            declarations: store.declarations,
            initial: initial
                .lines()
                .map(String::from)
                .chain(timer_init)
                .collect(),
            events,
            actions,
            bookmark,
        };
        let script = resume::compile(input).map_err(Failure::InvalidPlan)?;
        Ok(Compiled {
            script,
            count,
            sizes: layout.counts,
            fields: layout.fields,
            targets: pending.targets,
            profile: pending.label,
            cases,
            explicit: slots.explicit,
            inferred: slots.inferred,
            steps: slots.steps,
        })
    }
}
