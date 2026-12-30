//! Native wizard jobs. The window owns the receiving end and never passes
//! an HWND to a worker. World checkpoints require an explicit choice.
use crate::{
    archive, basic,
    build::{self, Compiler, Environment},
    coverage, export,
    project::{self, Options, Project},
    tree,
    wizard::{Job, PUBLISH},
};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{mpsc::Sender, Arc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Analyze,
    World,
    Expanded,
    Repack,
    Remove,
}

pub struct Request {
    pub action: Action,
    pub source: PathBuf,
    pub storage: PathBuf,
    pub install: PathBuf,
    pub backup: Option<PathBuf>,
    pub id: String,
    pub slots: String,
    pub mods: Vec<PathBuf>,
}
#[derive(Debug)]
pub struct ResultFile {
    pub path: PathBuf,
    pub summary: String,
}
pub enum Update {
    Stage(String),
    Done(io::Result<ResultFile>),
}

struct Worker {
    install: PathBuf,
    job: Arc<Job>,
    tx: Sender<Update>,
}
impl Compiler for Worker {
    fn progress(&self, stage: &str) -> io::Result<()> {
        self.job.progress(stage)?;
        self.tx
            .send(Update::Stage(stage.into()))
            .map_err(|_| io::Error::other("Wizard closed"))
    }
    fn compile(
        &self,
        project: &Project,
        input: &Path,
        output: &Path,
        revision: &str,
    ) -> io::Result<()> {
        if !project.basic {
            self.progress("Compiling Expanded handlers, field transfers and editor triggers")?;
            return coverage::handlers::native::Native {
                adapter: &self.install.join("packer/sc2-mcp-archive.exe"),
                data: &self.install.join("ums_scenario"),
                base: &self.install,
            }
            .compile(project, input, output, revision);
        }
        self.progress("Preparing world checkpoints")?;
        basic::compile(project, input, output)
    }
}
impl Request {
    pub fn start(self, job: Arc<Job>, tx: Sender<Update>) -> io::Result<()> {
        std::thread::Builder::new()
            .name("ums-wizard".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let worker = Worker {
                    job,
                    tx,
                    install: self.install.clone(),
                };
                let result = self.execute(&worker);
                let _ = worker.tx.send(Update::Done(result));
            })?;
        Ok(())
    }
    fn execute(self, worker: &Worker) -> io::Result<ResultFile> {
        let adapter = self.install.join("packer/sc2-mcp-archive.exe");
        let runtime = self.install.join("UniversalMultiSave.SC2Mod");
        let env = Environment {
            adapter: &adapter,
            storage: &self.storage,
            runtime: &runtime,
        };
        worker.progress("Reading map")?;
        match self.action {
            Action::Analyze => self.analyze(worker, &adapter),
            Action::Remove => {
                worker.progress(PUBLISH)?;
                let path = export::clean_copy(
                    &self.source,
                    self.backup.as_deref(),
                    &self.storage,
                    &adapter,
                )?;
                Ok(ResultFile {
                    path,
                    summary: "Clean copy created".into(),
                })
            }
            Action::World | Action::Expanded | Action::Repack => {
                if project::manifest(&self.source)?.is_some() && self.action == Action::World {
                    return Err(io::Error::other(
                        "Use the expanded compiler for this Edit project.",
                    ));
                }
                let plan = Project::plan(
                    &self.source,
                    Options {
                        basic: self.action == Action::World,
                        id: self.id.trim().into(),
                        players: super::slots(&self.slots)?,
                        mods: self.mods,
                        ..Default::default()
                    },
                )?;
                if self.action == Action::Expanded && plan.repack {
                    return Err(io::Error::other(
                        "Choose an editable source for Expanded compilation",
                    ));
                }
                if self.action == Action::Repack && !plan.repack {
                    return Err(io::Error::other("Choose a prepared component folder."));
                }
                let path = build::run(&plan, env, worker)?;
                Ok(ResultFile {
                    path,
                    summary: "Game copy created".into(),
                })
            }
        }
    }
    fn analyze(&self, worker: &Worker, adapter: &Path) -> io::Result<ResultFile> {
        let folder = self.storage.join("reports");
        std::fs::create_dir_all(&folder)?;
        let temp = tempfile::Builder::new()
            .prefix("analysis-")
            .tempdir_in(&folder)?;
        let extracted = tempfile::tempdir()?;
        let input = extracted.path().join("input.SC2Map");
        archive::stage(&self.source, &input, adapter)?;
        worker.progress("Reading Galaxy, libraries and layout files")?;
        let mut report = coverage::standalone(
            &input,
            &self.install.join("ums_scenario"),
            &self.install,
            self.mods.clone(),
            true,
        )?;
        let original = crate::sources::local(&input)?.0;
        worker.progress("Compiling scenario handlers")?;
        let compile = || {
            let project = Project::plan(
                &self.source,
                Options {
                    id: self.id.trim().into(),
                    players: super::slots(&self.slots)?,
                    mods: self.mods.clone(),
                    ..Default::default()
                },
            )?;
            coverage::handlers::compile_staged(
                &project,
                &input,
                adapter,
                &self.install.join("ums_scenario"),
                &self.install,
            )
        };
        // Analysis stays available when a map is readable but not editable.
        let status = match compile() {
            Ok(module) => {
                let frames = &module.output.runtime.frames;
                let notes = module
                    .output
                    .notes
                    .iter()
                    .chain(&frames.notes)
                    .collect::<Vec<_>>();
                let blocked = notes
                    .iter()
                    .filter(|row| row.starts_with("Blocked\t"))
                    .count();
                report["editorStorage"] = serde_json::json!({
                    "revision":module.revision,"pins":module.pins.len(),"fields":module.fields.len()
                });
                report["scriptStorage"] = serde_json::json!({
                    "scope":"map-custom-scripts-and-local-includes",
                    "fields":module.state.plan.storage.fields.len(),
                    "handleHints":module.state.hints.len(),
                    "warnings":module.state.plan.warnings,
                    "bankDiagnostics":module.state.plan.banks
                });
                report["handlerCompilation"] = serde_json::json!({
                    "workers":frames.workers.len(), "waitSites":module.wait_sites,
                    "blocked":blocked, "notes":notes, "transfers":module.transfer_summary()
                });
                format!(
                    "{} workers, {} wait sites, {blocked} blockers",
                    frames.workers.len(),
                    module.wait_sites
                )
            }
            Err(e) => {
                report["handlerCompilation"] = serde_json::json!({"error":e.to_string()});
                "Handler compilation failed. See the report.".to_string()
            }
        };
        worker.progress("Writing analysis and syntax trees")?;
        let (functions, calls, _, _) = tree::summary(&report)?;
        let path = temp.path().join("tree.html");
        tree::write_snapshot(&input, original, &report, &path)?;
        let mut json = std::io::BufWriter::new(std::fs::File::create_new(
            temp.path().join("analysis.json"),
        )?);
        serde_json::to_writer(&mut json, &report)?;
        std::io::Write::flush(&mut json)?;
        drop(json);
        worker.progress(PUBLISH)?;
        let _ = temp.keep();
        Ok(ResultFile {
            path,
            summary: format!("{functions} functions, {calls} calls. {status}"),
        })
    }
}
