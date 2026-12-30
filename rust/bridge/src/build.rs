//! Keep the host interpreter unlocked for storage, validation and publication.
//! Only the scenario compiler, library cache and progress events call back into it.
use crate::maps::error;
use pyo3::prelude::*;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use ums_map::build::{self, Compiler, Environment};
use ums_map::evidence::Snapshot;
use ums_map::project::{self, Options, Project};

struct Host {
    progress: Py<PyAny>,
    compile: Py<PyAny>,
    library: Py<PyAny>,
}

impl Compiler for Host {
    fn progress(&self, stage: &str) -> io::Result<()> {
        Python::with_gil(|py| {
            self.progress
                .call1(py, (stage,))
                .map(|_| ())
                .map_err(io::Error::other)
        })
    }
    fn compile(
        &self,
        project: &Project,
        input: &Path,
        output: &Path,
        revision: &str,
    ) -> io::Result<()> {
        Python::with_gil(|py| {
            self.compile
                .call1(
                    py,
                    (
                        input,
                        output,
                        &project.id,
                        &project.title,
                        project.players.as_deref(),
                        revision,
                    ),
                )
                .map(|_| ())
                .map_err(io::Error::other)
        })
    }
    fn library(&self, path: &Path) -> io::Result<String> {
        Python::with_gil(|py| {
            self.library
                .call1(py, (path,))
                .and_then(|v| v.extract(py))
                .map_err(io::Error::other)
        })
    }
}

fn host_error(e: io::Error) -> PyErr {
    if let Some(exc) = e.get_ref().and_then(|v| v.downcast_ref::<PyErr>()) {
        return Python::with_gil(|py| exc.clone_ref(py));
    }
    error(e)
}

#[pyfunction]
#[pyo3(signature=(source,paths,id,players,basic,components,external,mods,progress,compile,library))]
#[allow(clippy::too_many_arguments)]
fn prepare_map(
    py: Python<'_>,
    source: PathBuf,
    paths: (PathBuf, PathBuf, PathBuf),
    id: String,
    players: Option<Vec<i32>>,
    basic: bool,
    components: bool,
    external: bool,
    mods: Vec<PathBuf>,
    progress: Py<PyAny>,
    compile: Py<PyAny>,
    library: Py<PyAny>,
) -> PyResult<PathBuf> {
    let options = Options {
        id,
        players,
        basic,
        components,
        external,
        mods,
    };
    let (adapter, storage, runtime) = paths;
    let host = Host {
        progress,
        compile,
        library,
    };
    py.allow_threads(move || {
        let env = Environment {
            adapter: &adapter,
            storage: &storage,
            runtime: &runtime,
        };
        let plan = Project::plan(&source, options)?;
        build::run(&plan, env, &host)
    })
    .map_err(host_error)
}

#[pyfunction]
fn edit_manifest(py: Python<'_>, source: PathBuf) -> PyResult<Option<String>> {
    py.allow_threads(|| project::manifest(&source).map(|d| d.map(|v| v.to_string())))
        .map_err(error)
}

#[pyfunction]
fn author_folder(source: PathBuf) -> PyResult<PathBuf> {
    project::author(&source).map_err(error)
}

#[pyfunction]
fn prepared_folder(source: PathBuf) -> PyResult<bool> {
    project::prepared(&source).map_err(error)
}

type SnapshotParts = (BTreeMap<String, String>, Vec<String>);
#[pyfunction]
#[pyo3(signature=(folder,report=None,role=""))]
fn script_snapshot(
    py: Python<'_>,
    folder: PathBuf,
    report: Option<PathBuf>,
    role: &str,
) -> PyResult<SnapshotParts> {
    py.allow_threads(|| {
        let snapshot = Snapshot::capture(&folder)?;
        if let Some(path) = report {
            let text = std::fs::read_to_string(path)?;
            snapshot.verify(text.trim_start_matches('\u{feff}'), role)?;
        }
        Ok((snapshot.files, snapshot.external))
    })
    .map_err(error)
}

#[pyfunction]
fn script_record(py: Python<'_>, folder: PathBuf, role: &str) -> PyResult<String> {
    py.allow_threads(|| Snapshot::capture(&folder).map(|s| s.record(role)))
        .map_err(error)
}

#[pyfunction]
#[pyo3(signature=(code,id,title,span=None))]
fn startup_actions(
    py: Python<'_>,
    code: &str,
    id: &str,
    title: &str,
    span: Option<(usize, usize)>,
) -> PyResult<(String, String)> {
    py.allow_threads(|| {
        use ums_map::startup;
        let text = startup::checked_insert(code, id, title, span)?;
        Ok((text, startup::start_actions(id, title, "")))
    })
    .map_err(error)
}

type Entry = (String, String, usize, usize, String, String, Vec<i32>);

#[pyfunction]
#[pyo3(signature=(ast,effects,folder,install,players))]
fn compiler_entry(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    effects: &crate::effects::Effects,
    folder: PathBuf,
    install: Option<(String, String)>,
    players: Option<Vec<i32>>,
) -> PyResult<Entry> {
    ast.with(py, move |a| {
        let identity = install
            .as_ref()
            .map(|(id, title)| (id.as_str(), title.as_str()));
        let e = ums_map::gui::entry::prepare(a, &effects.0, &folder, identity, players.as_deref())?;
        Ok((
            e.document,
            e.source,
            e.trigger,
            e.action,
            e.id,
            e.review,
            e.slots.into_iter().map(i32::from).collect(),
        ))
    })
}

#[pyfunction]
fn install_startup(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    effects: &crate::effects::Effects,
    folder: PathBuf,
    id: &str,
    title: &str,
    in_memory: bool,
) -> PyResult<Option<String>> {
    ast.with(py, move |a| {
        ums_map::gui::stage::install(a, &effects.0, &folder, id, title, in_memory)
    })
}

#[pyfunction]
fn expose_checked(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    effects: &crate::effects::Effects,
    folder: PathBuf,
) -> PyResult<()> {
    ast.with(py, move |a| {
        ums_map::gui::stage::expose(a, &effects.0, &folder)
    })
}

type StartupPlan = (
    usize,
    usize,
    String,
    String,
    Vec<ums_map::gui::transaction::Patch>,
);

#[pyfunction]
#[pyo3(signature=(xml,slots,source=None,map_id=None))]
fn gui_startup(
    py: Python<'_>,
    xml: &str,
    slots: Vec<u8>,
    source: Option<&str>,
    map_id: Option<&str>,
) -> PyResult<StartupPlan> {
    use ums_map::gui::startup;
    let prepared = py
        .allow_threads(|| match (source, map_id) {
            (Some(code), None) => startup::prepare(xml, code, &slots),
            (None, Some(id)) => startup::plan(xml, id, &slots),
            _ => Err("Expected either a Galaxy source or a map ID.".into()),
        })
        .map_err(pyo3::exceptions::PyValueError::new_err)?;
    Ok((
        prepared.trigger,
        prepared.action,
        prepared.map_id,
        prepared.review,
        prepared.changes.patches(),
    ))
}

#[pyfunction]
#[pyo3(signature=(code,expected_id=None))]
fn load_site(
    py: Python<'_>,
    code: &str,
    expected_id: Option<&str>,
) -> PyResult<(usize, usize, String)> {
    py.allow_threads(|| {
        ums_galaxy::linker::load_site(code, expected_id)
            .map(|site| (site.start, site.end, site.id.to_owned()))
    })
    .map_err(pyo3::exceptions::PyValueError::new_err)
}

#[pyfunction]
fn preload_actions(
    py: Python<'_>,
    id: &str,
    slots: Vec<u8>,
    used: Vec<String>,
) -> PyResult<(String, String)> {
    py.allow_threads(|| {
        let plan = ums_map::startup::preloads(id, &slots, &used.into_iter().collect())?;
        Ok((plan.action, plan.elements))
    })
    .map_err(error)
}

#[pyfunction]
fn expose_script(py: Python<'_>, folder: PathBuf) -> PyResult<()> {
    py.allow_threads(|| ums_map::script::expose(&folder))
        .map_err(error)
}

#[pyfunction]
fn bank_document(py: Python<'_>, text: &str, id: &str, slots: Vec<u8>) -> PyResult<String> {
    py.allow_threads(|| ums_map::publication::bank_document(text, id, &slots))
        .map_err(error)
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn write_scenario(
    py: Python<'_>,
    source: PathBuf,
    target: PathBuf,
    id: &str,
    slots: Vec<u8>,
    triggers: &str,
    code: &str,
    review: &str,
    locals: BTreeMap<String, String>,
    helper: bool,
    adapter: bool,
) -> PyResult<()> {
    py.allow_threads(|| {
        ums_map::publication::Scenario {
            id,
            slots: &slots,
            triggers,
            code,
            review,
            locals: &locals,
            helper,
            adapter,
        }
        .publish(&source, &target)
    })
    .map_err(error)
}

type ScenarioFiles = (PathBuf, PathBuf, String, Vec<u8>);
use std::collections::{HashMap, HashSet};
use ums_map::publication::completion::{Expanded, Program};
use ums_recovery::analysis::library_observers::Sources;
type AuditInputs = (Sources, HashSet<String>, bool);
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
struct ExpandedInputs {
    hooks: ums_galaxy::transfer::lifecycle::Hooks,
    panels: Vec<ums_galaxy::frames::panels::Local>,
    facts: ums_galaxy::events::rewind::Facts,
    required: Vec<ums_galaxy::events::rewind::Listener>,
    modes: HashMap<String, String>,
    repaint: String,
    visual_report: String,
    event_report: String,
    wait_report: String,
    clocks: String,
    has_workers: bool,
    camera: bool,
}
type EditorInputs = (String, HashSet<String>, Vec<(String, String)>, bool);
type ScriptInputs = (String, String, String, Option<bool>);

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn complete_scenario(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    effects: &crate::effects::Effects,
    files: ScenarioFiles,
    xml: String,
    code: String,
    scripts: ScriptInputs,
    editor: EditorInputs,
    reports: (String, String),
    locals: Sources,
    audit: AuditInputs,
    expanded: Option<ExpandedInputs>,
) -> PyResult<()> {
    use pyo3::exceptions::PyValueError;
    let (source, target, id, slots) = files;
    let (adapter, workers, events, cinema) = scripts;
    let (load, required, external, films) = editor;
    let (bank_review, review) = reports;
    let (originals, helpers, strict) = audit;
    let expanded = if let Some(ExpandedInputs {
        hooks,
        panels,
        facts,
        required,
        modes,
        repaint,
        visual_report,
        event_report,
        wait_report,
        clocks,
        has_workers,
        camera,
    }) = expanded
    {
        let phase = ums_galaxy::transfer::lifecycle::handlers(
            &clocks,
            !events.is_empty(),
            has_workers,
            camera,
            &wait_report,
        )
        .map_err(PyValueError::new_err)?;
        Some(Expanded {
            phase,
            hooks,
            panels,
            facts,
            required,
            modes,
            repaint,
            visual_report,
            event_report,
            wait_report,
        })
    } else {
        None
    };
    let program = Program {
        xml,
        code,
        load,
        adapter,
        workers,
        events,
        cinema,
        films,
        required,
        external,
        review,
        bank_review,
        locals,
        originals,
        helpers,
        strict,
        expanded,
    };
    let (xml, compiled) = ast.with(py, |a| program.complete(a, &effects.0, &id))?;
    py.allow_threads(|| {
        ums_map::publication::publish_linked(&source, &target, &id, &slots, &xml, &compiled)
    })
    .map_err(error)
}

use ums_recovery::analysis::panels::{Label, Panels, Recipe, Variant};
type PanelProjection = (String, Vec<Recipe>, Vec<Label>, Vec<Variant>);
#[pyfunction]
fn retained_panels(
    py: Python<'_>,
    ast: &crate::queries::analysis::RecoveryAnalysis,
    source: String,
    others: Vec<String>,
    facts: Option<String>,
) -> PyResult<PanelProjection> {
    ast.with(py, move |a| {
        let mut out = Panels::default();
        let body = if let Some(data) = facts {
            let facts = serde_json::from_str(&data)
                .map_err(|e| ums_recovery::Failure::Query(e.to_string()))?;
            a.retain_variants(&source, &facts, &others, &mut out)?
        } else {
            a.retain_labels(&source, &others, &mut out)?
        };
        Ok((body, out.families, out.labels, out.variants))
    })
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(startup_actions, module)?)?;
    module.add_function(wrap_pyfunction!(load_site, module)?)?;
    module.add_function(wrap_pyfunction!(install_startup, module)?)?;
    module.add_function(wrap_pyfunction!(expose_checked, module)?)?;
    module.add_function(wrap_pyfunction!(compiler_entry, module)?)?;
    module.add_function(wrap_pyfunction!(gui_startup, module)?)?;
    module.add_function(wrap_pyfunction!(preload_actions, module)?)?;
    module.add_function(wrap_pyfunction!(retained_panels, module)?)?;
    module.add("LIBRARY_WAITS", ums_galaxy::effects::LIBRARY_WAITS)?;
    module.add("NATIVE_WAITS", ums_galaxy::effects::NATIVE_WAITS)?;
    module.add_function(wrap_pyfunction!(expose_script, module)?)?;
    module.add_function(wrap_pyfunction!(bank_document, module)?)?;
    module.add_function(wrap_pyfunction!(complete_scenario, module)?)?;
    module.add_function(wrap_pyfunction!(write_scenario, module)?)?;
    module.add_function(wrap_pyfunction!(prepare_map, module)?)?;
    module.add_function(wrap_pyfunction!(author_folder, module)?)?;
    module.add_function(wrap_pyfunction!(prepared_folder, module)?)?;
    module.add_function(wrap_pyfunction!(edit_manifest, module)?)?;
    module.add_function(wrap_pyfunction!(script_snapshot, module)?)?;
    module.add_function(wrap_pyfunction!(script_record, module)?)?;
    Ok(())
}
