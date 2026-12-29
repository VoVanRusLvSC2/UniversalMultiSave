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
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PublicationSites>()?;
    module.add_function(wrap_pyfunction!(render_publications, module)?)
}
