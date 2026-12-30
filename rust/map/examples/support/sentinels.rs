use super::{invalid, io, Value};
use std::collections::BTreeSet;
/// Check the reason a handle can use an integer slot. A declaration by
/// itself does not establish that an assignment is unreachable.
pub(super) fn sentinels(data: &Value, report: &str) -> io::Result<()> {
    use ums_galaxy::{inventory::policy::Widget, transfer::registry::layout::declaration};
    let inventory = &data["fieldInventory"];
    let proof = &inventory["sentinels"];
    let mut expected = vec![];
    let mut actual = vec![];
    for line in report.lines() {
        let mut parts = line.splitn(4, '\t');
        let (Some(tag), Some(kind @ ("Control" | "Dialog")), Some(path), Some(note)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if tag == "EmptyControl50" {
            actual.push(line);
            continue;
        }
        let name = declaration(path);
        let widget = match (tag, note) {
            ("Supported", text) if text.starts_with("AST default only.") => {
                if proof["vacant"][&name] != kind {
                    return Err(invalid(format!("Missing default proof for {path}")));
                }
                Widget::Vacant
            }
            ("Supported", text) if text.starts_with("Empty handle. No reachable constructor.") => {
                let readers: Vec<String> = serde_json::from_value(proof["readers"][path].clone())?;
                Widget::Sentinel(readers.join(","))
            }
            ("DefaultOnly", _) => {
                let (owner_kind, wrapper): (String, String) =
                    serde_json::from_value(proof["dormant"][path].clone())?;
                if owner_kind != kind {
                    return Err(invalid(format!("Wrong dormant type for {path}")));
                }
                Widget::Dormant(wrapper)
            }
            _ => continue,
        };
        if inventory["hints"][&name] != kind {
            return Err(invalid(format!("Missing type evidence for {path}")));
        }
        actual.push(line);
        expected.extend(widget.report(path, kind));
    }
    expected.sort_unstable();
    actual.sort_unstable();
    let mut emitted: Vec<String> = serde_json::from_value(data["emptyUI"]["report"].clone())?;
    emitted.sort_unstable();
    let paths = expected
        .iter()
        .filter(|s| !s.starts_with("EmptyControl50\t"))
        .filter_map(|s| s.split('\t').nth(2))
        .collect::<BTreeSet<_>>();
    let transfers = data["emptyUI"]["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing empty UI steps"))?;
    let fields = transfers
        .iter()
        .filter_map(|v| v[0].as_str())
        .collect::<BTreeSet<_>>();
    if actual != expected
        || emitted != expected
        || paths != fields
        || fields.len() != transfers.len()
    {
        return Err(invalid("Empty control readers differ"));
    }
    Ok(())
}
