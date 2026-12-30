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
    if let Some(properties) = plan.get("properties") {
        actual.extend(serde_json::from_value::<Vec<String>>(
            properties["report"].clone(),
        )?);
    }
    if let Some(constructed) = plan.get("constructed") {
        actual.extend(serde_json::from_value::<Vec<String>>(
            constructed["report"].clone(),
        )?);
    }
    // The Rust-only delayed worker proof emits a roster receipt. Its
    // concrete operations are independently checked in verify_handlers.
    for record in report
        .lines()
        .filter_map(|s| s.strip_prefix("PlayerRows54\t"))
    {
        let parts = record.split('\t').collect::<Vec<_>>();
        let ["Dialog", owner, _, _, _, _, list, updates] = parts.as_slice() else {
            return Err(invalid("Malformed row family"));
        };
        let count = list.split(',').count();
        actual.push(format!("WindowSlots50\tDialog\t{owner}\t-"));
        actual.push(format!("WindowRoot49\tDialog\t{owner}\t{count}"));
        if updates.len() != count {
            return Err(invalid("Missing player column writes"));
        }
        for (child, flag) in list.split(',').zip(updates.bytes()) {
            let writes = match flag {
                b'1' => "libNtve_gf_SetDialogItemText",
                b'0' => "-",
                _ => return Err(invalid("Invalid player column writes")),
            };
            actual.extend([
                format!("GraphControl49\tControl\t{child}\t{owner}\tLabel\tlibNtve_gf_CreateDialogItemLabel\t{writes}\t-"),
                format!("WindowEdge49\tControl\t{child}\t{owner}\t{owner}"),
                format!("LiveOwnerCheck\tControl\t{child}\t{owner}"),
                format!("LiveControl48\tControl\t{child}\t{owner}\tc_triggerControlTypeLabel"),
            ]);
        }
    }
    for row in report
        .lines()
        .filter_map(|s| s.strip_prefix("IndexedOwner55\tControl\t"))
    {
        let [child, selector, _] = row.split('\t').collect::<Vec<_>>()[..] else {
            return Err(invalid("Malformed owner routes"));
        };
        actual.push(format!("LiveOwnerCheck\tControl\t{child}\t{selector}(i0)"));
    }
    let mut atomic = std::collections::HashSet::new();
    if let Some(startup) = plan.get("startup") {
        actual.extend(serde_json::from_value::<Vec<String>>(
            startup["report"].clone(),
        )?);
        for row in report
            .lines()
            .filter_map(|s| s.strip_prefix("AtomicWindow50\tDialog\t"))
        {
            atomic.insert(row.split('\t').next().unwrap());
        }
    }
    // Local click listeners can also be emitted by the constructor path.
    // Use the reference ownership graph to partition those shared categories.
    let fields = |tag: &str| {
        report
            .lines()
            .filter_map(|line| {
                let mut cols = line.split('\t');
                (cols.next()? == tag).then(|| cols.nth(1)).flatten()
            })
            .collect::<std::collections::HashSet<_>>()
    };
    let live = fields("LiveControl48");
    let edges = fields("WindowEdge49");
    let mut reference = report
        .lines()
        .filter(|line| {
            let mut cols = line.split('\t');
            match cols.next() {
                Some("DialogLifetime") => return cols.nth(1).is_some_and(|p| atomic.contains(p)),
                Some("LocalClick49") => return cols.nth(1).is_some_and(|p| live.contains(p)),
                Some("StockSample49") => return cols.nth(1).is_some_and(|p| edges.contains(p)),
                Some("SelectionUse50") => return cols.nth(2).is_some_and(|p| edges.contains(p)),
                _ => {}
            }
            matches!(
                line.split('\t').next(),
                Some(
                    "LiveOwnerCheck"
                        | "FixedBuilder50"
                        | "FixedProjection50"
                        | "FixedBounded50"
                        | "FixedHide50"
                        | "FixedWindow49"
                        | "FixedCell49"
                        | "AtomicWindow50"
                        | "OnceWindow50"
                        | "WindowSlots50"
                        | "Decoration49"
                        | "CursorOwner49"
                        | "ClickRoute48"
                        | "IndexedClick49"
                        | "ReverseClick49"
                        | "ExcludedClick49"
                        | "PredicateClick49"
                        | "ProjectedPointer49"
                        | "ClickSelection48"
                        | "ProjectedChecked49"
                        | "GraphAnchor49"
                        | "GraphControl49"
                        | "GraphGap49"
                        | "PanelAnchor49"
                        | "NamedAnchor49"
                        | "FixedMeter50"
                        | "LayoutGroup50"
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
