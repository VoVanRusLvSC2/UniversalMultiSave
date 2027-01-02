//! Seal generated handlers and the editable document in one pipeline.
//! No component is published while lifecycle validation can still fail.
use crate::gui::document;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};
use ums_galaxy::{
    effects::Effects,
    events::rewind::{self, Facts, Listener},
    frames::panels::{self, Local},
    linker::Scenario,
    transfer::{
        lifecycle::{self, HandlerPhase, Hooks},
        modules::campaign,
    },
};
use ums_recovery::{
    analysis::{compile::Validator, finish, library_observers::Sources, Analysis},
    Failure,
};

pub struct Expanded {
    pub phase: HandlerPhase,
    pub hooks: Hooks,
    pub panels: Vec<Local>,
    pub facts: Facts,
    pub required: Vec<Listener>,
    pub modes: HashMap<String, String>,
    pub repaint: String,
    pub visual_report: String,
    pub event_report: String,
    pub wait_report: String,
}

pub struct Program {
    pub xml: String,
    pub code: String,
    pub load: String,
    pub adapter: String,
    pub workers: String,
    pub events: String,
    pub cinema: Option<bool>,
    pub films: bool,
    pub required: HashSet<String>,
    pub external: Vec<(String, String)>,
    pub review: String,
    pub bank_review: String,
    pub locals: Sources,
    pub originals: Sources,
    pub helpers: HashSet<String>,
    pub strict: bool,
    pub expanded: Option<Expanded>,
}

impl Program {
    pub fn complete(
        self,
        ast: &mut Analysis,
        effects: &Effects,
        id: &str,
    ) -> Result<(String, finish::Output), Failure> {
        self.link(ast, effects, id, None)
    }

    /// The standalone pipeline has already applied condition and pause
    /// transactions while the original GUI owner indices were available.
    pub(crate) fn link(
        mut self,
        ast: &mut Analysis,
        effects: &Effects,
        id: &str,
        prepared: Option<(usize, usize)>,
    ) -> Result<(String, finish::Output), Failure> {
        let expanded = self.expanded.is_some();
        if let Some(spec) = self.expanded.take() {
            spec.apply(&mut self, ast, prepared)?;
        }
        let inspect_scripts = self.review.contains("CustomWait\t")
            || (!self.locals.is_empty() && self.review.contains("Blocked\t"));
        let scenario = Scenario {
            id,
            adapter: &self.adapter,
            workers: &self.workers,
            events: &self.events,
            cinema: self.cinema,
        };
        let (code, xml, counts) = document::export::link(
            ast,
            effects,
            &self.xml,
            &self.code,
            document::export::Plan {
                scenario,
                load: &self.load,
                required: self.required,
                inspect_scripts,
                watcher: document::scripts::WATCH_ID,
                external: self.external,
                expanded,
                films: self.films,
            },
        )?;
        self.bank_review.push_str(&self.review);
        self.bank_review.push_str(&counts);
        let output = ast.finish(
            effects,
            finish::Input {
                code,
                review: self.bank_review,
                locals: self.locals,
                originals: self.originals,
                helpers: self.helpers,
                expanded,
                strict: self.strict,
            },
        )?;
        Ok((xml, output))
    }
}

impl Expanded {
    fn apply(
        mut self,
        p: &mut Program,
        ast: &mut Analysis,
        prepared: Option<(usize, usize)>,
    ) -> Result<(), Failure> {
        let mut runtime = self.phase.early;
        runtime.push_str(&p.workers);
        let mut adapter = self.phase.late;
        adapter.push_str(&p.adapter);
        for (slot, calls) in self.phase.hooks {
            self.hooks.entry(slot).or_default().extend(calls);
        }
        p.review.push_str(&self.event_report);
        // Binding rows have already been consumed by the field compiler.
        for row in self
            .wait_report
            .split_inclusive('\n')
            .filter(|s| !s.starts_with("WaitControl48\t") && !s.starts_with("IndexedBorrow99\t"))
        {
            p.review.push_str(row);
        }
        if !self.panels.is_empty() {
            runtime = panels::rebind(&runtime, &self.panels).map_err(Failure::InvalidPlan)?;
        }
        let (workers, adapter, count) =
            campaign::workers(&runtime, &adapter).map_err(Failure::InvalidPlan)?;
        p.workers = workers;
        if count > 0 {
            writeln!(
                p.review,
                "AIWorkerCalls\t{count}\tObserved startup and rate settings"
            )
            .unwrap();
        }
        // Pause guards must resolve against the document after condition rewrites.
        let (conditions, guards) = if let Some(counts) = prepared {
            counts
        } else {
            let (code, n, tx) =
                document::conditions(&p.xml, &p.code).map_err(Failure::InvalidPlan)?;
            p.xml = tx.apply(&p.xml).map_err(Failure::InvalidPlan)?;
            let conditions = n;
            let (code, n, tx) = document::pause(&p.xml, &code, "").map_err(Failure::InvalidPlan)?;
            p.code = code;
            p.xml = tx.apply(&p.xml).map_err(Failure::InvalidPlan)?;
            (conditions, n)
        };
        writeln!(
            p.review,
            "PlacedConditions\t{conditions}\tRebound unit references"
        )
        .unwrap();
        p.review.push_str(&self.visual_report);
        writeln!(p.review, "PauseGuards\t{guards}\tMap event entry points").unwrap();
        let adapter = format!("{}\n{adapter}", self.repaint);
        let registered = ast.registered_handlers(&adapter)?;
        let patch = rewind::plan(
            &adapter,
            registered,
            self.facts,
            &self.required,
            &self.modes,
        )
        .map_err(Failure::InvalidPlan)?;
        for (slot, calls) in [
            ("before_load", patch.before),
            ("restore", patch.restore),
            ("install", patch.install),
        ] {
            self.hooks.entry(slot.into()).or_default().extend(calls);
        }
        p.review.push_str(&patch.report);
        p.adapter = lifecycle::bind(&patch.code, self.hooks).map_err(Failure::InvalidPlan)?;
        Validator::default().check(ast, &p.adapter)?;
        Ok(())
    }
}
