//! Transitional binding for the Python compiler. The Rust core has no Python dependency.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyString;
use ums_galaxy::Cursor;

#[pyclass(module = "_ums_native", frozen, get_all, eq, hash)]
#[derive(PartialEq, Eq, Hash)]
struct Token {
    kind: &'static str,
    text: String,
    start: usize,
    end: usize,
    line: usize,
}

#[pyclass]
struct Scan {
    source: Py<PyString>,
    cursor: Cursor,
}

#[pymethods]
impl Scan {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Token>> {
        let text = self.source.bind(py).to_str()?;
        let token = self
            .cursor
            .next_token(text)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(token.map(|t| Token {
            kind: t.kind.label(),
            text: t.text.to_owned(),
            start: t.start,
            end: t.end,
            line: t.line,
        }))
    }
}

#[pyfunction]
fn scan(source: Py<PyString>) -> Scan {
    Scan {
        source,
        cursor: Cursor::default(),
    }
}

#[pyfunction]
fn pairs<'py>(
    py: Python<'py>,
    items: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    let result = pyo3::types::PyDict::new(py);
    let mut matcher = ums_galaxy::delimiters::Delimiters::default();
    for (i, item) in items.try_iter()?.enumerate() {
        let item = item?;
        let token = item.downcast::<Token>()?.get();
        if let Some(start) = matcher
            .push(&token.text, token.line, i)
            .map_err(|e| PyValueError::new_err(e.to_string()))?
        {
            result.set_item(i, start)?;
            result.set_item(start, i)?;
        }
    }
    matcher
        .finish()
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(result)
}

#[pyfunction]
fn schedule(
    fields: Vec<String>,
    dependencies: Vec<(String, Vec<String>)>,
    preserve_valid: bool,
) -> PyResult<Vec<(usize, usize)>> {
    use ums_galaxy::schedule::{schedule, ScheduleError};
    schedule(&fields, &dependencies, preserve_valid).map_err(|error| match error {
        ScheduleError::Cycle => PyValueError::new_err("Cycle in UI dependency graph"),
        ScheduleError::Incomplete => PyValueError::new_err(if preserve_valid {
            "Incomplete UI dependency graph"
        } else {
            "Incomplete staged image sequence"
        }),
    })
}

#[pyfunction]
fn resolve_owner(
    expr: &str,
    declaration: &str,
    parent: Vec<(String, String)>,
    child: Vec<(String, String)>,
) -> Option<Vec<String>> {
    ums_galaxy::ownership::resolve(expr, declaration, &parent, &child)
        .map(|axes| axes.into_iter().map(str::to_owned).collect())
}

#[pyfunction]
fn mask_source(source: &str, recovery: bool) -> String {
    use ums_galaxy::source::{mask, View};
    mask(
        source,
        if recovery {
            View::Recovery
        } else {
            View::Declarations
        },
    )
}

#[pyfunction]
fn binding_chunks(source: &str, limit: usize) -> Option<Vec<(usize, usize, usize)>> {
    ums_galaxy::source::chunk_ranges(source, limit).ok()
}

type Site<'s> = (
    &'s str,
    usize,
    usize,
    usize,
    usize,
    usize,
    Vec<(usize, usize)>,
);

#[pyfunction]
fn call_sites<'s>(source: &'s str, prefix: &str) -> PyResult<Vec<Site<'s>>> {
    let syntax = ums_galaxy::calls::Syntax::parse(source).map_err(PyValueError::new_err)?;
    let sites = syntax
        .calls(prefix)
        .map(|c| (c.name, c.line, c.start, c.end, c.index, c.after, c.spans))
        .collect();
    Ok(sites)
}

#[pyfunction]
fn binding_key(path: &str, kind: &str) -> String {
    ums_galaxy::keys::binding_key(path, kind)
}
#[pyfunction]
fn fingerprint(text: &str) -> String {
    ums_galaxy::keys::fingerprint(text)
}

#[pyfunction]
fn expand_fields(json: &str) -> PyResult<Vec<ums_galaxy::storage::Field>> {
    ums_galaxy::storage::from_recovery(json).map_err(PyValueError::new_err)
}

#[pyfunction]
fn human_slots(data: &[u8]) -> PyResult<Vec<u8>> {
    ums_map::map_info::human_slots(data).map_err(PyValueError::new_err)
}

#[pyfunction]
fn bank_names(id: &str) -> Option<Vec<String>> {
    ums_map::bank_names(id)
}

type OwnerRow = (String, String, Vec<String>, Option<usize>);

#[pyfunction]
fn resolve_owners(
    fields: Vec<ums_galaxy::storage::Field>,
    children: Vec<(String, String)>,
    excluded: Vec<String>,
) -> Vec<OwnerRow> {
    ums_galaxy::layout::owners(&fields, &children, &excluded)
        .into_iter()
        .map(|edge| (edge.child, edge.parent, edge.axes, edge.capacity))
        .collect()
}

#[pyfunction]
fn layout_anchors(
    windows: Vec<(String, String)>,
    links: Vec<(String, Option<String>)>,
) -> Vec<(String, Vec<String>)> {
    ums_galaxy::layout::anchors(&windows, &links)
}

type StatementRow<'a> = (usize, usize, Option<&'a str>);

#[pyfunction]
fn statements<'a>(source: &'a str, name: &str) -> PyResult<Vec<StatementRow<'a>>> {
    Ok(ums_galaxy::calls::statements(source, name)
        .map_err(PyValueError::new_err)?
        .into_iter()
        .map(|s| (s.start, s.end, s.literal))
        .collect())
}

mod actors;
mod build;
mod cache;
mod catalog;
mod cinema;
mod consequences;
mod control_slots;
mod declarations;
mod dependencies;
mod editor;
mod effects;
mod entry;
mod field_schema;
mod frames;
mod gui;
mod handoff;
mod inline;
mod interface;
mod library;
mod locals;
mod maps;
mod markers;
mod observers;
mod phases;
mod planning;
mod positions;
mod presentation;
mod publish;
mod queries;
mod receipts;
mod records;
mod recovery;
mod registrations;
mod retention;
mod script_scope;
mod stock;
mod transfer;
mod vision;
mod visual;
mod vm;
mod wizard;

#[pyfunction]
#[pyo3(signature=(data,size,shift,has_crc))]
fn decode_entry<'py>(
    py: Python<'py>,
    data: &[u8],
    size: u32,
    shift: Option<u32>,
    has_crc: bool,
) -> PyResult<Bound<'py, pyo3::types::PyBytes>> {
    let bytes =
        ums_map::sectors::decode(data, size, shift, has_crc).map_err(PyValueError::new_err)?;
    Ok(pyo3::types::PyBytes::new(py, &bytes))
}

#[pyfunction]
fn arguments(text: &str) -> PyResult<Vec<&str>> {
    ums_galaxy::calls::arguments(text).map_err(PyValueError::new_err)
}

#[pymodule]
fn _ums_native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    maps::register(module)?;
    markers::register(module)?;
    build::register(module)?;
    cache::register(module)?;
    catalog::register(module)?;
    consequences::register(module)?;
    declarations::register(module)?;
    field_schema::register(module)?;
    stock::register(module)?;
    frames::register(module)?;
    transfer::register(module)?;
    observers::register(module)?;
    phases::register(module)?;
    actors::register(module)?;
    presentation::register(module)?;
    entry::register(module)?;
    inline::register(module)?;
    locals::register(module)?;
    planning::register(module)?;
    visual::register(module)?;
    handoff::register(module)?;
    cinema::register(module)?;
    script_scope::register(module)?;
    publish::register(module)?;
    registrations::register(module)?;
    gui::register(module)?;
    records::register(module)?;
    dependencies::register(module)?;
    library::register(module)?;
    recovery::register(module)?;
    interface::register(module)?;
    wizard::register(module)?;
    retention::register(module)?;
    vision::register(module)?;
    vm::register(module)?;
    queries::register(module)?;
    module.add_function(wrap_pyfunction!(arguments, module)?)?;
    module.add_class::<Token>()?;
    module.add_class::<positions::SourcePositions>()?;
    module.add_function(wrap_pyfunction!(decode_entry, module)?)?;
    module.add_class::<effects::Effects>()?;
    module.add_function(wrap_pyfunction!(editor::compile_editor, module)?)?;
    module.add_function(wrap_pyfunction!(editor::compile_local, module)?)?;
    module.add_function(wrap_pyfunction!(editor::local_dispatch, module)?)?;
    module.add_function(wrap_pyfunction!(effects::custom_entries, module)?)?;
    module.add_function(wrap_pyfunction!(effects::suspending, module)?)?;
    module.add_function(wrap_pyfunction!(statements, module)?)?;
    module.add_function(wrap_pyfunction!(resolve_owners, module)?)?;
    module.add_function(wrap_pyfunction!(layout_anchors, module)?)?;
    module.add_function(wrap_pyfunction!(human_slots, module)?)?;
    module.add_function(wrap_pyfunction!(bank_names, module)?)?;
    module.add_function(wrap_pyfunction!(expand_fields, module)?)?;
    module.add_function(wrap_pyfunction!(call_sites, module)?)?;
    module.add_function(wrap_pyfunction!(binding_key, module)?)?;
    module.add_function(wrap_pyfunction!(fingerprint, module)?)?;
    module.add_function(wrap_pyfunction!(mask_source, module)?)?;
    module.add_function(wrap_pyfunction!(binding_chunks, module)?)?;
    module.add_function(wrap_pyfunction!(resolve_owner, module)?)?;
    module.add_function(wrap_pyfunction!(schedule, module)?)?;
    module.add_function(wrap_pyfunction!(pairs, module)?)?;
    module.add_function(wrap_pyfunction!(scan, module)?)?;
    // PyO3 permits the last of two same-named exports to replace the first.
    // Detect that at import, before a map happens to exercise the hidden binding.
    let mut seen = std::collections::BTreeSet::new();
    for name in module.getattr("__all__")?.extract::<Vec<String>>()? {
        if !seen.insert(name.clone()) {
            return Err(pyo3::exceptions::PyImportError::new_err(format!(
                "Duplicate UMS native binding {name}"
            )));
        }
    }
    Ok(())
}
