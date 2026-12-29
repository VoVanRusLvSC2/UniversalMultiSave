//! Prove region layouts after trigger dispatch has removed its rows. Ownership
//! is keyed by the declaration path, never by a stale report position.
use super::policy::Field;
use crate::transfer::{registry::layout::declaration, Names};
use std::collections::HashMap;

pub const MAX_CELLS: u32 = 256;
pub type Family = (String, Vec<String>);
pub struct Claim {
    pub path: String,
    pub recipe: String,
    pub verdict: String,
    pub evidence: String,
}

pub fn pending(report: &[String], candidates: &Names) -> Result<HashMap<String, usize>, String> {
    let mut result = HashMap::new();
    for (i, line) in report.iter().enumerate() {
        let Some(tail) = line.strip_prefix("Partial\tregion\t") else {
            continue;
        };
        let name = tail.split('\t').next().unwrap();
        if candidates.contains(name) && result.insert(name.to_owned(), i).is_some() {
            return Err(format!("Duplicate pending region verdict for {name}"));
        }
    }
    if let Some(name) = candidates.iter().filter(|n| !result.contains_key(*n)).min() {
        return Err(format!("Missing pending region verdict for {name}"));
    }
    Ok(result)
}

fn extent(axis: &str, n: usize, limit: &str) -> Option<u32> {
    if axis != format!("i{n}") || !limit.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    limit.parse().ok().filter(|&value| value > 0)
}

pub fn bind(
    rows: &[Field],
    mut available: Names,
    scopes: &HashMap<String, Vec<i32>>,
    families: Vec<Family>,
) -> (u32, Vec<Claim>) {
    let mut claims = vec![];
    let fields: Vec<_> = rows
        .iter()
        .filter(|f| f.kind == "region")
        .map(|f| (declaration(&f.path), f))
        .collect();
    for (key, field) in &fields {
        let path = &field.path;
        let Some(ids) = scopes.get(key).filter(|v| !v.is_empty()) else {
            continue;
        };
        if !field
            .axes
            .iter()
            .enumerate()
            .all(|(i, (axis, size))| extent(axis, i, size).is_some())
            || !available.remove(path)
        {
            continue;
        }
        let domain = ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
        let dims = if field.axes.is_empty() {
            "-".into()
        } else {
            field
                .axes
                .iter()
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(",")
        };
        let detail = "Read-only map scope. Null, whole map and manifest identity checked.";
        claims.push(Claim {
            path: path.clone(),
            recipe: format!("Scope50:{domain}"),
            verdict: format!("Supported\tregion\t{path}\t{detail}"),
            evidence: format!("ScopeRegion50\tregion\t{path}\t{domain}\t{dims}"),
        });
    }
    let mut base = 0u32;
    for (constructor, paths) in families {
        if !matches!(constructor.as_str(), "RegionCircle" | "RegionRect") || paths.is_empty() {
            continue;
        }
        let required: Names = paths.iter().cloned().collect();
        if required.len() != paths.len() {
            continue;
        }
        let mut missing = required.clone();
        let mut group = vec![];
        let mut end = base;
        for (key, field) in &fields {
            if !required.contains(key) {
                continue;
            }
            if !missing.remove(key) || !available.contains(&field.path) {
                group.clear();
                break;
            }
            let [(axis, limit)] = field.axes.as_slice() else {
                group.clear();
                break;
            };
            let Some(width) = extent(axis, 0, limit).filter(|&n| n <= MAX_CELLS - end) else {
                group.clear();
                break;
            };
            group.push((&field.path, end, width));
            end += width;
        }
        // A single missing or multiply owned row invalidates the whole
        // family. Reserve nothing until all aliases have been accounted for.
        if group.is_empty() || !missing.is_empty() {
            continue;
        }
        for (path, offset, width) in group {
            available.remove(path);
            let plan = format!("{constructor}:{base}:{offset}:{width}:{end}");
            let detail = format!(
                "Closed {constructor} family. Identity, null, bounds and alias targets checked."
            );
            claims.push(Claim {
                path: path.clone(),
                recipe: format!("Family50:{plan}"),
                verdict: format!("Supported\tregion\t{path}\t{detail}"),
                evidence: format!("ShapeFamily50\tregion\t{path}\t{plan}"),
            });
        }
        base = end;
    }
    (base, claims)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(path: &str, width: u32) -> Field {
        Field {
            path: path.into(),
            kind: "region".into(),
            axes: vec![("i0".into(), width.to_string())],
        }
    }
    #[test]
    fn failed_family_cannot_shift_other_owners() {
        let fields = [row("a[i0]", 100), row("b[i0]", 157), row("c[i0]", 4)];
        let available = fields.iter().map(|row| row.path.clone()).collect();
        let (width, claims) = bind(
            &fields,
            available,
            &HashMap::new(),
            vec![
                ("RegionRect".into(), vec!["a[]".into(), "missing[]".into()]),
                ("RegionRect".into(), vec!["a[]".into(), "b[]".into()]),
                ("RegionCircle".into(), vec!["c[]".into(), "a[]".into()]),
            ],
        );
        assert_eq!(width, 104);
        assert_eq!(claims[0].recipe, "Family50:RegionCircle:0:0:100:104");
        assert_eq!(claims[1].recipe, "Family50:RegionCircle:0:100:4:104");
    }
}
