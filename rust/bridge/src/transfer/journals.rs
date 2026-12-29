//! Inputs come from one Recovery program. Keep outputs in source order for
//! the following fragment pass, including the individual child bodies.
use super::{live_owners::names, widget_sites::records};
use pyo3::{prelude::*, types::PyDict};
use ums_galaxy::{
    inventory::widget_sites::{
        dimensions::Counts,
        journals::{Candidates, Journal, Profile, Scope},
    },
    transfer::{Names, Routes},
};

#[pyfunction]
fn widget_candidates(
    tree: &Bound<'_, PyAny>,
    counts: Counts,
    observed: Routes,
    others: Vec<String>,
) -> PyResult<(Names, Names, bool)> {
    let globals = tree.get_item("state")?.get_item("globals")?;
    let mut ints = Names::new();
    for row in globals.try_iter()? {
        let row = row?;
        if row.get_item(1)?.eq("int")? && !row.get_item(2)?.is_truthy()? {
            ints.insert(row.get_item(0)?.extract()?);
        }
    }
    let escaped = names(&tree.get_item("widgets")?.get_item("unsafeScalar")?)?;
    let out = Candidates::select(&counts, &observed, &escaped, &ints, &others);
    Ok((out.scalar, out.repeated, out.has_window))
}

#[pyfunction]
fn widget_journals(
    tree: &Bound<'_, PyAny>,
    plan: &Bound<'_, PyAny>,
    candidates: Names,
    counts: Counts,
    observed: Routes,
    payloads: &Bound<'_, PyDict>,
    effects: &Bound<'_, PyDict>,
) -> PyResult<()> {
    let mut order = std::collections::HashMap::new();
    for (i, row) in tree
        .get_item("state")?
        .get_item("globals")?
        .try_iter()?
        .enumerate()
    {
        order.insert(row?.get_item(0)?.extract()?, i);
    }
    let mut profiles = std::collections::HashMap::new();
    for (path, row) in effects.iter() {
        profiles.insert(
            path.extract()?,
            Profile {
                native: row.get_item(0)?.extract()?,
                writes: names(&row.get_item(1)?)?,
                baseline: names(&row.get_item(2)?)?,
            },
        );
    }
    let dialogs = plan.get_item("dialogs")?;
    let mut assigned = names(&dialogs)?;
    assigned.extend(names(&records(plan, "registered")?)?);
    let mut scope = Scope {
        candidates,
        observed,
        counts,
        assigned,
        order,
        profiles,
    };
    for row in plan.get_item("journalRows")?.try_iter()? {
        let row = row?;
        let mut members = vec![];
        for pair in row.get_item(4)?.try_iter()? {
            let pair = pair?;
            members.push((pair.get_item(0)?.extract()?, pair.get_item(1)?.extract()?));
        }
        let journal = Journal {
            owner: row.get_item(0)?.extract()?,
            prefix: row.get_item(1)?.extract()?,
            low: row.get_item(2)?.extract()?,
            high: row.get_item(3)?.extract()?,
            rows: members,
        };
        let Some(recipe) = scope.journal(&journal) else {
            continue;
        };
        dialogs.set_item(&journal.owner, recipe.body)?;
        let range = (recipe.members, journal.low, journal.high);
        plan.get_item("loopFamilies")?
            .set_item(journal.owner, (vec![range], Vec::<String>::new()))?;
        plan.get_item("loopChildren")?
            .call_method1("extend", (recipe.fragments,))?;
        for (path, marker) in recipe.markers {
            payloads.set_item(path, marker)?;
        }
    }
    Ok(())
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(widget_candidates, module)?)?;
    module.add_function(wrap_pyfunction!(widget_journals, module)?)?;
    Ok(())
}
