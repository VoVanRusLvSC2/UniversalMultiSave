//! Compare a native handler artifact with the dispatch table delivered in
//! an independently packed map. No map names or installed client required.
use serde_json::Value;
use std::{env, fs, io, path::PathBuf};
use ums_galaxy::frames::parking;
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn stream(code: &str) -> io::Result<Vec<&str>> {
    ums_galaxy::tokens(code)
        .map(|t| {
            t.map(|t| t.text)
                .map_err(|e| invalid(format!("Invalid Galaxy at {}", e.0)))
        })
        .collect()
}

/// Compare full helper bodies. Whitespace and comments can change when a
/// script is packed, but branch order, literals and call targets must agree.
fn check_replay(regions: &Value, reference: &str) -> io::Result<usize> {
    let count = |key: &str| {
        regions[key]
            .as_array()
            .map(Vec::len)
            .ok_or_else(|| invalid(format!("Missing region inventory {key}")))
    };
    let expected =
        count("circles")? + count("local")? + count("observedUnions")? + count("eventBatches")?;
    let helpers = regions["replay"]["helpers"]
        .as_array()
        .ok_or_else(|| invalid("Missing region replay plan"))?;
    if helpers.len() != expected {
        return Err(invalid(format!(
            "Expected {expected} region helpers, found {}",
            helpers.len()
        )));
    }
    if expected == 0 {
        return Ok(0);
    }
    let actual = stream(reference)?;
    for (index, helper) in helpers.iter().enumerate() {
        let body = stream(
            helper
                .as_str()
                .ok_or_else(|| invalid("Malformed region helper"))?,
        )?;
        if body.is_empty()
            || actual
                .windows(body.len())
                .filter(|w| *w == body.as_slice())
                .count()
                != 1
        {
            return Err(invalid(format!(
                "Missing, changed or duplicated region helper {} ({:?})",
                index + 1,
                &body[..body.len().min(4)]
            )));
        }
    }
    Ok(expected)
}

fn main() -> io::Result<()> {
    let [artifact, reference, adapter]: [PathBuf; 3] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| invalid("Expected handlers.json packed.SC2Map adapter.exe"))?;
    let data: Value = serde_json::from_slice(&fs::read(artifact)?)?;
    if data["stage"] != "expanded-handlers" {
        return Err(invalid("Expected an Expanded handler artifact"));
    }
    let actual = parking::inventory(
        data["runtime"]
            .as_str()
            .ok_or_else(|| invalid("Missing runtime"))?,
    )
    .map_err(invalid)?;
    let workers: Vec<(u32, String, usize)> = serde_json::from_value(data["workers"].clone())?;
    let mut ids = std::collections::BTreeSet::new();
    if actual.owners.len() != workers.len()
        || data["waitSites"] != actual.sites
        || workers
            .iter()
            .any(|(id, _, n)| !ids.insert(*id) || actual.owners.get(id).map(|p| p.1) != Some(*n))
    {
        return Err(invalid(
            "Worker inventory does not match the emitted module",
        ));
    }
    let stage = tempfile::tempdir()?;
    let folder = stage.path().join("reference.SC2Map");
    ums_map::archive::stage(&reference, &folder, &adapter)?;
    let script = fs::read_to_string(folder.join("MapScript.galaxy"))?;
    let expected = parking::inventory(script.trim_start_matches('\u{feff}')).map_err(invalid)?;
    for key in actual
        .region_codecs
        .keys()
        .chain(expected.region_codecs.keys())
    {
        if actual.region_codecs.get(key) != expected.region_codecs.get(key) {
            return Err(invalid(format!("Wait region codec differs in {key}")));
        }
    }
    if actual != expected {
        for owner in actual.owners.keys().chain(expected.owners.keys()) {
            if actual.owners.get(owner) != expected.owners.get(owner) {
                return Err(invalid(format!(
                    "Dispatch mismatch at {owner}. Expected {:?}, found {:?}",
                    expected.owners.get(owner),
                    actual.owners.get(owner)
                )));
            }
        }
        return Err(invalid("Wait sites differ"));
    }
    let replay = check_replay(
        &data["regionOwnership"],
        script.trim_start_matches('\u{feff}'),
    )?;
    println!(
        "{} workers, {} verified wait sites, {} region functions, {replay} replay helpers",
        workers.len(),
        actual.sites,
        actual.region_codecs.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_requires_the_complete_body_exactly_once() {
        let code = "bool Verify(){ return Ready(1) && Active(); }";
        let mut inventory = serde_json::json!({
            "circles":[], "local":[], "observedUnions":[], "eventBatches":[{}],
            "replay":{"helpers":[code]}
        });
        assert_eq!(
            check_replay(
                &inventory,
                "bool Verify() { /* test */ return Ready(1)&&Active(); }"
            )
            .unwrap(),
            1
        );
        for bad in [
            String::new(),
            code.repeat(2),
            code.replace("1", "2"),
            code.replace("Ready(1) && Active()", "Active() && Ready(1)"),
        ] {
            assert!(check_replay(&inventory, &bad).is_err());
        }
        inventory["replay"]["helpers"] = serde_json::json!([]);
        assert!(check_replay(&inventory, code).is_err());
    }
}
