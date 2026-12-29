//! The host retains nested continuation nodes. A successful native plan only
//! replaces statements and inserts captures at approved top-level indices.
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyList, PyString},
};
use std::collections::{BTreeSet, HashMap};
use ums_galaxy::{
    frames::visual::{
        self,
        sequence::{Edits, Sequence},
    },
    liveness::locals::Pair,
};

#[pyclass(frozen)]
struct SequencePlan(Sequence);

#[pymethods]
impl SequencePlan {
    #[getter]
    fn claims(&self) -> Vec<(usize, String)> {
        self.0.claims()
    }
    #[getter]
    fn samples(&self) -> BTreeSet<String> {
        self.0.samples.clone()
    }
    #[getter]
    fn audiences(&self) -> Vec<String> {
        self.0.audiences.clone()
    }
    fn replay(&self, fields: HashMap<String, String>) -> Vec<String> {
        self.0.replay(&fields)
    }
}

#[pyfunction]
fn lower_blocking_fades(actions: &str) -> PyResult<String> {
    visual::lower_fades(actions).map_err(PyValueError::new_err)
}

type BoundPlan = Option<(SequencePlan, Vec<String>, Vec<Pair>)>;
#[pyfunction]
fn bind_sequence(
    ast: &RecoveryAnalysis,
    actions: &str,
    groups: Vec<String>,
    tree: &Bound<'_, PyList>,
    data: Vec<Pair>,
    body: &str,
) -> PyResult<BoundPlan> {
    if !visual::sequence_candidate(actions) {
        return Ok(None);
    }
    let nodes = tree
        .iter()
        .map(|n| {
            if n.is_instance_of::<PyString>() {
                n.extract().map(Some)
            } else {
                Ok(None)
            }
        })
        .collect::<PyResult<Vec<Option<String>>>>()?;
    let Some((
        seq,
        Edits {
            replacements,
            insertions,
            declarations,
        },
    )) = ast.with(tree.py(), |a| {
        a.panel(actions, &groups, &nodes, &data, body)
    })?
    else {
        return Ok(None);
    };
    let data = data
        .into_iter()
        .filter(|(_, name)| !seq.samples.contains(name))
        .collect();
    for (i, s) in replacements {
        tree.set_item(i, s)?
    }
    for (i, s) in insertions.into_iter().rev() {
        tree.insert(i + 1, s)?
    }
    Ok(Some((SequencePlan(seq), declarations, data)))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(lower_blocking_fades, module)?)?;
    module.add_function(wrap_pyfunction!(bind_sequence, module)?)?;
    Ok(())
}
