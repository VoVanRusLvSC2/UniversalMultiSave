//! The native session owns its VM and the cache stores only typed results.
//! Keep the process lock outside the Python GIL, including lazy construction.
pub(crate) mod analysis;
use super::vm::{arguments, error, output};
use pyo3::{
    prelude::*,
    types::{PyDict, PyTuple},
};
use std::{
    path::PathBuf,
    sync::{LazyLock, Mutex},
};
use ums_recovery::{
    query::{Cache, Policy, Session, Storage},
    Failure,
};

static RESULTS: LazyLock<Cache> = LazyLock::new(Cache::default);
struct Files(PathBuf);
fn policy(disabled: bool, files: &Option<Files>) -> Policy<'_> {
    match files {
        _ if disabled => Policy::Disabled,
        Some(store) => Policy::Persistent(store),
        None => Policy::Memory,
    }
}
impl Storage for Files {
    fn read(&self, key: &str) -> Option<Vec<u8>> {
        ums_map::cache::read(&self.0.join(&key[..2]), key)
            .ok()
            .flatten()
    }
    fn write(&self, key: &str, value: &[u8]) {
        let _ = ums_map::cache::write(&self.0.join(&key[..2]), key, value);
    }
}
#[pyclass(frozen, module = "_ums_native")]
struct RecoverySession(Mutex<Session>);
impl RecoverySession {
    fn run<T: Send>(
        &self,
        py: Python<'_>,
        action: impl FnOnce(&mut Session) -> Result<T, Failure> + Send,
    ) -> PyResult<T> {
        py.allow_threads(|| {
            let mut session = self
                .0
                .lock()
                .map_err(|_| Failure::Query("Recovery session unavailable".into()))?;
            action(&mut session)
        })
        .map_err(error)
    }
}
#[pymethods]
impl RecoverySession {
    #[new]
    fn new(bundle: String, full: bool) -> Self {
        Self(Mutex::new(Session::new(bundle, full)))
    }
    fn active(&self, py: Python<'_>) -> PyResult<bool> {
        self.run(py, |session| Ok(session.active()))
    }
    fn set_memory_limit(&self, py: Python<'_>, limit: usize) -> PyResult<()> {
        self.run(py, |session| {
            session.set_memory(limit);
            Ok(())
        })
    }
    fn set_stack_limit(&self, py: Python<'_>, limit: usize) -> PyResult<()> {
        self.run(py, |session| {
            session.set_stack(limit);
            Ok(())
        })
    }
    fn probe(&self, py: Python<'_>, code: &str) -> PyResult<(Option<String>, PyObject)> {
        let (key, value) = self.run(py, |session| session.probe(code))?;
        Ok((key, output(py, value)?))
    }
    #[pyo3(signature=(source,disabled,folder))]
    fn tree(
        &self,
        py: Python<'_>,
        source: String,
        disabled: bool,
        folder: Option<PathBuf>,
    ) -> PyResult<String> {
        self.run(py, move |session| {
            session.tree(&RESULTS, policy(disabled, &folder.map(Files)), source)
        })
    }
    #[pyo3(signature=(files,signatures,disabled,folder))]
    fn project(
        &self,
        py: Python<'_>,
        files: Vec<(String, String)>,
        signatures: String,
        disabled: bool,
        folder: Option<PathBuf>,
    ) -> PyResult<String> {
        self.run(py, move |session| {
            session.project(
                &RESULTS,
                policy(disabled, &folder.map(Files)),
                files,
                signatures,
            )
        })
    }
    #[pyo3(signature=(name,args,disabled,folder=None))]
    fn query(
        &self,
        py: Python<'_>,
        name: &str,
        args: &Bound<'_, PyTuple>,
        disabled: bool,
        folder: Option<PathBuf>,
    ) -> PyResult<PyObject> {
        let values = arguments(args)?;
        let result = self.run(py, move |session| {
            session.query(
                &RESULTS,
                policy(disabled, &folder.map(Files)),
                name,
                &values,
            )
        })?;
        output(py, result)
    }
}
#[pyfunction]
fn reset_queries() {
    RESULTS.reset();
}
#[pyfunction]
fn query_stats(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let stats = RESULTS.stats();
    let data = PyDict::new(py);
    data.set_item("calls", stats.calls)?;
    data.set_item("disk_hits", stats.disk_hits)?;
    data.set_item("memory_hits", stats.memory_hits)?;
    data.set_item("entries", stats.entries)?;
    data.set_item("memory_bytes", stats.bytes)?;
    for (name, t) in stats.elapsed {
        data.set_item(format!("seconds.{name}"), t.as_secs_f64())?;
    }
    Ok(data)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<analysis::RecoveryAnalysis>()?;
    module.add_function(wrap_pyfunction!(analysis::committed_labels, module)?)?;
    module.add_class::<RecoverySession>()?;
    module.add_function(wrap_pyfunction!(reset_queries, module)?)?;
    module.add_function(wrap_pyfunction!(query_stats, module)?)?;
    Ok(())
}
