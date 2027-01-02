//! Compile one Expanded handler module. Both Recovery sessions and all
//! mutable editor state stay inside this call until final verification.
use super::{
    assembly::{self, Assembly},
    dispatch::{Batch, Environment},
    document::{
        extras,
        scripts::{Scripts, TextEdit},
    },
    receipts::{Family, Receipt},
    runtime::{Dispatch, Runtime},
    transaction::Patch,
    workers,
};
use crate::library::lower;
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    effects::Effects,
    frames::{
        self, control_slots::Registry, entry::Catalog, models::Timed, publish,
        recursive::inventory, registrations::Names, scroll::Claims,
    },
    inventory::region_keys::{Keys, Startup},
};
use ums_recovery::{
    analysis::{
        compile::{Features, Frame, Source},
        markers::Mode,
        readers::Definition,
        Analysis,
    },
    Failure,
};

pub struct Project {
    pub xml: String,
    pub code: String,
    pub files: Vec<(String, String)>,
    pub local: String,
}

#[derive(Default)]
pub struct Options<'a> {
    /// The caller already checked this XML against the original export.
    /// Repeating that pass without its reference could undo a rejected pin.
    pub records_checked: bool,
    pub helpers: Vec<inventory::Named>,
    pub dependencies: Vec<Definition>,
    pub waits: Names,
    pub controls: HashMap<String, Names>,
    pub registry: Option<&'a Registry>,
    pub shapes: BTreeMap<String, String>,
    pub timed: Timed,
    pub markers: Names,
    pub regions: Vec<i32>,
    pub startup_regions: Vec<Startup>,
    pub doodads: Vec<u32>,
    pub film: bool,
    pub screens: bool,
    pub closed: bool,
    pub claims: Option<Claims>,
    pub libraries: lower::Candidates,
    pub callbacks: Vec<String>,
}

pub struct Compiler<'a> {
    pub effects: &'a Effects,
    pub events: &'a Catalog,
    pub options: Options<'a>,
}

/// Existing editor hosts apply the same transactions in order to retain
/// their node identities. Native callers can directly use the finished XML.
pub struct Output {
    pub xml: String,
    pub edits: Vec<(Vec<Patch>, Vec<TextEdit>)>,
    pub code: String,
    pub files: Vec<(usize, String)>,
    pub routes: publish::Closed,
    pub receipts: Vec<Receipt>,
    pub runtime: assembly::ResultSet,
    pub notes: Vec<String>,
}

struct Helpers {
    graph: inventory::Graph,
    readers: Names,
}

impl Compiler<'_> {
    fn helpers(
        &self,
        tree: &mut Analysis<'_>,
        ast: &mut Analysis<'_>,
        code: &str,
        local: &str,
    ) -> Result<Helpers, Failure> {
        let mut graph =
            tree.helper_graph(self.effects, code, local, self.options.helpers.clone())?;
        let mut definitions = self.options.dependencies.clone();
        definitions.append(&mut graph.readers);
        let readers = ast.map_readers(definitions)?;
        Ok(Helpers { graph, readers })
    }

    fn environment<'a>(
        &'a self,
        helpers: &'a Helpers,
        source: &'a Source,
        original: &'a Source,
        local: &'a str,
        floor: u32,
        features: Features,
    ) -> Environment<'a> {
        Environment {
            frame: Frame {
                name: "",
                owner: 0,
                body: "",
                source,
                effects: self.effects,
                catalog: self.events,
                registry: self.options.registry,
                readers: Some(helpers.readers.clone()),
                shapes: self.options.shapes.clone(),
                controls: Names::new(),
                bind: false,
                staging: true,
                film: self.options.film,
                timed: self.options.timed.clone(),
            },
            features,
            original,
            local,
            helpers: &helpers.graph.index,
            floor,
            allow_doodads: !self.options.doodads.is_empty(),
        }
    }

    fn features(
        &self,
        tree: &mut Analysis<'_>,
        ast: &mut Analysis<'_>,
        source: &str,
        code: &str,
        local: &str,
    ) -> Result<Features, Failure> {
        let mut markers = self.options.markers.clone();
        markers.retain(|name| !local.contains(name));
        let mut timed = Names::new();
        if !markers.is_empty() {
            let syntax = tree.worker.syntax(tree.cache, tree.policy, source)?;
            let functions = self
                .effects
                .functions(source, syntax)
                .map_err(Failure::InvalidPlan)?;
            if functions.iter().any(|f| {
                matches!(
                    f.name.as_str(),
                    "PingSetPosition" | "PingLastCreated" | "libNtve_gf_CreatePingFacingAngle"
                )
            }) {
                markers.clear();
            } else if code.contains("PingSetPosition")
                && ![
                    "UMSP50_",
                    "umsp50",
                    "UMSM50_",
                    "umsm50",
                    "uwMarkerSerial",
                    "uwMarkerRef",
                ]
                .iter()
                .any(|s| source.contains(s))
            {
                timed.extend(
                    ast.marker_inventory(code, true, Mode::Readback)?
                        .timed
                        .into_iter()
                        .map(|t| t.0),
                );
            }
        }
        Ok(Features {
            markers,
            timed,
            screen_plans: false,
            overlays: true,
        })
    }

    pub fn compile(
        self,
        tree: &mut Analysis<'_>,
        ast: &mut Analysis<'_>,
        project: Project,
    ) -> Result<Output, Failure> {
        let Project {
            mut xml,
            code,
            files,
            local,
        } = project;
        // Use the exact same include order for discovery and compilation.
        let local = if files.is_empty() {
            local
        } else {
            files
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let mut edits = Vec::new();
        if !self.options.records_checked {
            let (fields, _) = super::records::document::prepare(ast, &xml, &code, None)?;
            edits.push((
                fields.stage(&mut xml).map_err(Failure::InvalidPlan)?,
                vec![],
            ));
        }
        let mut helpers = self.helpers(tree, ast, &code, &local)?;
        let inputs = workers::Inputs {
            effects: self.effects,
            catalog: self.events,
            helpers: &helpers.graph.index,
            readers: &helpers.readers,
            shapes: self.options.shapes.clone(),
            timed: self.options.timed.clone(),
        };
        let (code, startup, mut extra, owners) = extras::compile(ast, inputs, &xml, code)?;
        let startup = startup.stage(&mut xml).map_err(Failure::InvalidPlan)?;
        edits.push((startup, vec![]));
        let first = owners.first_free() as usize + extra.len();
        let original = Source::new(format!("{code}\n{local}"));
        let mut features = self.features(tree, ast, &original.code, &code, &local)?;
        let mut includes = files
            .iter()
            .map(|(_, text)| text.clone())
            .collect::<Vec<_>>();
        let scripts = Scripts::read(&xml, files).map_err(Failure::InvalidPlan)?;
        let local_plan = scripts.sources().discover(
            tree,
            &original.code,
            &code,
            self.effects,
            helpers.graph.ordered.iter().cloned().collect(),
            self.options.waits.clone(),
            first,
        )?;
        let env = self.environment(
            &helpers,
            &original,
            &original,
            "",
            local_plan.floor(),
            features.clone(),
        );
        let compiled = local_plan
            .compile(ast, env, &self.options.controls)?
            .publish(tree, self.options.closed)?;
        let mut notes = compiled.routes.notes;
        let mut unsafe_handles = compiled.routes.unsafe_handles;
        let links = compiled.links;
        let mut changes = scripts.finish(
            ast,
            compiled.code,
            compiled.includes,
            compiled.scripts,
            compiled.routes.unstable,
        )?;
        for (index, text) in &changes.files {
            includes[*index] = text.clone();
        }
        if changes.observed {
            helpers = self.helpers(tree, ast, &changes.code, &includes.join("\n"))?;
        }
        xml = changes.editor_xml(&xml).map_err(Failure::InvalidPlan)?;
        edits.push((changes.edits.patches(), changes.text));
        notes.append(&mut changes.notes);
        let current = Source::new(changes.code);
        let batch = Batch::discover(
            tree,
            &current.code,
            &owners,
            self.effects,
            &helpers.graph.index,
            self.options.film,
            links.recursive,
        )?;
        let batch = if batch.needs_document() {
            features.screen_plans = self.options.screens;
            let env =
                self.environment(&helpers, &current, &original, &local, links.floor, features);
            batch.compile(ast, env, &xml)?
        } else {
            batch
        };
        let (code, editor, out) = batch.finish(tree, &includes)?;
        let editor = editor.stage(&mut xml).map_err(Failure::InvalidPlan)?;
        edits.push((editor, vec![]));
        unsafe_handles.extend(out.blocked);
        notes.extend(out.notes);
        let mut primary = vec![];
        let mut receipts = vec![];
        for workers in [compiled.workers, out.workers] {
            let family = Family::collect(workers, !self.options.doodads.is_empty())
                .map_err(Failure::InvalidPlan)?;
            assembly::append_workers(&mut primary, &mut extra, family.primary, family.recursive)
                .map_err(Failure::InvalidPlan)?;
            receipts.extend(family.receipts);
        }
        let options = self.options;
        let region_count = options.regions.len();
        let regions = if primary
            .iter()
            .any(|w| w.4.iter().any(|(n, _)| n == "region"))
            || extra.iter().any(|w| w.4.iter().any(|(n, _)| n == "region"))
        {
            Some(
                Keys::new(options.regions, options.startup_regions)
                    .map_err(Failure::InvalidPlan)?,
            )
        } else {
            None
        };
        let global_cinema =
            frames::global_mode::instrument(&original.code, &code, &includes, &mut primary)
                .map_err(Failure::InvalidPlan)?;
        if global_cinema {
            notes.push(
                "CinematicMode\tGlobal\tImmediate all-player mode saved with wait frames".into(),
            );
        }
        let runtime = Runtime {
            input: frames::Input {
                global_cinema,
                workers: primary,
                skipped: u32::try_from(out.skipped)
                    .map_err(|_| Failure::InvalidPlan("Wait count overflow".into()))?,
                unsafe_handles: unsafe_handles.into_iter().collect(),
                observed: changes.observed,
                doodads: options.doodads,
                ..Default::default()
            },
            regions,
            plans: Default::default(),
            overlays: Default::default(),
            checks: vec![],
        };
        let dispatch = Dispatch {
            code: code.clone(),
            local,
            evidence: publish::Inputs {
                names: owners.names.into_iter().collect(),
                claims: options.claims,
                regions: region_count,
                slots: Default::default(),
                steps: Default::default(),
            },
            screens: Default::default(),
            declarations: vec![],
            guarded: out.guarded > 0,
            callbacks: options.callbacks,
        };
        let assembly = Assembly {
            runtime,
            dispatch,
            receipts: receipts.clone(),
            extra,
            lazy: links.lazy,
            bindings: links.bindings,
            compiler: lower::Compiler {
                source: &original,
                effects: self.effects,
                events: self.events,
                timed: options.timed,
            },
            candidates: options.libraries,
        };
        let runtime = assembly.finish(ast)?;
        Ok(Output {
            xml,
            edits,
            code,
            files: changes.files,
            routes: compiled.routes.closed,
            receipts,
            runtime,
            notes,
        })
    }
}

impl Output {
    pub(crate) fn stage(&mut self, patch: super::transaction::Transaction) -> Result<(), Failure> {
        let edits = patch.stage(&mut self.xml).map_err(Failure::InvalidPlan)?;
        if !edits.is_empty() {
            self.edits.push((edits, vec![]));
        }
        Ok(())
    }
}
