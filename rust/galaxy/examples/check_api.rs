//! Independently check the shipped editor table against a public native catalog.
//! No external files are needed to build or run UMS itself.
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn compare(input: &Value, catalog: &Value) -> Result<Value, String> {
    let build = input["build"].as_u64().ok_or("Missing build")?;
    let types = input["types"].as_object().ok_or("Missing type codes")?;
    let natives = input["natives"].as_array().ok_or("Missing natives")?;
    if natives.is_empty() || input["count"].as_u64() != Some(natives.len() as u64) {
        return Err("Invalid registration count".into());
    }
    let table = catalog.as_object().ok_or("Invalid editor table")?;
    let mut missing: BTreeSet<_> = table
        .iter()
        .filter(|(_, r)| r.get("editor97563").is_some())
        .map(|(k, _)| k.as_str())
        .collect();
    let mut seen = BTreeSet::new();
    let mut mismatches = Vec::new();
    let mut sdk_conflicts = Vec::new();
    let mut sdk_missing = Vec::new();
    for (index, row) in natives.iter().enumerate() {
        let name = row["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("Missing name")?;
        if !seen.insert(name) || row["index"].as_u64() != Some(index as u64) {
            return Err(format!(
                "Duplicate or out-of-order registration {index} ({name})"
            ));
        }
        let params = row["params"].as_array().ok_or("Missing params")?;
        let codes = row["signature"].as_str().ok_or("Missing signature")?;
        let signature: Vec<_> = codes
            .chars()
            .map(|code| {
                types
                    .get(&code.to_string())
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("Unknown type code {code} at {name}"))
            })
            .collect::<Result<_, _>>()?;
        if signature.len() != 1 + params.len()
            || row["return"] != signature[0]
            || params != &signature[1..]
        {
            return Err(format!("Inconsistent type codes at {name}"));
        }
        let signature = json!(signature);
        missing.remove(name);
        let reference = &catalog[name];
        if reference["editor97563"] != signature {
            mismatches
                .push(json!({"name":name,"external":signature,"editor":reference["editor97563"]}));
        }
        if reference["sdk"].is_null() {
            sdk_missing.push(name);
        } else if reference["sdk"] != signature {
            sdk_conflicts.push(name);
        }
    }
    Ok(
        json!({"build":build,"registrations":natives.len(),"editor_matches":natives.len()-mismatches.len(),
        "editor_differences":mismatches,"missing_from_client":missing,"sdk_differences":sdk_conflicts,"missing_from_sdk":sdk_missing}),
    )
}

// Reader proofs use name, arity and slot. The SDK and editor tables may
// agree with each other while a hand-maintained slot in the compiler drifts.
fn validate_region_slots<'a>(
    catalog: &Value,
    signatures: impl IntoIterator<Item = &'a str>,
) -> Result<usize, String> {
    let mut seen = BTreeSet::new();
    for signature in signatures {
        let fields: Vec<_> = signature.split('/').collect();
        let [name, arity, slot] = fields.as_slice() else {
            return Err(format!("Malformed reader {signature}"));
        };
        let count = arity
            .parse::<usize>()
            .map_err(|_| format!("Invalid arity {signature}"))?;
        let i = slot
            .parse::<usize>()
            .map_err(|_| format!("Invalid argument {signature}"))?;
        if i >= count || !seen.insert(signature) {
            return Err(format!("Invalid or repeated reader {signature}"));
        }
        for source in ["editor97563", "sdk"] {
            let args = catalog[*name][source]
                .as_array()
                .and_then(|row| row.get(1..))
                .ok_or_else(|| format!("Missing {source} declaration for {name}"))?;
            if args.len() != count || args[i] != "region" {
                return Err(format!(
                    "Incorrect region parameter in {source} for {signature}"
                ));
            }
        }
    }
    Ok(seen.len())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Expected path to galaxy-natives JSON")?;
    let input = serde_json::from_slice(&std::fs::read(path)?)?;
    let catalog = serde_json::from_str(include_str!(
        "../../../src/ums_scenario/catalog/signatures.json"
    ))?;
    use ums_galaxy::inventory::readers::{DIRECT, GEOMETRY};
    let mut result = compare(&input, &catalog)?;
    let checked = validate_region_slots(&catalog, DIRECT.into_iter().chain(GEOMETRY))?;
    result["verified_region_parameters"] = json!(checked);
    println!("{}", serde_json::to_string_pretty(&result)?);
    if result["editor_differences"] != json!([]) || result["missing_from_client"] != json!([]) {
        return Err(
            "Editor and client disagree. Review differences before updating the catalog.".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reader_slots_must_match_arity_and_argument_type() {
        let catalog = json!({"Example":{"editor97563":["bool","point","region"],"sdk":["bool","point","region"]}});
        assert_eq!(validate_region_slots(&catalog, ["Example/2/1"]), Ok(1));
        for key in ["Example/2/0", "Example/3/1", "Example/2/2", "Other/2/1"] {
            assert!(validate_region_slots(&catalog, [key]).is_err())
        }
        assert!(validate_region_slots(&catalog, ["Example/2/1", "Example/2/1"]).is_err());
    }
    fn inputs() -> (Value, Value) {
        (
            json!({"build":42,"count":1,"types":{"?":"bool","U":"unit"},"natives":[
        {"index":0,"name":"F","signature":"?U","return":"bool","params":["unit"]}]}),
            json!({"F":{"editor97563":["bool","unit"],"sdk":["void","unit"]}}),
        )
    }
    #[test]
    fn sdk_conflicts_are_distinct_from_client_disagreements() {
        let (input, mut table) = inputs();
        let check = compare(&input, &table).unwrap();
        assert_eq!(check["editor_matches"], 1);
        assert_eq!(check["sdk_differences"], json!(["F"]));
        table["F"]["editor97563"] = json!(["bool"]);
        table["G"] = json!({"editor97563":["void"]});
        let check = compare(&input, &table).unwrap();
        assert_eq!(check["editor_matches"], 0);
        assert_eq!(check["missing_from_client"], json!(["G"]));
    }
    #[test]
    fn reject_bad_counts_codes_and_duplicate_names() {
        let (mut input, table) = inputs();
        for code in ["", "?", "?X", "U?"] {
            input["natives"][0]["signature"] = json!(code);
            assert!(compare(&input, &table).is_err());
        }
        let (mut input, _) = inputs();
        input["count"] = json!(2);
        assert!(compare(&input, &table).is_err());
        let mut row = input["natives"][0].clone();
        row["index"] = json!(1);
        input["natives"].as_array_mut().unwrap().push(row);
        assert!(compare(&input, &table).is_err());
    }
}
