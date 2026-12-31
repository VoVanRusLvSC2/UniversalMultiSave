//! Validate each saved dialog constructor even when the dialog is still live.
use super::{owners::indexed, Fields, Names};

pub fn emit(rows: &Fields, windows: &Names) -> (Vec<String>, Vec<String>) {
    let mut checks = Vec::new();
    let mut report = Vec::new();
    let guard = galaxy!("WindowSlot50")
        .trim()
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    for (path, kind, dims) in rows {
        if kind != "Dialog" || !windows.contains(path) {
            continue;
        }
        let axes: Vec<_> = dims.iter().map(|(name, _)| name.clone()).collect();
        let key = indexed(path, "Dialog", &axes);
        for (axis, size) in dims {
            checks.push(format!("    {axis}=0; while ({axis}<{size}) {{"));
        }
        checks.push(format!("    k={key};"));
        checks.push(guard.clone());
        for axis in axes.iter().rev() {
            checks.push(format!("    {axis}+=1; }}"));
        }
        let sizes = if dims.is_empty() {
            "-".to_owned()
        } else {
            dims.iter()
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(",")
        };
        report.push(format!("WindowSlots50\tDialog\t{path}\t{sizes}"));
    }
    (checks, report)
}

// Only canonical, nonempty lists of literal index tuples are admissible.
// A constant true or a repeated axis would silently turn holes into windows.
pub fn grid_slots(path: &str, mask: &str) -> Option<Vec<Vec<usize>>> {
    let rank = path.matches('[').count();
    if !(1..=2).contains(&rank) {
        return None;
    }
    let list = mask.strip_prefix('(').and_then(|s| s.strip_suffix(')'))?;
    let mut cells = Vec::new();
    for cell in list.split(" || ") {
        let row = cell.strip_prefix('(').and_then(|s| s.strip_suffix(')'))?;
        let indices = row
            .split(" && ")
            .enumerate()
            .map(|(i, s)| {
                let literal = s.strip_prefix(&format!("i{i}=="))?;
                let n = literal.parse::<usize>().ok()?;
                (n.to_string() == literal).then_some(n)
            })
            .collect::<Option<Vec<_>>>()?;
        if indices.len() != rank || cells.last().is_some_and(|p| p >= &indices) {
            return None;
        }
        cells.push(indices);
    }
    (1..=64).contains(&cells.len()).then_some(cells)
}

pub fn page_name(path: &str) -> String {
    format!(
        "UMSF68_PageLink{}",
        crate::keys::binding_key(path, "Dialog")
    )
}

// Use the owner's stable slot key, not the current selection. The author
// can change the selection without moving the already-open panel.
pub fn page_template(path: &str, pages: &str, cells: &[Vec<usize>]) -> String {
    let base = crate::keys::binding_key(pages, "Dialog");
    let mut cases = Vec::new();
    for cell in cells {
        let mut address = pages.to_owned();
        let mut key = base.clone();
        for (i, n) in cell.iter().enumerate() {
            address = address.replace(&format!("[i{i}]"), &format!("[{n}]"));
            key += &format!("_{n}");
        }
        cases.push(format!(r#"if ((phase==0 && actual>0 && actual=={address}) || (phase!=0 && layout=="0 relative {key}")) {{ target={address}; owner="{key}"; matches+=1; }}"#));
    }
    galaxy!("StartupPages68")
        .replace("@name", &page_name(path))
        .replace("@cases", &cases.join("\n    "))
}
