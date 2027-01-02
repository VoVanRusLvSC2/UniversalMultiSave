//! Extract only the widget evidence used by the owner pass. Recovery arrays
//! can arrive as either lists or tuples after the staged binding passes.
use super::selections::axes;
use crate::queries::analysis::RecoveryAnalysis;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBool, PyDict, PyInt},
};
use ums_galaxy::transfer::{
    live_owners::{children as child, Dimensions, Evidence, Selector},
    Names, Routes,
};

fn selectors(seq: &Bound<'_, PyAny>) -> PyResult<Option<Vec<Selector>>> {
    if seq.is_none() {
        return Ok(None);
    }
    let mut result = vec![];
    for item in seq.try_iter()? {
        let item = item?;
        if item.is_instance_of::<PyInt>() && !item.is_instance_of::<PyBool>() {
            let Ok(i) = item.extract::<usize>() else {
                return Ok(None);
            };
            result.push(Selector::Axis(i));
        } else if let Ok(key) = item.extract::<String>() {
            result.push(Selector::Literal(key));
        } else {
            return Ok(None);
        }
    }
    Ok(Some(result))
}

pub(super) fn names(input: &Bound<'_, PyAny>) -> PyResult<Names> {
    input.try_iter()?.map(|s| s?.extract::<String>()).collect()
}

pub(super) fn triples(input: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String, String)>> {
    input
        .try_iter()?
        .map(|v| {
            let row = v?;
            Ok((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
            ))
        })
        .collect()
}

fn owner_inputs(
    tree: &Bound<'_, PyDict>,
    fields: &[(String, String, String)],
    dimensions: &Bound<'_, PyAny>,
    includes: &Bound<'_, PyAny>,
) -> PyResult<(Evidence, Dimensions)> {
    let source = tree.as_any();
    let w = source.get_item("widgets")?;
    let rows = |key: &str| w.call_method1("get", (key, Vec::<String>::new()));
    let mut facts = Evidence {
        sites: triples(&rows("widgetOwners")?)?,
        windows: triples(&rows("liveWindows")?)?,
        external: names(includes)?,
        whole: names(&source.call_method1("get", ("wholeRecords", Vec::<String>::new()))?)?,
        invalid: names(&rows("invalidWrites")?)?,
        bad_windows: names(&rows("badLiveWindows")?)?,
        excluded: names(&rows("destroyed")?)?,
        ..Default::default()
    };
    for row in source.get_item("state")?.get_item("globals")?.try_iter()? {
        let row = row?;
        facts
            .globals
            .insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
    }
    for (key, mapping) in [
        ("dialogAliases", &mut facts.aliases),
        ("dialogSlots", &mut facts.dialogs),
    ] {
        for row in rows(key)?.try_iter()? {
            let row = row?;
            mapping.insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
        }
    }
    if !facts.dialogs.is_empty() {
        let source = publications(&w)?;
        facts.registered = source.registrations;
        facts.cells = source.cells;
    }
    for row in rows("callerOwners")?.try_iter()? {
        let row = row?;
        facts.callers.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            row.get_item(2)?.extract()?,
        ));
    }
    for row in rows("parameterOwners")?.try_iter()? {
        let row = row?;
        facts.parameters.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            selectors(&row.get_item(2)?)?.unwrap_or_default(),
            row.get_item(3)?.extract()?,
        ));
    }
    for row in rows("ownerIndices")?.try_iter()? {
        let row = row?;
        facts.indices.push((
            row.get_item(0)?.extract()?,
            row.get_item(1)?.extract()?,
            selectors(&row.get_item(2)?)?,
        ));
    }
    let mut bounds = Dimensions::new();
    for (path, _, _) in fields {
        if dimensions.contains(path)? {
            bounds.insert(path.clone(), axes(&dimensions.get_item(path)?)?);
        }
    }
    Ok((facts, bounds))
}
fn publications(w: &Bound<'_, PyAny>) -> PyResult<child::Publications> {
    let mut facts = child::Publications::default();
    let rows = |key: &str| w.call_method1("get", (key, Vec::<String>::new()));
    for (key, entries) in [
        ("registrations", &mut facts.registrations),
        (
            if w.contains("projectedSlots")? {
                "projectedSlots"
            } else {
                "literalSlots"
            },
            &mut facts.cells,
        ),
    ] {
        for row in rows(key)?.try_iter()? {
            let row = row?;
            entries.push((
                row.get_item(0)?.extract()?,
                row.get_item(1)?.extract()?,
                row.get_item(2)?.extract()?,
            ));
        }
    }
    Ok(facts)
}

#[pyfunction]
fn live_parents(
    tree: &Bound<'_, PyDict>,
    fields: Vec<(String, String, String)>,
    dimensions: &Bound<'_, PyAny>,
    includes: &Bound<'_, PyAny>,
) -> PyResult<child::Owners> {
    let (facts, bounds) = owner_inputs(tree, &fields, dimensions, includes)?;
    facts.resolve(fields, bounds).map_err(PyValueError::new_err)
}

pub(super) fn starts(w: &Bound<'_, PyAny>) -> PyResult<child::Origins> {
    let mut at = child::Origins::new();
    for row in w
        .call_method1("get", ("rawControls", Vec::<String>::new()))?
        .try_iter()?
    {
        let row = row?;
        let i = row.get_item(0)?.extract::<usize>()?;
        let field = w
            .get_item("widgetOwners")?
            .get_item(i)?
            .get_item(0)?
            .extract()?;
        at.entry(field)
            .or_default()
            .push(row.get_item(3)?.extract()?);
    }
    Ok(at)
}

fn alternatives(input: &Bound<'_, PyDict>) -> PyResult<child::Alternatives> {
    let mut out = child::Alternatives::new();
    for (name, row) in input.iter() {
        let trim = match row.len()? {
            3 => None,
            5 => Some((row.get_item(3)?.extract()?, row.get_item(4)?.extract()?)),
            _ => continue,
        };
        out.insert(
            name.extract()?,
            child::Alternative {
                source: row.get_item(0)?.extract()?,
                start: row.get_item(1)?.extract()?,
                end: row.get_item(2)?.extract()?,
                trim,
            },
        );
    }
    Ok(out)
}

type SplitEdits = (Vec<String>, Vec<String>, Routes, Vec<String>);
#[pyfunction]
fn split_children(
    ast: &RecoveryAnalysis,
    w: &Bound<'_, PyAny>,
    owners: child::Owners,
    kinds: Routes,
    builders: Routes,
    specs: &Bound<'_, PyDict>,
) -> PyResult<SplitEdits> {
    let plan = child::SplitPlan {
        owners,
        kinds,
        builders,
        alternatives: alternatives(specs)?,
        starts: starts(w)?,
        source: publications(w)?,
    };
    let out = ast.with(w.py(), move |a| plan.classify(|b| a.projected_controls(b)))?;
    Ok((out.discard, out.untyped, out.trimmed, out.report))
}

#[pyfunction]
fn cursor_parents(
    tree: &Bound<'_, PyDict>,
    fields: Vec<(String, String, String)>,
    dimensions: &Bound<'_, PyAny>,
    includes: &Bound<'_, PyAny>,
    context: (Routes, Names, bool),
) -> PyResult<child::Owners> {
    let (owners, builders, retained) = context;
    let (facts, bounds) = owner_inputs(tree, &fields, dimensions, includes)?;
    let w = tree.as_any().get_item("widgets")?;
    let rows = |key: &str| w.call_method1("get", (key, Vec::<String>::new()));
    let mut cursor = child::Cursor::new(owners, builders);
    for row in rows("cursorCandidates")?.try_iter()? {
        let r = row?;
        cursor.guess(r.get_item(0)?.extract()?, r.get_item(1)?.extract()?);
    }
    for row in rows("windowEffects")?.try_iter()? {
        let r = row?;
        cursor.window(
            r.get_item(0)?.extract()?,
            r.get_item(1)?.extract()?,
            r.get_item(4)?.extract()?,
            retained,
        );
    }
    cursor
        .propose(facts, fields, bounds)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn guarded_children(
    w: &Bound<'_, PyAny>,
    proposed: child::Owners,
    kinds: Routes,
    builders: Routes,
    specs: &Bound<'_, PyDict>,
) -> PyResult<(Vec<child::Claim>, Vec<String>)> {
    Ok(child::guarded(
        proposed,
        kinds,
        &builders,
        &alternatives(specs)?,
        &starts(w)?,
    ))
}

#[pyfunction]
fn retained_labels(
    w: &Bound<'_, PyAny>,
    owners: Routes,
    builders: Names,
    includes: &Bound<'_, PyAny>,
    report: Vec<String>,
) -> PyResult<child::Owners> {
    use super::{graph_controls::read_effects, registry::WidgetRegistry, subscriptions::rows};
    use ums_galaxy::transfer::registry::labels::{Candidates, Sequence};
    let mut candidates = Candidates::default();
    for row in rows(w, "retainedLabels")?.try_iter()? {
        let r = row?;
        let mut steps = vec![];
        for item in r.get_item(2)?.try_iter()? {
            let step = item?;
            steps.push((step.get_item(0)?.extract()?, step.get_item(1)?.extract()?));
        }
        candidates.families.push(Sequence {
            field: r.get_item(0)?.extract()?,
            parent: r.get_item(1)?.extract()?,
            steps,
            indices: r.get_item(3)?.extract()?,
            helpers: r.get_item(4)?.extract()?,
        });
    }
    for row in rows(w, "controlEffects")?.try_iter()? {
        let r = row?;
        candidates
            .effects
            .push((r.get_item(0)?.extract()?, read_effects(&r, 1)?));
    }
    let registry = WidgetRegistry::new(w, PyDict::new(w.py()).as_any())?.0;
    candidates
        .resolve(&registry, &owners, &builders, &names(includes)?, &report)
        .map_err(PyValueError::new_err)
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(retained_labels, module)?)?;
    module.add_function(wrap_pyfunction!(live_parents, module)?)?;
    module.add_function(wrap_pyfunction!(split_children, module)?)?;
    module.add_function(wrap_pyfunction!(cursor_parents, module)?)?;
    module.add_function(wrap_pyfunction!(guarded_children, module)?)?;
    Ok(())
}
