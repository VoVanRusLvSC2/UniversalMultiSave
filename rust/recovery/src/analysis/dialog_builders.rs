//! Compute constructor eligibility from the same Recovery tree as the field
//! inventory. Do not equate an integer declaration with a control handle.
use super::{input, Analysis, Failure, Scalar, Value};
use crate::projection::{name, number, rows};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    frames::scroll::Claims,
    inventory::{dialog_projection, widget_sites::dimensions},
    transfer::{registry::cursor::External, Names},
};

fn error(e: serde_json::Error) -> Failure {
    Failure::Query(e.to_string())
}
use super::widget_types::{handles, list_prefixes};
#[derive(Default)]
struct Candidates {
    scalar: Vec<String>,
    records: Vec<String>,
    prefixes: BTreeMap<String, Vec<String>>,
    list_siblings: BTreeMap<String, Vec<String>>,
}

// Keep a fixed array atomic. The branch must publish every claimed cell
// exactly once, with an in-range literal and no other dynamic writer.
fn list_siblings(
    facts: &Value,
    types: &dimensions::Handles,
    external: &Names,
    counts: &dimensions::Counts,
) -> Result<BTreeMap<String, Vec<String>>, Failure> {
    let mut literals = vec![];
    let mut targets = Names::new();
    let mut sites = std::collections::HashSet::new();
    for r in rows(facts, "registrations")? {
        if r[1] == "Control" {
            sites.insert((name(&r[0])?, number(&r[2])?));
        }
    }
    for claim in rows(facts, "literalSlots")? {
        let path = name(&claim[0])?;
        let pos = number(&claim[2])?;
        if !path.ends_with("[]")
            || !path.contains('.')
            || external.contains(path.split('.').next().unwrap())
            || !sites.remove(&(path.clone(), pos))
        {
            continue;
        }
        targets.insert(path.clone());
        literals.push((path, name(&claim[1])?, pos));
    }
    let (dims, _) = types
        .resolve(&targets, false)
        .map_err(Failure::InvalidPlan)?;
    Ok(
        dimensions::literal_cells(literals, &dims, counts, &Default::default())
            .into_iter()
            .map(|(field, slots)| (field, slots.into_keys().collect()))
            .collect(),
    )
}

fn candidates(tree: &Value, external: &Names, lists: bool) -> Result<Candidates, Failure> {
    if !rows(tree, "errors")?.is_empty() {
        return Ok(Candidates::default());
    }
    let facts = &tree["widgets"];
    let mut counts = HashMap::new();

    for row in rows(facts, "registrations")? {
        let path = name(&row[0])?;
        *counts.entry(path).or_insert(0usize) += 1;
    }
    let unique: Names = counts
        .iter()
        .filter(|(path, n)| {
            **n == 1 && !external.contains(path.split('.').next().unwrap_or_default())
        })
        .map(|(path, _)| path.clone())
        .collect();
    if unique.is_empty() {
        return Ok(Candidates::default());
    }
    let types = handles(tree)?;
    let mut result = Candidates::default();
    for row in rows(&tree["state"], "globals")? {
        let path = name(&row[0])?;
        let decl = &types.globals[&path];
        if decl.name == "int"
            && decl.dims.is_empty()
            && unique.contains(&path)
            && !types.unsafe_names.contains(&path)
        {
            result.scalar.push(path.clone());
        }
    }
    // Scalar record leaves need no evaluation of unrelated array bounds.
    result.records = types
        .resolve(&unique, true)
        .map_err(Failure::InvalidPlan)?
        .0
        .into_keys()
        .collect();
    if !lists {
        return Ok(result);
    }
    let targets = result
        .records
        .iter()
        .chain(&result.scalar)
        .cloned()
        .collect();
    result.prefixes = list_prefixes(facts, &targets, &External::Symbols(external.clone()))?;
    // A list published before its first item has no prefix.
    if !rows(facts, "registeredLists")?.is_empty() {
        result.list_siblings = list_siblings(facts, &types, external, &counts)?;
    }
    Ok(result)
}

impl Analysis<'_> {
    pub fn dialog_builders(
        &mut self,
        source: &str,
        tree: &Value,
        external: &Names,
        scroll: &Claims,
    ) -> Result<Value, Failure> {
        let mut hidden = false;
        let raw = if source.contains("DialogCreate") {
            let fields = if source.contains("DialogControlLastCreated")
                || source.contains("DialogLastCreated")
            {
                candidates(tree, external, source.contains("DialogControlAddItem"))?
            } else {
                Candidates::default()
            };
            if source.contains("UMSL47_HideDialog") {
                let mut spans = vec![];
                for f in rows(tree, "functions")? {
                    if f[2] == "UMSL47_HideDialog" {
                        spans.push((number(&f[0])?, number(&f[1])?));
                    }
                }
                hidden = dialog_projection::retained(source, &spans);
            }
            let mut imports = external.iter().collect::<Vec<_>>();
            imports.sort();
            self.request(
                "umsDialogBuilders",
                &[
                    Scalar::Text(input(source.to_owned())),
                    Scalar::Boolean(true),
                    Scalar::Text(serde_json::to_string(&fields.records).map_err(error)?),
                    Scalar::Boolean(false),
                    Scalar::Text(serde_json::to_string(&fields.scalar).map_err(error)?),
                    Scalar::Boolean(false),
                    Scalar::Boolean(true),
                    Scalar::Text("[]".into()),
                    Scalar::Text(serde_json::to_string(&imports).map_err(error)?),
                    Scalar::Text(serde_json::to_string(&fields.prefixes).map_err(error)?),
                    Scalar::Text(serde_json::to_string(scroll).map_err(error)?),
                    Scalar::Text(serde_json::to_string(&fields.list_siblings).map_err(error)?),
                ],
            )?
            .ok_or_else(|| Failure::Query("Missing dialog constructor analysis".into()))?
        } else {
            "{}".into()
        };
        let normalized = dialog_projection::normalize(&raw, external, hidden, !scroll.is_empty())
            .map_err(Failure::InvalidPlan)?;
        serde_json::from_str(&normalized).map_err(error)
    }
}

#[test]
fn list_sibling_cells_require_exact_coverage() {
    let mut tree = serde_json::json!({"widgets":{"registrations":[["ui.icons[]","Control",10],["ui.icons[]","Control",20]],
        "literalSlots":[["ui.icons[]","1",10],["ui.icons[]","3",20]],"invalidWrites":[],"unsafeScalar":[]},
        "state":{"globals":[["ui","Panel",[]]],"records":[["Panel",[["icons","int",["4"]]]]]}});
    let check = |t: &Value, imports: &Names| {
        list_siblings(
            &t["widgets"],
            &handles(t).unwrap(),
            imports,
            &[("ui.icons[]".into(), 2)].into(),
        )
        .unwrap()
    };
    assert_eq!(
        check(&tree, &Names::new())["ui.icons[]"],
        ["ui.icons[1]", "ui.icons[3]"]
    );
    assert!(check(&tree, &["ui".to_string()].into()).is_empty());
    for bad in ["4", "1", "03", "i"] {
        tree["widgets"]["literalSlots"][1][1] = serde_json::json!(bad);
        assert!(check(&tree, &Names::new()).is_empty());
    }
}

#[test]
fn scalar_candidates_require_unique_private_publication() {
    let mut tree = serde_json::json!({"errors":[],"widgets":{"registrations":[["x"],["many"],["many"],["ui.label"],["lib.button"],["escaped"],["arr"]],"invalidWrites":["escaped"],"unsafeScalar":[]},
        "state":{"globals":[["x","int",[]],["many","int",[]],["ui","Panel",[]],["lib","Panel",[]],["escaped","int",[]],["arr","int",["N"]]],"records":[["Panel",[["label","int",[]],["button","int",[]]]]]}});
    let imports = ["lib".to_owned()].into();
    let found = candidates(&tree, &imports, false).unwrap();
    assert_eq!(found.scalar, ["x"]);
    assert_eq!(found.records, ["ui.label"]);
    tree["wholeRecords"] = serde_json::json!(["ui"]);
    assert!(candidates(&tree, &imports, false)
        .unwrap()
        .records
        .is_empty());
}
