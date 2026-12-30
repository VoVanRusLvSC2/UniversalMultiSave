//! Compute constructor eligibility from the same Recovery tree as the field
//! inventory. Do not equate an integer declaration with a control handle.
use super::{input, Analysis, Failure, Scalar, Value};
use crate::projection::{name, number, rows};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::{
    frames::scroll::Claims,
    inventory::{
        dialog_projection,
        widget_sites::dimensions::{Handles, Type},
    },
    transfer::{
        registry::cursor::{self, Candidate, External, Prefix},
        Names,
    },
};

fn error(e: serde_json::Error) -> Failure {
    Failure::Query(e.to_string())
}
fn ty(row: &Value) -> Result<Type, Failure> {
    Ok(Type {
        name: name(&row[1])?,
        dims: serde_json::from_value(row[2].clone()).map_err(error)?,
    })
}

#[derive(Default)]
struct Candidates {
    scalar: Vec<String>,
    records: Vec<String>,
    prefixes: BTreeMap<String, Vec<String>>,
}

fn candidates(tree: &Value, external: &Names, lists: bool) -> Result<Candidates, Failure> {
    if !rows(tree, "errors")?.is_empty() {
        return Ok(Candidates::default());
    }
    let facts = &tree["widgets"];
    let mut counts = HashMap::new();
    let mut registrations = vec![];
    for row in rows(facts, "registrations")? {
        let path = name(&row[0])?;
        *counts.entry(path.clone()).or_insert(0usize) += 1;
        registrations.push(path);
    }
    let unique: Names = counts
        .into_iter()
        .filter(|(path, n)| {
            *n == 1 && !external.contains(path.split('.').next().unwrap_or_default())
        })
        .map(|(path, _)| path)
        .collect();
    if unique.is_empty() {
        return Ok(Candidates::default());
    }
    let mut types = Handles::default();
    for key in ["unsafeScalar", "invalidWrites"] {
        for value in rows(facts, key)? {
            types.unsafe_names.insert(name(value)?);
        }
    }
    if let Some(whole) = tree.get("wholeRecords") {
        types.whole = serde_json::from_value(whole.clone()).map_err(error)?;
    }
    let mut result = Candidates::default();
    let state = &tree["state"];
    for row in rows(state, "globals")? {
        let path = name(&row[0])?;
        let decl = ty(row)?;
        if decl.name == "int"
            && decl.dims.is_empty()
            && unique.contains(&path)
            && !types.unsafe_names.contains(&path)
        {
            result.scalar.push(path.clone());
        }
        types.globals.insert(path, decl);
    }
    for record in rows(state, "records")? {
        let owner = name(&record[0])?;
        for member in record[1]
            .as_array()
            .ok_or_else(|| Failure::Query("Malformed UI record".into()))?
        {
            types
                .fields
                .insert((owner.clone(), name(&member[0])?), ty(member)?);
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
    let mut prefixes = vec![];
    for row in rows(facts, "registeredLists")? {
        prefixes.push(Prefix {
            source: Candidate {
                site: number(&row[0])?,
                kind: name(&row[1])?,
                symbols: serde_json::from_value(row[2].clone()).map_err(error)?,
            },
            labels: serde_json::from_value(row[3].clone()).map_err(error)?,
            selected: serde_json::from_value(row[4].clone()).map_err(error)?,
            offset: row.get(5).map(number).transpose()?.unwrap_or_default(),
        });
    }
    if !prefixes.is_empty() {
        let mut owners = vec![];
        for row in rows(facts, "widgetOwners")? {
            owners.push((name(&row[0])?, name(&row[1])?, name(&row[2])?));
        }
        let targets = result
            .records
            .iter()
            .chain(&result.scalar)
            .cloned()
            .collect();
        result.prefixes = cursor::prefixes(
            &owners,
            registrations,
            &targets,
            prefixes,
            &External::Symbols(external.clone()),
        )
        .map_err(Failure::InvalidPlan)?
        .into_iter()
        .collect();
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
