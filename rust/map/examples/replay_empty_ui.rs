//! Offline emitter regression tool. Reuse an immutable handler inventory
//! when only storage rules change. A replay is never a fresh map compilation.
use serde_json::Value;
use std::{env, fs, io, path::PathBuf};
use ums_galaxy::inventory::policy::{Declarations, Field, Widgets};

fn replay(data: &Value) -> io::Result<Value> {
    if data["stage"] != "expanded-handlers" {
        return Err(io::Error::other("Expected an original handler inventory"));
    }
    let proof = &data["fieldInventory"]["sentinels"];
    let external = match data["emptyUI"].get("external") {
        Some(value) => serde_json::from_value(value.clone())?,
        None if data["libraryState"].as_array().is_some_and(Vec::is_empty) => Default::default(),
        None => {
            return Err(io::Error::other(
                "Recompile to obtain library widget ownership",
            ))
        }
    };
    let widgets = Widgets {
        external,
        sentinel: serde_json::from_value(proof["readers"].clone())?,
        dormant: serde_json::from_value(proof["dormant"].clone())?,
        vacant: serde_json::from_value(proof["vacant"].clone())?,
        ..Default::default()
    };
    let mut decl = Declarations {
        expanded: true,
        unused: serde_json::from_value(data["fieldInventory"]["unusedMembers"].clone())?,
        stock: serde_json::from_value(data["fieldInventory"]["stock"].clone())?,
        pins: serde_json::from_value(data["editorStorage"]["pins"].clone())?,
        hints: serde_json::from_value(data["fieldInventory"]["hints"].clone())?,
        ..Default::default()
    };
    let mut fields = vec![];
    for section in ["editorStorage", "scriptStorage"] {
        let rows: Vec<ums_galaxy::storage::Field> =
            serde_json::from_value(data[section]["fields"].clone())?;
        for (path, kind, axes) in rows {
            if section == "scriptStorage" {
                decl.exports.insert(path.clone());
            }
            fields.push(Field { path, kind, axes });
        }
    }
    ums_map::coverage::handlers::empty_ui::project(&fields, &decl, &widgets)
        .map_err(io::Error::other)
}

#[path = "support/sentinels.rs"]
mod empty;
#[path = "support/phases.rs"]
mod phases;
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn main() -> io::Result<()> {
    let [input, report, reference, adapter]: [PathBuf; 4] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| invalid("Expected handlers.json report.tsv packed.SC2Map adapter.exe"))?;
    let mut data: Value = serde_json::from_slice(&fs::read(input)?)?;
    data["emptyUI"] = replay(&data)?;
    empty::sentinels(&data, &fs::read_to_string(report)?)?;
    let rows = data["emptyUI"]["steps"]
        .as_array()
        .ok_or_else(|| invalid("Missing UI steps"))?;
    if !rows.is_empty() {
        let stage = tempfile::tempdir()?;
        let folder = stage.path().join("reference.SC2Map");
        ums_map::archive::stage(&reference, &folder, &adapter)?;
        let script = fs::read_to_string(folder.join("MapScript.galaxy"))?;
        phases::verify_phases(&[], &[rows], None, script.trim_start_matches('\u{feff}'))?;
    }
    println!(
        "{} empty UI fields checked from cached evidence",
        rows.len()
    );
    Ok(())
}
