//! Generate the bounded helper functions used by the region transfer rows.
pub mod audit;
pub mod effects;
pub mod identities;
pub mod vision;
use crate::{inventory::shapes::MAX_CELLS, keys::binding_key, transfer::Names};
use std::collections::BTreeMap;

/// Recovery spans are UTF-16. Verify both boundaries before reserving any
/// edit, so a failed site cannot leave a partial instrumentation plan.
pub fn rectangle_edits(
    script: &str,
    runtime: &str,
    path: &str,
    sites: Vec<(usize, usize)>,
    occupied: std::collections::HashSet<usize>,
) -> BTreeMap<usize, (usize, String)> {
    use crate::{positions::Positions, source::ScalarText};
    let mut edits = BTreeMap::new();
    if script.chars().count() != runtime.chars().count() {
        return edits;
    }
    let offsets = Positions::new(script);
    let masked = ScalarText::new(script);
    let actual = ScalarText::new(runtime);
    let limit = script.chars().count();
    let helper = format!("UMSF50_RecordRect{}(", binding_key(path, "region"));
    for (start, end) in sites {
        let lo = offsets.scalar(start);
        let hi = offsets.scalar(end);
        if lo >= hi
            || hi > limit
            || offsets.scalar(start.saturating_add(1)) == lo
            || offsets.scalar(end.saturating_add(1)) == hi
            || occupied.contains(&lo)
            || masked.slice(lo, hi) != actual.slice(lo, hi)
            || edits.insert(lo, (hi, helper.clone())).is_some()
        {
            return BTreeMap::new();
        }
    }
    edits
}

fn domain(path: &str, ids: &str) -> Result<Vec<i32>, String> {
    let entries = ids
        .split(',')
        .map(|s| {
            s.parse::<i32>()
                .ok()
                .filter(|n| (0..=i32::MAX - 2).contains(n))
        })
        .collect::<Option<Vec<_>>>();
    entries
        .filter(|ns| !ns.is_empty() && ns.windows(2).all(|p| p[0] < p[1]))
        .ok_or_else(|| format!("Bad region domain for {path}"))
}

pub fn scope(path: &str, key: &str, ids: &str) -> Result<String, String> {
    let ids = domain(path, ids)?;
    let mut list = vec![];
    let mut start = 0;
    for end in 0..ids.len() {
        if end + 1 < ids.len() && ids[end + 1] == ids[end] + 1 {
            continue;
        }
        let (first, last) = (ids[start] + 2, ids[end] + 2);
        let test = if first == last {
            format!("code=={first}")
        } else {
            format!("code>={first} && code<={last}")
        };
        list.push(format!("    if ({test}) {{ return true; }}"));
        start = end + 1;
    }
    Ok(galaxy!("ScopeRegion50")
        .replace("@key", key)
        .replace("@domain", &list.join("\n")))
}

fn mixed(path: &str, key: &str, ids: &str, witness: bool) -> Result<String, String> {
    let test = domain(path, ids)?
        .into_iter()
        .map(|n| format!("code=={}", n + 2))
        .collect::<Vec<_>>()
        .join(" || ");
    let mut body = galaxy!("MixedRect49").replace("@ids", &test);
    if witness {
        body = galaxy!("RectangleWitness50").to_owned()
            + &body
                .replace(
                    "if (code==0)",
                    "if (code==0 && area!=null && area==umsf50Rectangle@key)",
                )
                .replace(
                    "return UMSF47_RebuildShape(k,false,current);",
                    "return UMSF50_RecordRect@key(UMSF47_RebuildShape(k,false,null));",
                );
    }
    Ok(body.replace("@key", key))
}

fn cuts(key: &str, id: &str, radius: &str) -> Result<String, String> {
    if !id
        .parse::<i32>()
        .is_ok_and(|i| i > 0 && i.to_string() == id)
        || !radius.split_once('.').is_some_and(|(a, b)| {
            !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|n| n.is_ascii_digit())
        })
        || !radius
            .parse::<f64>()
            .is_ok_and(|r| (0.000244140625..524288.0).contains(&r))
    {
        return Err("Invalid circular exclusion recipe".into());
    }
    Ok(galaxy!("RegionCuts52")
        .replace("@key", key)
        .replace("@id", id)
        .replace("@radius", radius))
}

pub fn emit(
    shapes: BTreeMap<String, String>,
    slots: u32,
    rectangles: Names,
) -> Result<Vec<String>, String> {
    if shapes.is_empty() {
        return Ok(vec![]);
    }
    if slots > MAX_CELLS {
        return Err("Region family capacity exceeded".into());
    }
    let mut result = vec![
        galaxy!("WaitShapes")
            .replace("UMSW_", "UMSF47_")
            .replace("wait geometry", "field geometry"),
        galaxy!("PrivateRegion").into(),
    ];
    if slots > 0 {
        result.push(galaxy!("ShapeFamily50").replace("@capacity", &slots.to_string()));
    }
    let mut attached = false;
    for (path, form) in shapes {
        let key = binding_key(&path, "region");
        if let Some(data) = form.strip_prefix("Cuts52:") {
            let (id, radius) = data
                .split_once(':')
                .ok_or("Missing circular exclusion radius")?;
            result.push(cuts(&key, id, radius)?);
        } else if let Some(ids) = form.strip_prefix("Scope50:") {
            result.push(scope(&path, &key, ids)?);
        } else if let Some(ids) = form.strip_prefix("MixedRect49:") {
            result.push(mixed(&path, &key, ids, rectangles.contains(&path))?);
        } else if let Some(parts) = form.strip_prefix("Union49:") {
            let (base, extension) = parts
                .split_once('|')
                .filter(|(_, r)| !r.contains('|'))
                .ok_or_else(|| format!("Invalid union for {path}"))?;
            result.push(
                galaxy!("UnionRegion49")
                    .replace("@key", &key)
                    .replace("@base", base)
                    .replace("@extension", extension),
            );
        }
        attached |= form.ends_with("Attached");
    }
    if attached {
        result.push(galaxy!("AttachedRegion").into());
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_adjacent_manifest_ids_are_merged() {
        let result = scope("hud", "key", "1,2,3,7,9,10").unwrap();
        for code in ["code>=3 && code<=5", "code==9", "code>=11 && code<=12"] {
            assert!(result.contains(code));
        }
        for invalid in ["", "2,2", "3,2", "-1", "2147483646"] {
            assert!(scope("hud", "key", invalid).is_err());
        }
    }
}
