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
    let expected = count("dispatch")?
        + count("circles")?
        + count("local")?
        + count("observedUnions")?
        + count("eventBatches")?;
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

/// Index the actual key writes once per phase. A whole-map substring check
/// would accept an instruction moved from save to restore or left in a comment.
fn transfers(plan: &Value, reference: &str) -> io::Result<()> {
    use std::collections::{HashMap, HashSet};
    let names = [
        "UMS_AutoRefresh",
        "UMS_AutoSave",
        "UMS_AutoRestore",
        "UMS_AutoCheckFields",
    ];
    let rows = plan["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing trigger steps"))?;
    if rows.is_empty() {
        return Ok(());
    }
    let words = stream(reference)?;
    let mut phases = HashMap::new();
    let mut preflight = &words[..0];
    for (i, w) in words.iter().enumerate() {
        if !names.contains(w) || words.get(i + 1) != Some(&"(") {
            continue;
        }
        let Some(close) = words[i + 2..]
            .iter()
            .position(|v| *v == ")")
            .map(|n| i + n + 2)
        else {
            continue;
        };
        if words.get(close + 1) != Some(&"{") {
            continue;
        }
        let mut depth = 1usize;
        let mut sites: HashMap<&str, Vec<usize>> = HashMap::new();
        for j in close + 2..words.len() {
            match words[j] {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        if *w == names[3] {
                            preflight = &words[close + 2..j];
                        }
                        break;
                    }
                }
                "k" if words.get(j + 1) == Some(&"=") && j + 2 < words.len() => {
                    sites.entry(words[j + 2]).or_default().push(j)
                }
                _ => {}
            }
        }
        if depth != 0 || phases.insert(*w, sites).is_some() {
            return Err(invalid(format!("Duplicate or incomplete phase {w}")));
        }
    }
    if let Some(guards) = plan.get("callbackChecks") {
        for guard in serde_json::from_value::<Vec<String>>(guards.clone())? {
            let code = stream(&guard)?;
            if code.is_empty() || preflight.windows(code.len()).filter(|w| *w == code).count() != 1
            {
                return Err(invalid(format!(
                    "Missing or duplicate callback check {guard}"
                )));
            }
        }
    }
    let mut fields = HashSet::new();
    for row in rows {
        let field = row[0]
            .as_str()
            .ok_or_else(|| invalid("Invalid trigger path"))?;
        let steps = row[2]
            .as_array()
            .filter(|v| v.len() == 3)
            .ok_or_else(|| invalid(format!("Missing trigger phases for {field}")))?;
        if !fields.insert(field) {
            return Err(invalid(format!("Duplicate trigger {field}")));
        }
        for (phase, step) in names.iter().zip(steps) {
            let (key, body, checks): (String, String, Vec<String>) =
                serde_json::from_value(step.clone())?;
            if *phase == names[0] && plan["staticRefs"].get(field).is_some() {
                let key = stream(&key)?;
                if !body.is_empty()
                    || !checks.is_empty()
                    || key.len() < 3
                    || phases.get(phase).is_some_and(|p| p.contains_key(key[2]))
                {
                    return Err(invalid(format!(
                        "Unexpected refresh of callback alias {field}"
                    )));
                }
                continue;
            }
            let mut chunks = vec![(*phase, format!("{key}\n{body}"))];
            if !checks.is_empty() {
                chunks.push((names[3], checks.join("\n")));
            }
            for (name, code) in chunks {
                let target = stream(&code)?;
                if target.len() < 5 || target[..2] != ["k", "="] {
                    return Err(invalid(format!("Invalid trigger transfer {name} {field}")));
                }
                let sites = phases.get(name).and_then(|index| index.get(target[2]));
                let matches = sites
                    .into_iter()
                    .flatten()
                    .filter(|&&pos| words[pos..].starts_with(&target))
                    .count();
                if matches != 1 {
                    return Err(invalid(format!(
                        "Expected one trigger transfer {name} {field}, found {matches}"
                    )));
                }
            }
        }
    }
    Ok(())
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
    transfers(&data["areaAliases"], script.trim_start_matches('\u{feff}'))?;
    transfers(&data["triggerPlan"], script.trim_start_matches('\u{feff}'))?;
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
    #[test]
    fn transfer_check_rejects_cross_phase_moves_and_duplicates() {
        let step = serde_json::json!(["k=7;", "run(t);", []]);
        let plan = serde_json::json!({"steps":[["t",[],[step,step,step]]]});
        let script="void UMS_AutoRefresh(){k=7;run(t);} void UMS_AutoSave(){k=7;run(t);} void UMS_AutoRestore(){k=7;run(t);}";
        super::transfers(&plan, script).unwrap();
        let mut guarded = plan.clone();
        guarded["callbackChecks"] = serde_json::json!(["verify(t);"]);
        super::transfers(
            &guarded,
            &format!("{script} bool UMS_AutoCheckFields(){{verify(t);}}"),
        )
        .unwrap();
        assert!(
            super::transfers(&guarded, &format!("{script} bool other(){{verify(t);}}")).is_err()
        );
        for broken in [
            script.replacen("run(t);", "/* run(t); */", 1),
            script.replacen("k=7;", "k=7;run(t);k=7;", 1),
            script.replace("UMS_AutoRestore", "other"),
        ] {
            assert!(super::transfers(&plan, &broken).is_err());
        }
    }

    use super::*;
    #[test]
    fn replay_requires_the_complete_body_exactly_once() {
        let code = "bool Verify(){ return Ready(1) && Active(); }";
        let mut inventory = serde_json::json!({
            "circles":[], "local":[], "observedUnions":[], "eventBatches":[{}],
            "dispatch":[], "replay":{"helpers":[code]}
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
