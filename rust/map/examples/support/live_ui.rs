//! Verify child and parent as a pair. A parent path may project different
//! axes than its child. Check writer kinds independently of membership.
use super::{invalid, io, Value};

pub(super) fn verify(plan: &Value, report: &str) -> io::Result<()> {
    let mut actual: Vec<String> = serde_json::from_value(plan["report"].clone())?;
    if let Some(selected) = plan.get("selected") {
        actual.extend(serde_json::from_value::<Vec<String>>(
            selected["report"].clone(),
        )?);
    }
    for row in plan["links"]
        .as_array()
        .ok_or_else(|| invalid("Missing owner bindings"))?
    {
        let child = row[0]
            .as_str()
            .ok_or_else(|| invalid("Invalid child path"))?;
        let parent = row[1]
            .as_str()
            .ok_or_else(|| invalid("Invalid parent path"))?;
        actual.push(format!("LiveOwnerCheck\tControl\t{child}\t{parent}"));
        if let Some(kind) = row[3].as_str() {
            actual.push(format!("LiveControl48\tControl\t{child}\t{parent}\t{kind}"));
        }
    }
    let mut reference = report
        .lines()
        .filter(|line| {
            matches!(
                line.split('\t').next(),
                Some(
                    "LiveOwnerCheck"
                        | "LiveControl48"
                        | "StartupWindow48"
                        | "CheckedRoute49"
                        | "StockForm49"
                        | "RetainedLabel50"
                        | "CursorGuard49"
                        | "CursorDependency49"
                        | "CursorStartup49"
                        | "CursorImports50"
                        | "DialogRoots49"
                        | "Displaced48"
                        | "BranchOwner49"
                        | "ProjectedChild48"
                        | "ProjectedSlots49"
                        | "CellRange48"
                        | "SplitChild48"
                        | "WindowRoot49"
                        | "WindowEdge49"
                        | "SelectionBinding48"
                        | "DialogSelection50"
                        | "PageUses50"
                        | "SelectionReadback50"
                )
            )
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    reference.sort_unstable();
    actual.sort_unstable();
    if reference != actual {
        let n = reference
            .iter()
            .zip(&actual)
            .take_while(|(l, r)| l == r)
            .count();
        return Err(invalid(format!(
            "Live UI evidence mismatch at {n} ({} vs {}): native {:?}, reference {:?}",
            actual.len(),
            reference.len(),
            actual.get(n),
            reference.get(n)
        )));
    }
    println!("{} matched live UI rows", actual.len());
    Ok(())
}

#[test]
fn replacing_a_parent_or_losing_a_type_is_detected() {
    let plan = serde_json::json!({"report":[],"links":[["button[i0]","dialog[i0]",[],"button"]]});
    let report="LiveOwnerCheck\tControl\tbutton[i0]\tdialog[i0]\nLiveControl48\tControl\tbutton[i0]\tdialog[i0]\tbutton";
    verify(&plan, report).unwrap();
    assert!(verify(&plan, &report.replace("dialog[i0]", "dialog[0]")).is_err());
    assert!(verify(&plan, report.lines().next().unwrap()).is_err());
}
