//! Adapt one cached Recovery tree. Reserve positions only after the native
//! planner has seen all publications in the map and its worker script.
use pyo3::{exceptions::PyValueError, prelude::*};
use ums_galaxy::transfer::publications::{self, Declarations, Edits, Occupied, Sites};

#[pyclass(frozen, module = "_ums_native")]
struct PublicationSites(Sites);
#[pymethods]
impl PublicationSites {
    #[new]
    fn new(tree: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut sites = Sites::default();
        if tree.get_item("errors")?.is_truthy()? {
            return Ok(Self(sites));
        }
        let widgets = tree.get_item("widgets")?;
        for entry in tree.get_item("calls")?.try_iter()? {
            let row = entry?;
            let name = row.get_item(3)?;
            let control = name.eq("DialogControlLastCreated")?;
            if (control || name.eq("DialogLastCreated")?) && row.get_item(4)?.eq(0)? {
                sites.call(
                    row.get_item(0)?.extract()?,
                    row.get_item(1)?.extract()?,
                    control,
                );
            }
        }
        for entry in widgets.get_item("buttonTransfers")?.try_iter()? {
            let row = entry?;
            sites.control(
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
                row.get_item(3)?.extract()?,
            );
        }
        for entry in widgets.get_item("dialogPublications")?.try_iter()? {
            let row = entry?;
            sites.window(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
        }
        Ok(Self(sites))
    }
    fn windows(&self, paths: Vec<String>, family: bool, occupied: Occupied) -> Option<Edits> {
        self.0.windows(paths, family, &occupied)
    }
    fn buttons(
        &self,
        path: &str,
        axes: Vec<Vec<String>>,
        owner: &str,
        occupied: Occupied,
    ) -> Option<Edits> {
        self.0.buttons(path, axes, owner, &occupied)
    }
}
#[pyfunction]
fn render_publications(
    py: Python<'_>,
    map: &str,
    workers: &str,
    edits: Edits,
    flags: (bool, bool, bool, bool),
    rectangles: Vec<String>,
) -> PyResult<(String, String)> {
    let (displaced, grid, family, art) = flags;
    let declarations = Declarations {
        displaced,
        grid,
        family,
        art,
        rectangles,
    };
    py.allow_threads(|| publications::render(map, workers, edits, &declarations))
        .map_err(PyValueError::new_err)
}
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::types::PyDict;
use ums_galaxy::transfer::{grids::History, Names};

type GridResult = (Py<PyDict>, History, Edits, Vec<String>);
#[pyfunction]
#[pyo3(signature=(analysis,source,grids,external,occupied,executable=None))]
fn startup_grids(
    py: Python<'_>,
    analysis: &RecoveryAnalysis,
    source: String,
    grids: Names,
    external: Names,
    occupied: Occupied,
    executable: Option<String>,
) -> PyResult<GridResult> {
    let out = analysis.with(py, move |ctx| {
        ctx.startup_grids(source, grids, external, executable, occupied)
    })?;
    // The UMS12 schema distinguishes a list from a tuple. Preserve both the
    // declaration list and the tuple holding each field's transfer plan.
    let plans = PyDict::new(py);
    for (field, (kind, sites, writes)) in out.plans {
        let rows = sites.into_iter().map(Vec::from).collect::<Vec<_>>();
        plans.set_item(field, (kind, rows, writes))?;
    }
    Ok((plans.unbind(), out.history, out.edits, out.report))
}

#[pyfunction]
fn verify_widget_fades(
    py: Python<'_>,
    stream: &Bound<'_, PyAny>,
    rows: Vec<String>,
) -> PyResult<usize> {
    let tokens: Vec<Py<crate::Token>> = stream.extract()?;
    py.allow_threads(|| {
        let words = tokens
            .iter()
            .map(|t| t.get().text.as_str())
            .collect::<Vec<_>>();
        ums_galaxy::transfer::registry::packed::grids::verify(&words, &rows)
    })
    .map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(startup_grids, module)?)?;
    module.add_function(wrap_pyfunction!(verify_widget_fades, module)?)?;
    module.add_class::<PublicationSites>()?;
    module.add_function(wrap_pyfunction!(render_publications, module)?)
}
