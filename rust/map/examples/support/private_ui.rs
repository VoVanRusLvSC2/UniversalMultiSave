//! Compare complete constructor ownership and replay metadata. Missing a
//! sibling or moving a loop bound must fail even when all paths still match.
use super::invalid;
use serde_json::Value;
use std::{collections::BTreeMap, io};
use ums_galaxy::inventory::widget_sites::builders::Loop;

fn compare(mut native: Vec<String>, report: &str) -> io::Result<()> {
    let paths: std::collections::HashSet<_> = report
        .lines()
        .filter_map(|s| s.strip_prefix("IndexedWidget48\t")?.split('\t').next())
        .collect();
    let mut expected: Vec<_> = report
        .lines()
        .filter(|row| {
            let mut columns = row.split('\t');
            let category = columns.next().unwrap_or_default();
            if matches!(
                category,
                "WidgetFactory"
                    | "WidgetPreflight"
                    | "WidgetFadeHold"
                    | "OwnedPosition"
                    | "RegisteredPointer49"
                    | "RegisteredWindow49"
                    | "RegisteredControl49"
                    | "RegisteredSample50"
                    | "IndexedImageCheck49"
                    | "RegisteredChecked49"
                    | "RegisteredClick49"
                    | "RegisteredSelection50"
                    | "ListLayout50"
                    | "ListWriters50"
                    | "RegisteredRows50"
            ) {
                return columns.nth(1).is_some_and(|p| paths.contains(p));
            }
            matches!(
                row.split('\t').next(),
                Some(
                    "IndexedWidget48"
                        | "AnonymousWidget48"
                        | "BorrowedControl48"
                        | "BorrowedReplay49"
                        | "ScalarWidgetFactory"
                        | "RelativeWindow48"
                        | "DelayedFactory48"
                        | "LoopRepair50"
                        | "LayerRow50"
                        | "LoopPayload50"
                )
            )
        })
        .map(str::to_owned)
        .collect();
    native.sort_unstable();
    expected.sort_unstable();
    if native != expected {
        let i = native
            .iter()
            .zip(&expected)
            .take_while(|(a, b)| a == b)
            .count();
        return Err(invalid(format!(
            "Private UI evidence differs at row {i} ({} vs {}): native {:?}, reference {:?}",
            native.len(),
            expected.len(),
            native.get(i),
            expected.get(i)
        )));
    }
    println!("{} matched private UI rows", native.len());
    Ok(())
}
pub(super) fn verify(data: &Value, report: &str) -> io::Result<()> {
    let raw = &data["privateFactories"];
    let mut native: Vec<String> = serde_json::from_value(raw["notes"].clone())?;
    let links: BTreeMap<String, String> = serde_json::from_value(raw["links"].clone())?;
    let payloads: BTreeMap<String, String> = serde_json::from_value(raw["payloads"].clone())?;
    let repairs: Vec<Loop> = serde_json::from_value(raw["repairs"].clone())?;
    let delayed: Vec<(String, String)> = serde_json::from_value(raw["delayed"].clone())?;
    let layers: Vec<String> = serde_json::from_value(raw["layers"][0].clone())?;
    native.extend(layers);
    let array_path = |mut key: String| {
        for i in 0..key.matches("[]").count() {
            key = key.replacen("[]", &format!("[i{i}]"), 1);
        }
        key
    };
    let indexed = &data["fieldInventory"]["dialogBuilders"]["indexed"];
    if !indexed.is_null() {
        native.extend(serde_json::from_value::<Vec<String>>(
            indexed["report"].clone(),
        )?);
    }
    let borrowed: Vec<String> = serde_json::from_value(raw["borrowed"].clone())?;
    for field in borrowed {
        let path = array_path(field);
        let key = ums_galaxy::keys::binding_key(&path, "Control");
        native.push(format!("BorrowedControl48\t{path}\t{key}"));
    }
    if raw["deferred"].as_array().is_some_and(|v| !v.is_empty()) {
        return Err(invalid(format!(
            "Unresolved private UI owners: {}",
            raw["deferred"]
        )));
    }
    for (name, owner) in links {
        native.push(format!("RelativeWindow48\tDialog\t{name}\t{owner}"));
    }
    for (name, marker) in payloads {
        native.push(format!("LoopPayload50\tControl\t{name}\t{marker}"));
    }
    for (name, owner, low, high, _) in repairs {
        native.push(format!(
            "LoopRepair50\tControl\t{}\t{owner}\t{low}\t{high}",
            name.replace("[]", "[i0]")
        ));
    }
    for (name, owner) in delayed {
        native.push(format!("DelayedFactory48\tControl\t{name}\t{owner}"));
    }
    for variant in data["privatePanels"]["variants"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let owner = variant[0]
            .as_str()
            .ok_or_else(|| invalid("Invalid variant owner"))?;
        let children: Vec<String> = serde_json::from_value(variant[3].clone())?;
        for name in children {
            native.push(format!("DelayedFactory48\tControl\t{name}\t{owner}"));
        }
    }
    compare(native, report)
}

#[test]
fn rejects_missing_repeated_or_moved_layers() {
    let row = "LayerRow50\tControl\titems[i0]\tpanel\t1\t5\t0:-";
    assert!(compare(vec![row.into()], row).is_ok());
    assert!(compare(vec![], row).is_err());
    assert!(compare(vec![row.into(), row.into()], row).is_err());
    assert!(compare(vec![row.replace("0:-", "1:-")], row).is_err());
}
