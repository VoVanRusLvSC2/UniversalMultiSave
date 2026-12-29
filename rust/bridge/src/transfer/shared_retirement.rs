//! Collect the Recovery projection once, then apply only complete plans.
use super::{
    live_owners::names,
    shared_routes::{evidence, SharedRoutes},
};
use pyo3::{
    prelude::*,
    types::{PyDict, PyList},
};
use std::collections::HashMap;
use ums_galaxy::transfer::{
    shared_retirement::{Effects, Facts, Item, State, Update},
    Names,
};

fn items(tree: &Bound<'_, PyAny>) -> PyResult<Vec<Item>> {
    let mut uses: HashMap<String, Vec<String>> = HashMap::new();
    for row in tree.get_item("sharedUses")?.try_iter()? {
        let row = row?;
        uses.insert(row.get_item(0)?.extract()?, row.get_item(1)?.extract()?);
    }
    let mut all = vec![];
    for pair in tree.get_item("sharedFactories")?.try_iter()? {
        let pair = pair?;
        let name: String = pair.get_item(0)?.extract()?;
        let info = pair.get_item(1)?;
        let parent: String = info.get_item("parent")?.extract()?;
        let text = |key: &str| -> PyResult<String> {
            Ok(info
                .call_method1("get", (key,))?
                .extract::<Option<String>>()?
                .unwrap_or_default())
        };
        let flag = |key: &str| info.call_method1("get", (key,))?.is_truthy();
        let data = evidence(
            &info,
            uses.get(&name).cloned().unwrap_or_default(),
            uses.get(&parent).cloned().unwrap_or_default(),
        )?;
        all.push(Item {
            known: uses.contains_key(&name),
            name,
            parent,
            data,
            callback: text("closedCursor")?,
            host: text("field")?,
            constructor: text("create")?,
            single: flag("single")?,
            caption: flag("caption")?,
            decorated: flag("before")?,
        });
    }
    Ok(all)
}
fn facts(registry: &Bound<'_, PyAny>, rows: &[Item]) -> PyResult<Facts> {
    let mut facts = Facts::default();
    let effects = registry.getattr("effects")?;
    let broadcasts = registry.getattr("broadcasts")?;
    for row in rows.iter().filter(|row| row.parent.starts_with('#')) {
        if row.single && effects.contains(&row.name)? {
            let record = effects.get_item(&row.name)?;
            facts.effects.insert(
                row.name.clone(),
                Effects {
                    makers: record.get_item(0)?.extract()?,
                    writes: names(&record.get_item(1)?)?,
                    read: record.get_item(2)?.is_truthy()?,
                    opaque: record.get_item(3)?.is_truthy()?,
                },
            );
        }
        if broadcasts.contains(&row.name)? {
            let mut owners = vec![];
            for site in broadcasts.get_item(&row.name)?.try_iter()? {
                let chain = site?.get_item("chain")?;
                owners.push(if chain.is_empty()? {
                    String::new()
                } else {
                    chain.get_item(0)?.extract()?
                });
            }
            facts.origins.insert(row.name.clone(), owners);
        }
    }
    Ok(facts)
}
fn apply(recipes: &Bound<'_, PyAny>, report: &Bound<'_, PyList>, plan: Update) -> PyResult<()> {
    for (path, var) in plan.close {
        recipes.getattr("windows")?.call_method1("add", (&path,))?;
        recipes.getattr("retired")?.set_item(path, var)?;
    }
    for path in plan.boxes {
        recipes
            .getattr("checkboxes")?
            .call_method1("add", (path,))?;
    }
    recipes
        .getattr("lists")?
        .call_method1("update", (plan.lists,))?;
    for change in plan.changes {
        let path = change.path;
        let (mut body, mut dependency, count): (String, String, usize) =
            recipes.get_item(&path)?.extract()?;
        if let Some(art) = change.art {
            body += &art.owner;
            recipes
                .getattr("owner_checks")?
                .call_method1("add", (&path,))?;
            recipes.getattr("artwork")?.set_item(&path, art.kind)?;
            recipes
                .getattr("derived_art")?
                .set_item(&path, art.parent)?;
        }
        dependency += &change.dependency;
        recipes.set_item(path, (body, dependency, count))?;
    }
    for note in plan.notes {
        report.append(note)?;
    }
    Ok(())
}

#[pyfunction]
fn shared_local(name: &str) -> bool {
    ums_galaxy::transfer::shared_retirement::reserved(name)
}
#[pyfunction]
fn shared_retirements(
    routes: &SharedRoutes,
    tree: &Bound<'_, PyAny>,
    recipes: &Bound<'_, PyDict>,
    registry: &Bound<'_, PyAny>,
    source: &str,
    scope: (Names, Names),
    report: &Bound<'_, PyList>,
) -> PyResult<()> {
    let (startup, excluded) = scope;
    if startup.is_empty() || recipes.is_empty() {
        return Ok(());
    }
    let rows = items(tree)?;
    let fields = |k: &str| names(&recipes.getattr(k)?);
    let state = State {
        present: names(recipes)?,
        startup,
        excluded,
        windows: fields("windows")?,
        hosts: fields("hosts")?,
        artwork: fields("artwork")?,
        stock: fields("stock")?,
        owners: fields("owner_checks")?,
        buttons: fields("broadcast_buttons")?,
        checkboxes: fields("checkboxes")?,
    };
    let facts = if state.hosts.is_empty() {
        Facts::default()
    } else {
        facts(registry, &rows)?
    };
    apply(
        recipes,
        report,
        state.plan(&rows, &facts, &routes.0, source),
    )
}
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(shared_local, module)?)?;
    module.add_function(wrap_pyfunction!(shared_retirements, module)?)?;
    Ok(())
}
