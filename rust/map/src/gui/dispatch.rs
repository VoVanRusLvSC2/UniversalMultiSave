//! Publish editor workers and fallback guards as one paired Galaxy/XML pass.
//! Keep source offsets in declaration order until all workers are audited.
//! A rejected handler must not contribute helper coverage or dispatch IDs.
pub mod local;
pub mod sources;
use super::{
    document::handlers::{Handlers, Owners as MapOwners},
    transaction::Transaction,
};
use ums_galaxy::{
    frames::{
        editor::{Candidates, Job, Libraries},
        gui::Edit,
        publish::independent_screen,
        recursive::{HelpersIndex, Owners},
        registrations::{patch, Names},
    },
    inline::Sites,
};
use ums_recovery::{
    analysis::{
        compile::{Children, Features, Frame, ResultFrame, Source},
        Analysis,
    },
    Failure,
};

pub type Worker = (u32, String, Option<String>, ResultFrame);

/// The map body and the pre-rewrite project have different symbol scopes.
/// A recursive child sees the original project, including local libraries.
pub struct Environment<'a> {
    pub frame: Frame<'a>,
    pub features: Features,
    pub original: &'a Source,
    pub local: &'a str,
    pub helpers: &'a HelpersIndex,
    pub floor: u32,
    pub allow_doodads: bool,
}

struct Attempt {
    children: Vec<(u32, String, String, ResultFrame)>,
    main: ResultFrame,
    chain: Sites,
    notes: Vec<String>,
}

impl Environment<'_> {
    fn expand(
        &self,
        ast: &mut Analysis<'_>,
        body: &str,
        nested: bool,
        owners: &Owners,
    ) -> Result<ums_recovery::analysis::compile::Batch, Failure> {
        if nested {
            let frame = Frame {
                body,
                source: self.original,
                owner: self.floor,
                ..self.frame.clone()
            };
            let features = Features {
                screen_plans: false,
                ..self.features.clone()
            };
            ast.children(
                frame,
                features,
                Children {
                    helpers: self.helpers,
                    owners: owners.clone(),
                    partition: false,
                    allow_doodads: self.allow_doodads,
                },
            )
        } else {
            Ok((body.to_owned(), vec![], vec![]))
        }
    }

    fn build(
        &self,
        ast: &mut Analysis<'_>,
        job: &mut Job,
        owners: &Owners,
    ) -> Result<Attempt, Failure> {
        let effects = self.frame.effects;
        let code = &self.frame.source.code;
        job.check(effects, self.helpers)
            .map_err(Failure::InvalidPlan)?;
        let (body, chain, children) = self.expand(ast, &job.body, job.nested, owners)?;
        let plan = job
            .prepare(effects, code, &body)
            .map_err(Failure::InvalidPlan)?;
        let frame = Frame {
            name: &job.name,
            owner: job.owner as u32,
            body: &plan.actions,
            ..self.frame.clone()
        };
        let mut features = self.features.clone();
        features.screen_plans &= independent_screen(self.local, &plan.actions);
        let main = ast.invocation(frame, features)?;
        let worker = &main.worker;
        let width = |key: &str| {
            worker
                .sizes
                .iter()
                .find(|(k, _)| k == key)
                .map_or(0, |(_, n)| *n)
        };
        if !self.allow_doodads && width("doodad") > 0 {
            return Err(Failure::InvalidPlan("unresolved placed doodad".into()));
        }
        let notes = job
            .audit(
                code,
                plan,
                &worker.script,
                worker.count,
                width("actor"),
                &chain,
            )
            .map_err(Failure::InvalidPlan)?;
        Ok(Attempt {
            main,
            children,
            chain,
            notes,
        })
    }
}

#[derive(Default)]
pub struct Published {
    pub workers: Vec<Worker>,
    pub blocked: Vec<String>,
    pub skipped: usize,
    pub guarded: usize,
    pub notes: Vec<String>,
}

/// Plan, lower and publish against the same source. Keeping the pending jobs
/// here prevents callers from publishing a half-compiled family.
pub struct Batch<'a> {
    source: &'a str,
    owners: &'a MapOwners,
    jobs: Vec<Job>,
    libraries: Libraries,
    recursive: Vec<(String, u32)>,
    handlers: Option<Handlers>,
    patches: Vec<Edit>,
    converted: Names,
    output: Published,
}

impl<'a> Batch<'a> {
    pub fn discover(
        tree: &mut Analysis<'_>,
        source: &'a str,
        owners: &'a MapOwners,
        effects: &ums_galaxy::effects::Effects,
        helpers: &HelpersIndex,
        film: bool,
        recursive: Vec<(String, u32)>,
    ) -> Result<Self, Failure> {
        let candidates = Candidates::scan(
            effects,
            source,
            &owners.names,
            owners.identifiers(),
            helpers,
        )
        .map_err(Failure::InvalidPlan)?;
        let spans = if candidates.needs_tree() {
            tree.editor_preambles(source)?
        } else {
            vec![]
        };
        let (jobs, libraries) = candidates.jobs(film, spans).map_err(Failure::InvalidPlan)?;
        Ok(Self {
            source,
            owners,
            jobs,
            libraries,
            recursive,
            handlers: None,
            patches: vec![],
            converted: Names::new(),
            output: Published::default(),
        })
    }

    pub fn needs_document(&self) -> bool {
        !self.jobs.is_empty()
    }

    fn handlers(&mut self) -> Result<&mut Handlers, String> {
        self.handlers
            .as_mut()
            .ok_or_else(|| "Missing editor document for trigger publication".into())
    }

    pub fn compile(
        mut self,
        ast: &mut Analysis<'_>,
        env: Environment<'_>,
        xml: &str,
    ) -> Result<Self, Failure> {
        if self.handlers.is_some() || env.frame.source.code != self.source {
            return Err(Failure::InvalidPlan(
                "Stale or repeated editor compilation".into(),
            ));
        }
        self.handlers = Some(Handlers::checked(xml, self.owners).map_err(Failure::InvalidPlan)?);
        let mut owners: Owners = self.recursive.iter().cloned().collect();
        for mut job in std::mem::take(&mut self.jobs) {
            let attempt = match env.build(ast, &mut job, &owners) {
                Ok(value) => value,
                // VM failures invalidate the analysis. Only a rejected plan can fall back.
                Err(Failure::InvalidPlan(reason)) => {
                    self.reject(job, &reason).map_err(Failure::InvalidPlan)?;
                    continue;
                }
                Err(other) => return Err(other),
            };
            let Attempt {
                children,
                mut main,
                chain,
                notes,
            } = attempt;
            let accepted = job
                .accept(&main.worker.script)
                .map_err(Failure::InvalidPlan)?;
            self.handlers()
                .and_then(|h| h.publish(&job.name, &accepted.uid, &accepted.invoke))
                .map_err(Failure::InvalidPlan)?;
            // No child owner or UI evidence is visible until the parent has
            // passed its site audit and both dispatch edits are available.
            for (slot, name, prologue, child) in children {
                owners.insert(name.clone(), slot);
                self.recursive.push((name.clone(), slot));
                self.output
                    .workers
                    .push((slot, name, Some(prologue), child));
            }
            main.worker.script = accepted.worker;
            self.patches.push(accepted.edit);
            self.converted
                .extend(chain.into_iter().map(|(name, _)| name));
            self.output
                .workers
                .push((job.owner as u32, job.name, None, main));
            self.output.notes.extend(notes);
        }
        Ok(self)
    }

    fn reject(&mut self, job: Job, reason: &str) -> Result<(), String> {
        let (body, guarded) = if job.body.contains("LoadUMS(") {
            (String::new(), 0)
        } else {
            self.handlers()?.guard(&job.name, &job.body)?
        };
        let (count, edit, notes) = job.reject(reason, body, guarded);
        self.output.skipped += count;
        self.output.guarded += guarded;
        self.output.blocked.push(job.name);
        self.patches.extend(edit);
        self.output.notes.extend(notes);
        Ok(())
    }

    pub fn finish(
        mut self,
        ast: &mut Analysis<'_>,
        includes: &[String],
    ) -> Result<(String, Transaction, Published), Failure> {
        if self.needs_document() {
            return Err(Failure::InvalidPlan("Uncompiled editor jobs".into()));
        }
        let source = self.source;
        let recursive = self.recursive;
        let libraries = self.libraries;
        self.patches.sort_by_key(|e| (e.0, e.1));
        let ranges = self.patches.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>();
        self.converted
            .extend(recursive.iter().map(|(name, _)| name.clone()));
        let out = &mut self.output;
        for (status, n, helper, reason) in
            ast.residual_waits(source, includes, &ranges, &self.converted)?
        {
            out.notes
                .push(format!("{status}\t{n}\t{helper} ({reason})"));
            if status == "NativeWait" {
                out.skipped += n;
            }
        }
        let code = patch(source, self.patches).map_err(Failure::InvalidPlan)?;
        for (handle, n) in libraries {
            out.notes
                .push(format!("LibraryWait\t{n}\t{handle} (outside map triggers)"));
            out.blocked.push(handle);
            out.skipped += n;
        }
        for (name, owner) in recursive {
            out.notes.push(format!("RecursiveEntry\t{owner}\t{name}"));
        }
        let edits = self.handlers.map(|mut h| h.finish()).unwrap_or_default();
        Ok((code, edits, self.output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::{document::extras, workers::Inputs};
    use ums_galaxy::{effects::Effects, frames::entry::Catalog};
    use ums_recovery::query::{Cache, Policy, Session};

    fn with_sessions(run: impl FnOnce(Analysis<'_>, Analysis<'_>, Effects, Catalog, HelpersIndex)) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let api = crate::coverage::frontend(&root).unwrap();
        let cache = Cache::default();
        let mut project = Session::new(api.bundle("project").unwrap(), false);
        let tree = Analysis {
            frontend: &api,
            worker: &mut project,
            cache: &cache,
            policy: Policy::Memory,
        };
        let mut worker = Session::new(api.bundle("worker").unwrap(), false);
        let ast = Analysis {
            frontend: &api,
            worker: &mut worker,
            cache: &cache,
            policy: Policy::Memory,
        };
        let effects = Effects::catalog();
        let catalog = Catalog::from_json(
            &std::fs::read_to_string(root.join("catalog/signatures.json")).unwrap(),
        )
        .unwrap();
        let helpers = HelpersIndex::new(Default::default(), Default::default(), Default::default());
        run(tree, ast, effects, catalog, helpers);
    }

    fn environment<'a>(
        source: &'a Source,
        effects: &'a Effects,
        catalog: &'a Catalog,
        helpers: &'a HelpersIndex,
        floor: u32,
    ) -> Environment<'a> {
        Environment {
            frame: Frame {
                owner: 0,
                name: "",
                body: "",
                source,
                effects,
                catalog,
                registry: None,
                readers: None,
                shapes: Default::default(),
                controls: Default::default(),
                bind: false,
                staging: true,
                film: false,
                timed: Default::default(),
            },
            features: Features::default(),
            original: source,
            local: "",
            helpers,
            floor,
            allow_doodads: true,
        }
    }

    #[test]
    fn local_registration_rejects_stale_source_or_slot_range() {
        with_sessions(|mut tree, mut ast, effects, catalog, helpers| {
            let code = r#"trigger h = null;
bool Pay(bool testConds,bool runActions){
    if (!runActions) {return true;}
    Wait(1.0,c_timeGame);
    Grant(3);
    return true;
}
void Register(){h=TriggerCreate("Pay");}"#;
            let source = Source::new(code.into());
            let other = Source::new(code.replace("Grant(3)", "Grant(4)"));
            let discover = |tree: &mut Analysis<'_>| {
                sources::Files {
                    includes: vec![],
                    scripts: vec![
                        ("A".into(), "void Other() {}".into()),
                        ("B".into(), code.into()),
                    ],
                }
                .discover(
                    tree,
                    &source.code,
                    code,
                    &effects,
                    Names::from(["Pay".into()]),
                    Names::new(),
                    7,
                )
                .unwrap()
            };
            let controls = Default::default();
            for (file, floor) in [(&other, 8), (&source, 7)] {
                let env = environment(file, &effects, &catalog, &helpers, floor);
                assert!(
                    matches!(discover(&mut tree).compile(&mut ast,env,&controls),Err(Failure::InvalidPlan(reason)) if reason=="Stale local callback environment")
                );
            }
            let plan = discover(&mut tree);
            assert_eq!(plan.floor(), 8);
            let env = environment(&source, &effects, &catalog, &helpers, plan.floor());
            let out = plan
                .compile(&mut ast, env, &controls)
                .unwrap()
                .publish(&mut tree, true)
                .unwrap();
            assert_eq!(
                out.links.bindings,
                [("Pay".into(), vec![(7, "h".into())])],
                "{:?}",
                out.routes.notes
            );
            assert_eq!(out.scripts.len(), 1);
            assert_eq!(out.scripts[0].0, 1);
            assert!(out.scripts[0].1.contains("UMSW_Run7();"));
            assert!(out.code.contains("UMSW_Run7();"));
            assert_eq!(
                out.workers[0].3.worker.script.matches("Grant(3);").count(),
                1
            );
        });
    }

    fn reward_project() -> (&'static str, &'static str) {
        let xml = r#"<TriggerData><Root><Item Type="Trigger" Id="A"/></Root>
            <Element Type="Trigger" Id="A"><Identifier>Pay</Identifier>
            <Action Type="FunctionCall" Id="W"/></Element>
            <Element Type="FunctionCall" Id="W"><FunctionDef Library="Ntve" Id="00000242"/></Element></TriggerData>"#;
        let code = r#"trigger gt_Pay;
bool gt_Pay_Func(bool testConds, bool runActions) {
    if (!runActions) {return true;}
    Wait(1.0, c_timeGame);
    Reward();
    return true;
}"#;
        (xml, code)
    }

    #[test]
    fn anonymous_children_keep_order_and_require_exclusive_ownership() {
        with_sessions(|mut tree, mut ast, _, _, _| {
            let code = r#"// 🌌
int[3] gv_window;
void Open(int i,bool show) {
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    gv_window[i]=DialogLastCreated();
    if (show) {
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),30,10,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),30,10,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");
    }
}
void Drop(int i) { DialogDestroy(gv_window[i]); }
"#;
            let paths = ["HUD.galaxy".to_string()];
            let ums_recovery::DialogProjection { body, slots, .. } = tree
                .private_dialogs(&[String::new(), code.into()], &paths, &mut ast)
                .unwrap()
                .unwrap();
            assert_eq!(slots.anonymous.len(), 2);
            assert_eq!(slots.recipes.len(), 3);
            for (i, (field, (parent, _, _))) in slots.anonymous.iter().enumerate() {
                assert!(field.ends_with(&format!("_{i}[]")));
                assert_eq!(parent, "gv_window[]");
                assert!(body.contains(&format!(
                    "{}[i]=UMSL47_RegisterControl(",
                    field.trim_end_matches("[]")
                )));
            }
            assert!(body.contains("gv_window[i]=UMSL47_DialogLastCreated()"));
            let other = "void Steal(){Read(gv_window[1]);}";
            assert!(tree
                .private_dialogs(&[other.into(), code.into()], &paths, &mut ast)
                .unwrap()
                .is_none());
        });
    }

    #[test]
    fn retained_panels_claim_every_child_and_reject_external_listeners() {
        with_sessions(|mut tree, mut ast, _, _, _| {
            let paths = ["UI.galaxy".to_string()];
            let variants = include_str!("../../../../src/tests/fixtures/variant-panels50.galaxy");
            let member = variants.replace("gv_panel", "gv_ui.lv_panel").replace(
                "int gv_ui.lv_panel;",
                "struct UI { int lv_panel; }; UI gv_ui;",
            );
            for (source, count) in [
                (
                    include_str!("../../../../src/tests/fixtures/delayed-label50.galaxy"),
                    1,
                ),
                (variants, 2),
                (member.as_str(), 2),
            ] {
                let plan = tree
                    .private_dialogs(&[String::new(), source.into()], &paths, &mut ast)
                    .unwrap()
                    .unwrap();
                assert_eq!(plan.panels.families.len(), count + 1);
                assert_eq!(plan.panels.labels.len() + plan.panels.variants.len(), 1);
                assert_eq!(plan.panels.families[0].3.len(), count);
                for child in &plan.panels.families[0].3 {
                    assert!(plan.body.contains(&format!("{child}=UMSL47_Claim")));
                }
                let listener = "void Listen(){TriggerAddEventDialogControl(t,1,1);}";
                let other = tree
                    .private_dialogs(&[listener.into(), source.into()], &paths, &mut ast)
                    .unwrap();
                assert!(other.is_none_or(|plan| plan.panels.families.is_empty()));
            }
        });
    }

    #[test]
    fn private_defaults_require_an_isolated_record_even_without_live_parents() {
        with_sessions(|mut tree, mut ast, _, _, _| {
            let code = r#"struct Panel { int icon; };
Panel gv_panel;
void Init(){ gv_panel.icon = c_invalidDialogControlId; }
void Release(int window){ DialogDestroy(window); }"#;
            let paths = ["UI.galaxy".to_string()];
            for (other, expected) in [
                ("", true),
                ("void Copy(){Read(gv_panel);}", false),
                ("void Drop(){DialogDestroy(1);}", false),
            ] {
                let mut handles = Default::default();
                tree.project_dialogs(&[other.into(), code.into()], &paths, &mut ast, &mut handles)
                    .unwrap();
                assert_eq!(
                    handles.vacant.contains_key("gv_panel.icon"),
                    expected,
                    "{other}"
                );
            }
        });
    }

    #[test]
    fn private_array_claims_preserve_the_callers_indices() {
        with_sessions(|mut tree, mut ast, _, _, _| {
            let code = r#"int gv_panel;
int[5][4] gv_buttons;
void Build(int x, int y) {
    DialogCreate(640, 480, c_anchorCenter, 0, 0, false);
    gv_panel = DialogLastCreated();
    DialogControlCreate(gv_panel, c_triggerControlTypeButton);
    gv_buttons[x][y] = DialogControlLastCreated();
}
void Drop() { DialogDestroy(gv_panel); }"#;
            let paths = ["UI.galaxy".to_string()];
            for (other, expected) in [
                ("", true),
                ("void Outside(){Read(gv_buttons[1][2]);}", false),
            ] {
                let item = tree
                    .private_dialogs(&[other.into(), code.into()], &paths, &mut ast)
                    .unwrap()
                    .unwrap();
                let claim = ums_galaxy::inventory::widget_sites::address(
                    "gv_buttons[][]",
                    "Control",
                    &["x".into(), "y".into()],
                );
                assert_eq!(
                    item.body.contains(&format!(
                        "UMSL47_Claim({claim},true,UMSL47_DialogControlLastCreated())"
                    )),
                    expected
                );
            }
        });
    }

    #[test]
    fn private_parent_requires_a_unique_provider_and_an_owned_dialog_recipe() {
        with_sessions(|mut tree, mut ast, _, _, _| {
            let code = r#"// 🌌
int gv_Window;
void Build() {
    DialogCreate(640, 480, c_anchorCenter, 0, 0, false);
    gv_Window = DialogLastCreated();
    DialogSetVisible(DialogLastCreated(), PlayerGroupAll(), true);
}
void Release() { DialogDestroy(gv_Window); }"#;
            let paths = ["UI.galaxy".to_string()];
            let ums_recovery::DialogProjection { body, .. } = tree
                .private_dialogs(&[String::new(), code.into()], &paths, &mut ast)
                .unwrap()
                .unwrap();
            assert!(body.contains("UMSL47_DialogDestroy(gv_Window)"));
            let recipe = ast.parent(body, "gv_Window").unwrap();
            assert!(recipe[0].is_array() && recipe[1].is_string());
            for other in [
                "void ReleaseOther(){DialogDestroy(x);}",
                "void Observe(){Read(gv_Window);}",
                "void DialogDestroy(int id){}",
            ] {
                assert!(tree
                    .private_dialogs(&[other.into(), code.into()], &paths, &mut ast)
                    .unwrap()
                    .is_none());
            }
        });
    }

    #[test]
    fn native_expanded_module_publishes_one_reward_after_wait() {
        use crate::gui::expanded::{Compiler, Project};
        with_sessions(|mut tree, mut ast, effects, events, _| {
            let (xml, code) = reward_project();
            let compiler = Compiler {
                effects: &effects,
                events: &events,
                options: Default::default(),
            };
            let output = compiler
                .compile(
                    &mut tree,
                    &mut ast,
                    Project {
                        xml: xml.into(),
                        code: code.into(),
                        files: vec![],
                        local: String::new(),
                    },
                )
                .unwrap();
            assert!(output.xml.contains("UMSW_"));
            assert!(output.code.contains("UMSW_Run1"));
            assert!(!output.code.contains("Reward();"));
            assert_eq!(output.runtime.frames.script.matches("Reward();").count(), 1);
            assert!(output.files.is_empty());
        });
    }

    #[test]
    fn native_editor_compiles_a_delayed_reward_and_rejects_unfinished_jobs() {
        with_sessions(|mut tree, mut ast, effects, catalog, helpers| {
            let readers = Default::default();
            let inputs = Inputs {
                effects: &effects,
                catalog: &catalog,
                helpers: &helpers,
                readers: &readers,
                shapes: Default::default(),
                timed: Default::default(),
            };
            let (xml, code) = reward_project();
            let (source, edits, startup, owners) =
                extras::compile(&mut ast, inputs, xml, code.into()).unwrap();
            let xml = edits.apply(xml).unwrap();
            assert!(startup.is_empty());
            let source = Source::new(source);
            let discover = |tree: &mut Analysis<'_>| {
                Batch::discover(
                    tree,
                    &source.code,
                    &owners,
                    &effects,
                    &helpers,
                    false,
                    vec![],
                )
                .unwrap()
            };
            assert!(
                matches!(discover(&mut tree).finish(&mut tree,&[]), Err(Failure::InvalidPlan(reason)) if reason=="Uncompiled editor jobs")
            );
            let env = environment(&source, &effects, &catalog, &helpers, owners.first_free());
            let batch = discover(&mut tree).compile(&mut ast, env, &xml).unwrap();
            let (code, edits, out) = batch.finish(&mut tree, &[]).unwrap();
            assert_eq!(out.workers.len(), 1, "{:?}", out.notes);
            assert!(out.blocked.is_empty());
            assert_eq!(out.skipped, 0);
            let (owner, name, _, result) = &out.workers[0];
            assert_eq!((*owner, name.as_str()), (1, "gt_Pay"));
            assert_eq!(result.worker.count, 1);
            assert_eq!(result.worker.script.matches("Reward();").count(), 1);
            assert!(!code.contains("Reward();"));
            assert!(edits.apply(&xml).unwrap().contains("UMSW_"));

            use crate::gui::{
                assembly::{append_workers, Assembly},
                receipts::Family,
                runtime::{Dispatch, Runtime},
            };
            let family = Family::collect(out.workers, true).unwrap();
            let mut extra = startup;
            let mut input = ums_galaxy::frames::Input::default();
            append_workers(
                &mut input.workers,
                &mut extra,
                family.primary,
                family.recursive,
            )
            .unwrap();
            let mut assembly = Assembly {
                runtime: Runtime {
                    input,
                    plans: Default::default(),
                    overlays: Default::default(),
                    regions: None,
                    checks: vec![],
                },
                dispatch: Dispatch {
                    code,
                    local: String::new(),
                    evidence: ums_galaxy::frames::publish::Inputs {
                        names: owners.names.into_iter().collect(),
                        claims: None,
                        slots: Default::default(),
                        steps: Default::default(),
                        regions: 0,
                    },
                    screens: Default::default(),
                    declarations: vec![],
                    guarded: out.guarded > 0,
                    callbacks: vec![],
                },
                receipts: family.receipts,
                extra,
                lazy: Default::default(),
                bindings: vec![],
                compiler: crate::library::lower::Compiler {
                    source: &source,
                    effects: &effects,
                    events: &catalog,
                    timed: Default::default(),
                },
                candidates: Default::default(),
            };
            // Receipts never leave the compiler before validation. Inject
            // malformed proofs directly where their identities are checked.
            for mode in ["duplicate", "missing", "handle", "width"] {
                let mut proofs = assembly.receipts.clone();
                match mode {
                    "duplicate" => proofs.push(proofs[0].clone()),
                    "missing" => proofs[0].owner = 999,
                    "handle" => proofs[0].handle.push_str("_other"),
                    "width" => proofs[0].widths.push(("int".into(), 999)),
                    _ => unreachable!(),
                }
                let err = assembly
                    .runtime
                    .attach(&mut assembly.dispatch, proofs)
                    .unwrap_err();
                assert!(err.contains(if mode == "missing" {
                    "missing worker for receipt"
                } else {
                    "stale or duplicate worker receipt"
                }));
                assert!(assembly.dispatch.evidence.slots.is_empty());
            }
            let script = assembly.finish(&mut ast).unwrap().frames.script;
            assert!(script.contains("bool UMSW_Run1("));
            assert_eq!(script.matches("Reward();").count(), 1);
        });
    }
}
