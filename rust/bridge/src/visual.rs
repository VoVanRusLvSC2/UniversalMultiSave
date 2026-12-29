//! The same native preorder tree is used before and after the edits.
use crate::handoff::WaitTree;
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::{BTreeSet, HashMap};
use ums_galaxy::{
    frames::visual::{self, sequence::Sequence},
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
fn sound_waits(actions: &str) -> PyResult<String> {
    ums_galaxy::frames::audio::waits(actions).map_err(PyValueError::new_err)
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
    py: Python<'_>,
    tree: &mut WaitTree,
    data: Vec<Pair>,
    body: &str,
) -> PyResult<BoundPlan> {
    if !visual::sequence_candidate(actions) {
        return Ok(None);
    }
    let nodes = tree.0.roots().map_err(PyValueError::new_err)?;
    let Some((seq, edits)) = ast.with(py, |a| a.panel(actions, &groups, &nodes, &data, body))?
    else {
        return Ok(None);
    };
    let declarations = tree.0.apply_panel(edits).map_err(PyValueError::new_err)?;
    let data = data
        .into_iter()
        .filter(|(_, name)| !seq.samples.contains(name))
        .collect();
    Ok(Some((SequencePlan(seq), declarations, data)))
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(sound_waits, module)?)?;
    module.add_function(wrap_pyfunction!(lower_blocking_fades, module)?)?;
    module.add_function(wrap_pyfunction!(bind_sequence, module)?)?;
    Ok(())
}
