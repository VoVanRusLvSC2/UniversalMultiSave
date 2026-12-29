//! Retain source rows only for Python's existing schema representation.
//! The typed declaration index is built once, then reused by field selection.
use super::{names, selections::axes};
use pyo3::{exceptions::PyValueError, types::PyDict};
use pyo3::{prelude::*, types::PyList};
use ums_galaxy::inventory::slots::Candidates;
use ums_galaxy::{
    inventory::{
        domains::{Domains, Members},
        policy::Field,
    },
    transfer::Names,
};

#[pyclass(frozen, module = "_ums_native")]
pub(super) struct SourceFields {
    pub domains: Domains,
    pub rows: Py<PyList>,
}
#[pymethods]
impl SourceFields {
    #[getter]
    fn roots(&self) -> Names {
        self.domains.roots.clone()
    }
    #[getter]
    fn timers(&self) -> Names {
        self.domains.timers.clone()
    }
    #[getter]
    fn retiring(&self) -> Names {
        self.domains.retiring.clone()
    }
}

fn members(tree: &Bound<'_, PyAny>) -> PyResult<Members> {
    if tree.is_none() || tree.get_item("errors")?.is_truthy()? {
        return Ok(Members::default());
    }
    let names = |key: &str| -> PyResult<Names> {
        if !tree.contains(key)? {
            return Ok(Names::new());
        }
        tree.get_item(key)?
            .try_iter()?
            .map(|t| t?.extract())
            .collect()
    };
    Ok(Members {
        unused: names("unusedMembers")?,
        escaped: names("wholeRecords")?,
    })
}

pub(super) fn field(row: &Bound<'_, PyAny>) -> PyResult<Field> {
    Ok(Field {
        path: row.get_item(0)?.extract()?,
        kind: row.get_item(1)?.extract()?,
        axes: axes(&row.get_item(2)?)?,
    })
}

#[pyfunction]
fn field_domains(
    gui: &Bound<'_, PyAny>,
    scripts: &Bound<'_, PyAny>,
    tree: &Bound<'_, PyAny>,
    boards: Names,
    families: Names,
) -> PyResult<SourceFields> {
    let roots = names(scripts, "roots")?;
    let external = names(scripts, "include_names")?;
    let rows = PyList::empty(gui.py());
    let mut domains = Domains::default();
    for (script, values) in [(false, gui.clone()), (true, scripts.getattr("rows")?)] {
        for row in values.try_iter()? {
            let row = row?;
            if domains.include(field(&row)?, script, &roots) {
                rows.append(row)?;
            }
        }
    }
    domains.resolve(&members(tree)?, &external, &boards, &families);
    Ok(SourceFields {
        domains,
        rows: rows.unbind(),
    })
}

#[pyfunction]
fn unused_handles(rows: &Bound<'_, PyAny>, tree: &Bound<'_, PyAny>) -> PyResult<Names> {
    let members = members(tree)?;
    let mut result = Names::new();
    for row in rows.try_iter()? {
        let row = row?;
        let path: String = row.get_item(0)?.extract()?;
        let kind: String = row.get_item(1)?.extract()?;
        if members.unused_handle(&path, &kind) {
            result.insert(path);
        }
    }
    Ok(result)
}

type StorageLayout<'py> = (Bound<'py, PyDict>, Names, Names, bool);

#[pyfunction]
fn field_layout<'py>(
    rows: &Bound<'py, PyList>,
    report: &Bound<'py, PyList>,
    decl: &Bound<'py, PyAny>,
    boards: Names,
    absent: Names,
    origins: &Bound<'py, PyAny>,
) -> PyResult<StorageLayout<'py>> {
    let expanded = decl.getattr("expanded")?.is_truthy()?;
    let fields = rows
        .iter()
        .map(|row| field(&row))
        .collect::<PyResult<Vec<_>>>()?;
    let query = Candidates::collect(&fields, &boards, expanded).map_err(PyValueError::new_err)?;
    let links = if query.dimensions.is_empty() {
        Default::default()
    } else {
        origins
            .call1((
                decl.getattr("source")?,
                &query.dimensions,
                decl.getattr("scripts")?.getattr("include_names")?,
            ))?
            .extract()?
    };
    let out = query
        .resolve(links, &absent, expanded)
        .map_err(PyValueError::new_err)?;
    let aliases = PyDict::new(rows.py());
    for (path, index) in &out.aliases {
        aliases.set_item(
            path,
            (&fields[*index].path, rows.get_item(*index)?.get_item(2)?),
        )?;
    }
    if !out.inferred.is_empty() {
        // Mutate the existing list. The schema tuple already refers to it.
        for (index, f) in fields.iter().enumerate() {
            if out.inferred.contains(&f.path) {
                rows.set_item(
                    index,
                    (&f.path, "Control", rows.get_item(index)?.get_item(2)?),
                )?;
            }
        }
        for (index, item) in report.iter().enumerate() {
            if let Some(line) = out.update_note(&item.extract::<String>()?) {
                report.set_item(index, line)?;
            }
        }
    }
    for line in out.notes {
        report.append(line)?;
    }
    Ok((aliases, out.clicks, out.sparse, out.colors))
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(field_domains, module)?)?;
    module.add_function(wrap_pyfunction!(field_layout, module)?)?;
    module.add_function(wrap_pyfunction!(unused_handles, module)?)?;
    Ok(())
}
