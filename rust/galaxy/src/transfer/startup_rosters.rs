//! A constructor publishes either a sequence of literal cell addresses or
//! ranges from a bounded loop. Compare both against the full child inventory.
use crate::{
    keys::binding_key,
    packed::tokens,
    transfer::{art_order, ascii_json},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub type Range = (String, usize, usize, String);
pub type Slot = (String, String, String);
pub type Bindings<'a> = HashMap<&'a str, (&'a str, &'a str)>;

pub fn bindings<'a>(parent: &str, rows: &'a [String]) -> Option<Bindings<'a>> {
    let mut fields = HashMap::new();
    for row in rows {
        if let Some(tail) = row.strip_prefix("BuilderControl49\tControl\t") {
            let mut r = tail.split('\t');
            let name = r.next()?;
            if r.next()? == parent && fields.insert(name, (r.next()?, r.next()?)).is_some() {
                return None;
            }
        }
    }
    (!fields.is_empty()).then_some(fields)
}

pub fn members<'a>(fields: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    fields.filter(|f| seen.insert(*f)).collect()
}

fn projected(fields: &Bindings, slots: &[Slot], rows: &[String], parent: &str) -> bool {
    let mut cells = HashMap::<&str, Vec<usize>>::new();
    for (field, cell, kind) in slots {
        let Some((ty, "Raw48")) = fields.get(field.as_str()).copied() else {
            return false;
        };
        let Ok(i) = cell.parse::<usize>() else {
            return false;
        };
        if !matches!(kind.as_str(), "Image" | "Label")
            || ty != format!("c_triggerControlType{kind}")
            || i.to_string() != *cell
        {
            return false;
        }
        cells.entry(field).or_default().push(i);
    }
    fields.len() == cells.len()
        && cells.into_iter().all(|(name, mut indices)| {
            indices.sort_unstable();
            if indices.windows(2).any(|p| p[0] == p[1]) {
                return false;
            }
            let prefix = format!("ProjectedSlots49\tControl\t{name}\t");
            let csv = indices
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let mut matched = rows.iter().filter_map(|row| row.strip_prefix(&prefix));
            matched.next() == Some(&format!("{parent}\t{csv}")) && matched.next().is_none()
        })
}

pub fn matches_projected(parent: &str, slots: &[Slot], rows: &[String]) -> bool {
    bindings(parent, rows).is_some_and(|fields| projected(&fields, slots, rows, parent))
}

pub fn matches_bounded(parent: &str, slots: &[Range], rows: &[String]) -> bool {
    let Some(fields) = bindings(parent, rows) else {
        return false;
    };
    let mut types = HashMap::<&str, HashMap<usize, &str>>::new();
    for (field, start, stop, kind) in slots {
        if !fields.contains_key(field.as_str()) || start > stop || *stop >= 512 {
            return false;
        }
        let cells = types.entry(field).or_default();
        for index in *start..=*stop {
            if cells.insert(index, kind).is_some() {
                return false;
            }
        }
    }
    fields.len() == types.len()
        && types.into_iter().all(|(name, cells)| {
            let (native, mode) = fields[name];
            if !matches!(mode, "Child" | "Raw48")
                || cells.keys().any(|&i| i >= cells.len())
                || (!name.contains("[i0]") && cells.len() != 1)
            {
                return false;
            }
            if cells.values().all(|ty| *ty == native) {
                return true;
            }
            if mode != "Raw48" || !native.starts_with("UMSF48_Cell") {
                return false;
            }
            let prefix = format!("CellRange48\tControl\t{name}\t");
            let mut actual = rows.iter().filter_map(|row| row.strip_prefix(&prefix));
            slots
                .iter()
                .filter(|(p, ..)| p == name)
                .all(|(_, a, b, k)| actual.next() == Some(&format!("{a}\t{b}\t{k}")))
                && actual.next().is_none()
        })
}

pub fn digest(words: &[&str]) -> String {
    format!("{:x}", Sha256::digest(ascii_json(&json!(words))))
}

pub fn projected_digest(parent: &str, recipe: &[String]) -> Result<String, String> {
    let key = binding_key(parent, "Dialog");
    let mut lines = Vec::new();
    for statement in recipe {
        let words = tokens(statement)?;
        let name = words.first().ok_or("Empty projected constructor")?;
        let creator = name.starts_with("libNtve_gf_CreateDialogItem");
        let prefix = if creator || *name == "DialogControlSetVisible" {
            "UMSX_"
        } else {
            ""
        };
        let expr = format!("{prefix}{}", statement.trim());
        lines.push(if creator||*name=="DialogCreate"{
            format!(r#"if({expr}<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {key} {name}");return;}}"#)
        }else{format!("{expr};")});
    }
    Ok(digest(&tokens(&lines.join("\n"))?))
}

pub fn verify_projection(
    parent: &str,
    record: &str,
    children: &[&str],
    body: &[&str],
    rows: &[String],
) -> Result<(), String> {
    let err = || format!("Changed projected window family {parent}");
    let parts = record.split('\t').collect::<Vec<_>>();
    let ["FixedProjection50", "Dialog", name, data, hash] = parts.as_slice() else {
        return Err(err());
    };
    let slots: Vec<Slot> = serde_json::from_str(data).map_err(|_| err())?;
    if *name != parent
        || members(slots.iter().map(|s| s.0.as_str())) != children
        || !matches_projected(parent, &slots, rows)
        || digest(body) != *hash
    {
        return Err(err());
    }
    Ok(())
}

pub fn verify_bounded(
    record: &str,
    children: &[&str],
    body: &[&str],
    rows: &[String],
    packed: bool,
) -> Result<(), String> {
    let parts = record.split('\t').collect::<Vec<_>>();
    let ["FixedBounded50", "Dialog", parent, data, hash, _] = parts.as_slice() else {
        return Err("Invalid bounded family".into());
    };
    let err = || format!("Changed bounded window family {parent}");
    let slots: Vec<Range> = serde_json::from_str(data).map_err(|_| err())?;
    if members(slots.iter().map(|s| s.0.as_str())) != children
        || !matches_bounded(parent, &slots, rows)
        || !art_order::matches(body, hash, packed)
    {
        return Err(err());
    }
    Ok(())
}

/// A high-water mark is not the allocation width. Empty tails are written
/// as marker 1, distinct from a missing bank entry (0).
pub fn guards(record: &str, rows: &[String]) -> Result<Vec<String>, String> {
    let parts = record.split('\t').collect::<Vec<_>>();
    let ["FixedBounded50", "Dialog", parent, data, _, sizes] = parts.as_slice() else {
        return Err("Invalid bounded family".into());
    };
    let err = || format!("Incomplete startup dimensions {parent}");
    let slots: Vec<Range> = serde_json::from_str(data).map_err(|_| err())?;
    let widths: Value = serde_json::from_str(sizes).map_err(|_| err())?;
    let widths = widths.as_object().ok_or_else(err)?;
    let fields = bindings(parent, rows).ok_or_else(err)?;
    let mut high: HashMap<&str, usize> = HashMap::new();
    let mut blocks = Vec::new();
    for (path, a, b, kind) in &slots {
        let (_, mode) = fields.get(path.as_str()).copied().ok_or_else(err)?;
        if a > b || *b >= 512 || !matches!(mode, "Child" | "Raw48") {
            return Err(err());
        }
        let top = high.entry(path).or_default();
        *top = (*top).max(b + 1);
        let value = if mode == "Raw48" {
            format!("{kind}+2")
        } else {
            "2".into()
        };
        blocks.push((path, *a, *b, value));
    }
    if high.len() != fields.len()
        || widths.len() != high.keys().filter(|p| p.contains("[i0]")).count()
    {
        return Err(err());
    }
    for (path, width) in widths {
        if !path.contains("[i0]") {
            return Err(err());
        }
        let start = *high.get(path.as_str()).ok_or_else(err)?;
        let end = width
            .as_u64()
            .filter(|&n| n >= start as u64 && n <= i32::MAX as u64)
            .ok_or_else(err)? as usize;
        if end > start {
            blocks.push((path, start, end - 1, "1".into()));
        }
    }
    Ok(blocks
        .into_iter()
        .map(|(path, a, b, value)| {
            let mut addr = format!("\"{}\"", binding_key(path, "Control"));
            let indexed = widths.contains_key(path);
            if indexed {
                addr += r#"+"_"+IntToString(i0)"#;
            }
            let block = galaxy!("BoundedCell50")
                .trim()
                .replace("@address", &addr)
                .replace("@marker", fields[path.as_str()].1)
                .replace("@expected", &value);
            if indexed {
                format!("i0={a}; while (i0<={b}) {{\n{block}\n    i0+=1;\n}}")
            } else {
                block
            }
        })
        .collect())
}
