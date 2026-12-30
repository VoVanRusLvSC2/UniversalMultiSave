//! Compare the actual native observer inventory with independent packaging
//! evidence. Grid order matters because it determines the sparse bank keys.
use super::{invalid, io, Value};
use ums_galaxy::vision::codec::{self, Entry, Recipes, Rule};

pub(super) fn verify(data: &Value, report: &str) -> io::Result<()> {
    let owner = &data["regionOwnership"];
    let vision = &owner["vision"];
    let entries: Vec<Entry> = serde_json::from_value(vision["entries"].clone())?;
    let mut recipes = Recipes::new();
    for (path, value) in vision["rules"]
        .as_object()
        .ok_or_else(|| invalid("Missing vision rules"))?
    {
        let rule = match value.as_str() {
            Some("empty") => Rule::Empty,
            Some("entire") => Rule::Entire,
            Some("dynamic") => Rule::Dynamic,
            Some("owned") => Rule::Owned,
            None if value.get("adopted").is_some() => {
                let (recipe, id) = serde_json::from_value(value["adopted"].clone())?;
                Rule::Adopted { recipe, id }
            }
            None if value.get("placed").is_some() => {
                let rule = Rule::from_codes(serde_json::from_value(value["placed"].clone())?)
                    .map_err(invalid)?;
                if !matches!(rule, Rule::Placed(_)) {
                    return Err(invalid("Invalid placed vision source"));
                }
                rule
            }
            _ => return Err(invalid(format!("Invalid vision recipe for {path}"))),
        };
        recipes.insert(path.clone(), rule);
    }
    let notes = codec::describe(&entries, &recipes);
    let flags = |s: &str| {
        [
            "VisionGrid50",
            "VisionEmpty50",
            "VisionOwned50",
            "VisionEntire50",
            "VisionRetired50",
            "VisionProvider50",
        ]
        .contains(&s.split('\t').next().unwrap_or_default())
    };
    if !notes
        .iter()
        .map(String::as_str)
        .filter(|s| flags(s))
        .eq(report.lines().filter(|s| flags(s)))
    {
        return Err(invalid("Vision grid order, scope or owner differs"));
    }
    let capture: Vec<String> = serde_json::from_value(vision["capture"].clone())?;
    let restore: Vec<String> = serde_json::from_value(vision["restore"].clone())?;
    for (tag, save, load) in [
        (
            "VisionPreflight50",
            "UMSR47_SaveVision();",
            Some("UMSR47_LoadVision();"),
        ),
        ("VisionDuration50", "UMSR50_SaveDurations();", None),
        (
            "VisionTable",
            "UMSR47_SaveTableSight();",
            Some("UMSR47_LoadTableSight();"),
        ),
    ] {
        let expected = report
            .lines()
            .filter(|s| s.split_once('\t').is_some_and(|p| p.0 == tag))
            .count();
        if expected > 1
            || capture.iter().filter(|s| s.as_str() == save).count() != expected
            || load.is_some_and(|call| {
                restore.iter().filter(|s| s.as_str() == call).count() != expected
            })
        {
            return Err(invalid(format!("Missing or duplicate {tag} lifecycle")));
        }
    }
    let sites: usize = serde_json::from_value(owner["cameraSites"].clone())?;
    let rows = report
        .lines()
        .filter_map(|s| s.strip_prefix("CameraBounds49\t"))
        .map(|s| s.split('\t').next().unwrap_or_default())
        .collect::<Vec<_>>();
    if rows.len() != usize::from(sites > 0)
        || rows
            .first()
            .is_some_and(|s| s.parse::<usize>() != Ok(sites))
    {
        return Err(invalid("Camera site inventory differs"));
    }
    let mut hits = 0;
    for part in [&data["source"], &data["runtime"]].into_iter().chain(
        data["includes"]
            .as_array()
            .ok_or_else(|| invalid("Missing camera components"))?
            .iter()
            .map(|r| &r[1]),
    ) {
        let code = part
            .as_str()
            .ok_or_else(|| invalid("Invalid camera component"))?;
        if code.contains("UMS49_CameraSetBounds") {
            for token in ums_galaxy::tokens(code) {
                if token
                    .map_err(|e| invalid(format!("Invalid camera token at {}", e.0)))?
                    .text
                    == "UMS49_CameraSetBounds"
                {
                    hits += 1;
                }
            }
        }
    }
    // The native handler module has one observer declaration. The replay
    // call is inserted later by the adapter.
    if hits
        != sites
            .checked_add(usize::from(sites > 0))
            .ok_or_else(|| invalid("Invalid camera site count"))?
    {
        return Err(invalid("Camera observer count differs"));
    }
    Ok(())
}

#[test]
fn rejects_stale_observers_and_missing_restore() {
    let mut data = serde_json::json!({"regionOwnership":{"cameraSites":1,"vision":{"rules":{},"entries":[],"capture":["UMSR47_SaveVision();"],"restore":["UMSR47_LoadVision();"]}},"source":"void UMS49_CameraSetBounds(){}","runtime":"UMS49_CameraSetBounds();","includes":[]});
    let report = "CameraBounds49\t1\tobserved\nVisionPreflight50\trevealer";
    verify(&data, report).unwrap();
    data["runtime"] = Value::from("// UMS49_CameraSetBounds();");
    assert!(verify(&data, report).is_err());
    data["runtime"] = Value::from("UMS49_CameraSetBounds();");
    data["regionOwnership"]["vision"]["restore"] = serde_json::json!([]);
    assert!(verify(&data, report).is_err());
}
