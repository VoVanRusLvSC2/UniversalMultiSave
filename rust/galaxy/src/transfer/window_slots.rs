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
