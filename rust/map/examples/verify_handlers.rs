//! Compare a native handler artifact with the dispatch table delivered in
//! an independently packed map. No map names or installed client required.
use serde_json::Value;
use std::{env, fs, io, path::PathBuf};
use ums_galaxy::frames::parking;
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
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
    println!(
        "{} workers, {} verified wait sites, {} region functions",
        workers.len(),
        actual.sites,
        actual.region_codecs.len()
    );
    Ok(())
}
