//! Decode Recovery declarations and list evidence identically for the main
//! script and editable includes. The caller supplies the external symbol scope.
use super::{Failure, Value};
use crate::projection::{name, number, rows};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::widget_sites::dimensions::{Handles, Type},
    transfer::{
        registry::cursor::{self, Candidate, External, Prefix},
        Names,
    },
};
fn error(e: serde_json::Error) -> Failure {
    Failure::Query(format!("Invalid include UI evidence: {e}"))
}
macro_rules! from {
    ($v:expr) => {
        serde_json::from_value($v.clone()).map_err(error)?
    };
}

pub(super) fn handles(tree: &Value) -> Result<Handles, Failure> {
    let state = &tree["state"];
    let mut types = Handles::default();
    let ty = |v: &Value| -> Result<Type, Failure> {
        Ok(Type {
            name: name(&v[1])?,
            dims: from!(v[2]),
        })
    };
    for row in rows(state, "globals")? {
        types.globals.insert(name(&row[0])?, ty(row)?);
    }
    for rec in rows(state, "records")? {
        for r in rec[1]
            .as_array()
            .ok_or_else(|| Failure::Query("Expected record fields".into()))?
        {
            types.fields.insert((name(&rec[0])?, name(&r[0])?), ty(r)?);
        }
    }
    for key in ["unsafeScalar", "invalidWrites"] {
        for r in rows(&tree["widgets"], key)? {
            types.unsafe_names.insert(name(r)?);
        }
    }
    if let Some(whole) = tree.get("wholeRecords") {
        types.whole = from!(whole);
    }
    for row in tree["intConstants"].as_array().into_iter().flatten() {
        if let Some(s) = row[1]
            .as_str()
            .filter(|s| s.len() < 10 && s.bytes().all(|c| c.is_ascii_digit()))
        {
            if let Ok(n) = s.parse() {
                types.constants.insert(name(&row[0])?, n);
            }
        }
    }
    Ok(types)
}

pub(super) fn list_prefixes(
    w: &Value,
    targets: &Names,
    external: &External<'_>,
) -> Result<BTreeMap<String, Vec<String>>, Failure> {
    let mut lists = vec![];
    for row in rows(w, "registeredLists")? {
        lists.push(Prefix {
            source: Candidate {
                site: number(&row[0])?,
                kind: name(&row[1])?,
                symbols: from!(row[2]),
            },
            labels: from!(row[3]),
            selected: from!(row[4]),
            offset: row.get(5).map(number).transpose()?.unwrap_or_default(),
        });
    }
    if lists.is_empty() {
        return Ok(Default::default());
    }
    let owners: Vec<(String, String, String)> = from!(w["widgetOwners"]);
    let names = rows(w, "registrations")?
        .iter()
        .map(|r| name(&r[0]))
        .collect::<Result<_, _>>()?;
    Ok(cursor::prefixes(&owners, names, targets, lists, external)
        .map_err(Failure::InvalidPlan)?
        .into_iter()
        .collect())
}
