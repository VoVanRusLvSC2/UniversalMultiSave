//! Read-only scenario inventory. All Galaxy and layout inputs are map data.
//! Only the compiler installation may supply the Recovery language tools.
pub mod conversion;
pub mod handlers;
mod linked;
use crate::{
    components::{invalid, relative},
    dependencies::{self, Sources},
    layout_report::Report,
    sources,
};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use ums_galaxy::{
    effects::{
        dependencies::{self as effects, Library},
        Effects, LIBRARY_WAITS, NATIVE_WAITS,
    },
    frames,
    inline::Names,
    observers,
};
use ums_recovery::{
    analysis::Analysis,
    frontend::Frontend,
    query::{Cache, Session},
    Failure,
};

pub fn frontend(root: &Path) -> io::Result<Frontend> {
    let read = |file: &str| fs::read_to_string(root.join("catalog").join(file));
    Frontend::load(
        &root.join("frontend/recovery"),
        &read("sdk_types.json")?,
        &read("signatures.json")?,
    )
    .map_err(invalid)
}

fn failed(failure: Failure) -> io::Error {
    match failure {
        Failure::InvalidPlan(e) | Failure::Query(e) | Failure::Stack(e) => invalid(e),
    }
}

fn author<'s>(path: &str, text: &'s str) -> &'s str {
    if Path::new(path)
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("MapScript.galaxy"))
    {
        let marker = format!("void lib{}_InitLib (", observers::API);
        if let Some((_, tail)) = text.split_once(&marker) {
            if let Some(offset) = tail.find("// Global Structures") {
                return &tail[offset..];
            }
        }
    }
    text
}

fn engine(library: &Library) -> Effects {
    let waits = NATIVE_WAITS
        .split_whitespace()
        .chain(LIBRARY_WAITS.split_whitespace())
        .map(String::from)
        .chain(library.waits.iter().cloned())
        .collect();
    Effects::new(waits)
}

pub struct Compiler<'a> {
    syntax: Session,
    worker: Session,
    tools: &'a Frontend,
    cache: Cache,
    queries: crate::cache::queries::Queries,
    audit: Option<&'a Path>,
}

impl<'a> Compiler<'a> {
    pub fn new(tools: &'a Frontend) -> io::Result<Self> {
        Ok(Self {
            syntax: Session::new(tools.bundle("project").map_err(invalid)?, false),
            worker: Session::new(tools.bundle("worker").map_err(invalid)?, false),
            tools,
            cache: Cache::default(),
            queries: crate::cache::queries::Queries::configured(),
            audit: None,
        })
    }

    pub fn audit_all(mut self, data: Option<&'a Path>) -> Self {
        self.audit = data;
        self
    }

    fn tree(&mut self, source: &str) -> io::Result<Option<ums_galaxy::effects::Recovery>> {
        self.syntax
            .syntax(&self.cache, self.queries.policy(), source)
            .map_err(failed)
    }

    /// The standalone path derives wait effects from exactly the same files
    /// that will be used to resolve external declarations in the report.
    fn library(&mut self, inputs: &Sources) -> io::Result<Library> {
        let files = self
            .syntax
            .dependency_files(
                &self.cache,
                self.queries.policy(),
                inputs
                    .1
                    .iter()
                    .map(|(_, path, text)| (path.clone(), text.clone())),
            )
            .map_err(failed)?;
        Library::collect(&Effects::catalog(), files).map_err(invalid)
    }
    pub fn inspect(&mut self, root: &Path, inputs: &Sources) -> io::Result<Value> {
        let lib = self.library(inputs)?;
        self.report(root, inputs, &engine(&lib), &lib.waits)
    }

    pub fn report(
        &mut self,
        root: &Path,
        inputs: &Sources,
        engine: &Effects,
        extra: &Names,
    ) -> io::Result<Value> {
        let (files, external) = sources::local(root)?;
        let mut report = Report::read(root)?;
        for (number, path, text) in &inputs.1 {
            let name = inputs
                .0
                .get(*number)
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .ok_or_else(|| invalid("Invalid dependency root"))?;
            report.dependency(format!("{name}/{path}"), text);
        }
        let mut project = vec![];
        let mut joined = String::new();
        for (i, (path, raw)) in files.into_iter().enumerate() {
            let name = relative(root, &path)?;
            let text = author(&name, &raw);
            let tree = self.tree(text)?;
            let functions = if text.contains('{') {
                engine
                    .functions(text, tree.clone())
                    .map_err(invalid)?
                    .into_iter()
                    .map(|f| (f.name, f.calls, f.waits))
                    .collect()
            } else {
                vec![]
            };
            let observers = Analysis {
                frontend: self.tools,
                worker: &mut self.worker,
                cache: &self.cache,
                policy: self.queries.policy(),
            }
            .observed_names(text)
            .map_err(failed)?;
            let whole = if raw.len() == text.len() {
                tree
            } else {
                self.tree(&raw)?
            };
            report.script(name.clone(), text, functions, observers);
            if i > 0 {
                joined.push('\n');
            }
            joined.push_str(&raw);
            project.push((name, raw, whole));
        }
        let mut value = report.as_json();
        value["externalIncludes"] = serde_json::json!(external);
        value["waitCapacity"] = frames::CAPACITY.into();
        let tree = if project.len() == 1 {
            project[0].2.clone()
        } else {
            self.tree(&joined)?
        };
        let library = if joined.contains('{') {
            effects::report(engine, &joined, tree, extra).map_err(invalid)?
        } else {
            String::new()
        };
        value["libraryEffects"] = Value::Array(library.lines().map(Value::from).collect());
        let mut audit = self.audit.map(|_| linked::Audit::default());
        value["functions"] = effects::describe_with(engine, project, |p, s, f| {
            if let Some(audit) = &mut audit {
                audit.record(p, s, f);
            }
        })
        .map_err(invalid)?;
        if let Some((audit, data)) = audit.zip(self.audit) {
            audit.attach(
                &mut value,
                data,
                self.tools,
                &self.cache,
                self.queries.policy(),
                inputs,
            )?;
        }
        Ok(value)
    }
}

pub fn standalone(
    root: &Path,
    data: &Path,
    base: &Path,
    paths: Vec<PathBuf>,
    audit: bool,
) -> io::Result<Value> {
    // The Windows executable's main stack can be as small as the entire
    // Recovery VM stack budget. Leave native headroom so the VM can signal
    // recursion limits and retry deep trees on its isolated worker.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("ums-coverage".into())
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, move || {
                let tools = frontend(data)?;
                let config = std::env::var_os("UMS_GALAXY_SOURCES");
                let inputs = dependencies::load(base, config.as_deref(), paths)?;
                Compiler::new(&tools)?
                    .audit_all(audit.then_some(data))
                    .inspect(root, &inputs)
            })?
            .join()
            .map_err(|_| io::Error::other("Scenario analysis worker failed"))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_resolves_includes_external_waits_and_unicode_offsets() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&data).unwrap();
        fs::write(
            root.join("MapScript.galaxy"),
            "include \"Local\"\ninclude \"Unknown\"\n// 🪐\nvoid InitMap(){Start();}",
        )
        .unwrap();
        fs::write(
            root.join("Local.galaxy"),
            "void Start(){Delay(); DialogControlSetVisible(button,players,true);}",
        )
        .unwrap();
        let external = (
            vec![root.join("External")],
            vec![(
                0,
                "Delay.galaxy".into(),
                "void Delay(){Wait(1,c_timeGame);}".into(),
            )],
        );
        let result = Compiler::new(&tools)
            .unwrap()
            .inspect(root, &external)
            .unwrap();
        assert_eq!(
            result["functions"]["MapScript.galaxy:4:InitMap"]["canSuspend"],
            true
        );
        assert_eq!(
            result["files"]["Local.galaxy"]["observedCalls"]["DialogControlSetVisible"],
            1
        );
        assert_eq!(
            result["libraryEffects"][0],
            "LibraryEffect\t1\tDelay\tPossible suspension via dependency"
        );
        assert_eq!(result["externalIncludes"].as_array().unwrap().len(), 1);
        assert!(result.get("syntaxTrees").is_none());
        let mut linked = Compiler::new(&tools)
            .unwrap()
            .audit_all(Some(&data))
            .inspect(root, &external)
            .unwrap();
        let trees = linked["syntaxTrees"].as_object().unwrap();
        assert_eq!(trees.len(), 3);
        assert!(trees.contains_key("@dependency/0/Delay.galaxy"));
        assert!(linked["stateDependencies"].is_object());
        assert!(linked["audit"]["catalog"]["DialogControlSetVisible"].is_object());
        for key in ["audit", "syntaxTrees", "stateDependencies", "dataClasses"] {
            linked.as_object_mut().unwrap().remove(key).unwrap();
        }
        assert_eq!(linked, result);
        assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    }
}
