//! Scalar-only adapter between the transitional compiler host and Recovery.
use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString, PyTuple};
use pyo3::{create_exception, IntoPyObjectExt};
use std::sync::Mutex;
use ums_recovery::{self as vm, Engine, Failure, Scalar};

create_exception!(_ums_native, RecoveryError, PyRuntimeError);
create_exception!(_ums_native, RecoveryStackError, RecoveryError);

pub(super) fn error(err: Failure) -> PyErr {
    match err {
        Failure::Stack(msg) => RecoveryStackError::new_err(msg),
        Failure::Query(msg) => RecoveryError::new_err(msg),
    }
}

pub(super) fn arguments(args: &Bound<'_, PyTuple>) -> PyResult<Vec<Scalar>> {
    args.iter()
        .map(|arg| {
            if arg.is_none() {
                Ok(Scalar::Null)
            } else if arg.is_instance_of::<PyBool>() {
                Ok(Scalar::Boolean(arg.extract()?))
            } else if arg.is_instance_of::<PyString>() {
                Ok(Scalar::Text(arg.extract()?))
            } else if arg.is_instance_of::<PyInt>() {
                if let Ok(value) = arg.extract::<i32>() {
                    Ok(Scalar::Integer(value))
                } else {
                    Ok(Scalar::Number(arg.extract()?))
                }
            } else if arg.is_instance_of::<PyFloat>() {
                Ok(Scalar::Number(arg.extract()?))
            } else {
                Err(PyTypeError::new_err("Recovery expects scalar arguments"))
            }
        })
        .collect()
}

pub(super) fn output(py: Python<'_>, value: Scalar) -> PyResult<PyObject> {
    match value {
        Scalar::Null => Ok(py.None()),
        Scalar::Text(s) => s.into_py_any(py),
        Scalar::Integer(x) => x.into_py_any(py),
        Scalar::Number(x) => x.into_py_any(py),
        Scalar::Boolean(x) => x.into_py_any(py),
    }
}

// The wizard can reuse a cached VM on different worker threads. Lock
// outside the GIL so a worker completing its query can return to Python.
#[pyclass(frozen, module = "_ums_native")]
struct RecoveryEngine(Mutex<Engine>);

impl RecoveryEngine {
    fn run<T: Send>(
        &self,
        py: Python<'_>,
        query: impl FnOnce(&mut Engine) -> Result<T, Failure> + Send,
    ) -> PyResult<T> {
        py.allow_threads(|| {
            let mut engine = self
                .0
                .lock()
                .map_err(|_| Failure::Query("Recovery context unavailable".into()))?;
            query(&mut engine)
        })
        .map_err(error)
    }
}

#[pymethods]
impl RecoveryEngine {
    #[new]
    fn new(
        py: Python<'_>,
        bundle: &str,
        full: bool,
        memory: usize,
        stack: usize,
    ) -> PyResult<Self> {
        py.allow_threads(|| Engine::new(bundle, full, memory, stack))
            .map(|engine| Self(Mutex::new(engine)))
            .map_err(error)
    }
    fn set_memory_limit(&self, py: Python<'_>, limit: usize) -> PyResult<()> {
        self.run(py, |engine| {
            engine.set_memory(limit);
            Ok(())
        })
    }
    fn probe(&self, py: Python<'_>, script: &str) -> PyResult<(Option<String>, PyObject)> {
        let (key, value) = self.run(py, |engine| engine.probe(script))?;
        Ok((key, output(py, value)?))
    }
    fn invoke(&self, py: Python<'_>, name: &str, args: &Bound<'_, PyTuple>) -> PyResult<PyObject> {
        let values = arguments(args)?;
        let result = self.run(py, |engine| engine.call(name, &values))?;
        output(py, result)
    }
}

#[pyfunction]
fn deep_query(
    py: Python<'_>,
    bundle: &str,
    full: bool,
    memory: usize,
    name: &str,
    args: &Bound<'_, PyTuple>,
) -> PyResult<PyObject> {
    let values = arguments(args)?;
    let result = py
        .allow_threads(|| vm::deep_query(bundle, full, memory, name, &values))
        .map_err(error)?;
    output(py, result)
}

#[pyfunction]
fn recovery_sdk(root: std::path::PathBuf) -> PyResult<Vec<String>> {
    vm::bundle::sdk(&root).map_err(RecoveryError::new_err)
}

#[pyfunction]
fn recovery_rules(root: std::path::PathBuf, worker: bool) -> PyResult<String> {
    vm::bundle::rules(&root, worker).map_err(RecoveryError::new_err)
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(recovery_sdk, module)?)?;
    module.add_function(wrap_pyfunction!(recovery_rules, module)?)?;
    module.add_class::<RecoveryEngine>()?;
    module.add("RecoveryError", module.py().get_type::<RecoveryError>())?;
    module.add(
        "RecoveryStackError",
        module.py().get_type::<RecoveryStackError>(),
    )?;
    module.add_function(wrap_pyfunction!(deep_query, module)?)?;
    Ok(())
}
