//! Use the same verified StormLib adapter as the packer. Preflight entry names
//! before extraction and reconcile the output against the inventory afterwards.
use crate::components::{index, invalid, key, relative};
use crate::pack::adapter_command;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

type Inventory = BTreeMap<String, u64>;

fn inventory(data: &[u8]) -> io::Result<Inventory> {
    let doc: Value =
        serde_json::from_slice(data).map_err(|_| invalid("Invalid archive response"))?;
    if doc["protocol"] != "sc2-mcp-storm-v1" {
        return Err(invalid("Unsupported archive protocol"));
    }
    let entries = doc["entries"]
        .as_array()
        .ok_or_else(|| invalid("Invalid archive inventory"))?;
    let mut seen_list = false;
    let mut files = Inventory::new();
    for entry in entries {
        let name = entry["name"]
            .as_str()
            .ok_or_else(|| invalid("Missing component name"))?;
        let normalized = name.replace('\\', "/");
        let id = key(&normalized)?;
        let local = entry["localPath"]
            .as_str()
            .ok_or_else(|| invalid("Missing component path"))?;
        if key(local)? != id || entry["locale"] != 0 {
            return Err(invalid(
                "Ambiguous localized component. Export SC2Components in the editor.",
            ));
        }
        let internal = entry["internal"]
            .as_bool()
            .ok_or_else(|| invalid("Missing component flags"))?;
        if internal {
            match id.as_str() {
                "(listfile)" => seen_list = true,
                "(attributes)" | "(signature)" => (),
                _ => return Err(invalid("Unexpected internal MPQ member")),
            }
            continue;
        }
        let flags = entry["flags"]
            .as_u64()
            .ok_or_else(|| invalid("Missing component flags"))?;
        if flags & 0x10000 != 0 {
            return Err(invalid("Choose an editable, unencrypted archive."));
        }
        let size = entry["size"]
            .as_u64()
            .ok_or_else(|| invalid("Invalid component size"))?;
        if files.insert(id, size).is_some() {
            return Err(invalid("Duplicate archive component"));
        }
    }
    if !seen_list || files.is_empty() || files.len() > 50000 {
        return Err(invalid(
            "Export SC2Components in the editor to keep every file.",
        ));
    }
    Ok(files)
}

fn run(adapter: &Path, source: &Path, out: Option<&Path>) -> io::Result<Inventory> {
    let mut command = adapter_command(adapter)?;
    if let Some(target) = out {
        command.arg("extract").arg(source).arg(target);
    } else {
        command.arg("inspect").arg(source);
    }
    let result = command.output()?;
    if !result.status.success() {
        return Err(invalid(
            "Cannot read this archive. Export SC2Components in the editor.",
        ));
    }
    inventory(&result.stdout)
}

pub fn has_runtime(source: &Path, adapter: &Path) -> bool {
    let layout = "Base.SC2Data/UI/Layout/UMS.SC2Layout";
    if source.is_dir() {
        return source.join(layout).is_file();
    }
    if !source.is_file() || !is_map(source) {
        return false;
    }
    run(adapter, source, None)
        .is_ok_and(|entries| entries.contains_key(&layout.to_ascii_lowercase()))
}

fn is_map(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("SC2Map"))
}

pub fn copy_tree(source: &Path, folder: &Path) -> io::Result<()> {
    let files = index(source)?;
    fs::create_dir(folder)?;
    for original in files.values() {
        let dest = folder.join(relative(source, original)?);
        fs::create_dir_all(
            dest.parent()
                .ok_or_else(|| invalid("Invalid component name"))?,
        )?;
        // Staging must remain writable even for read-only component exports.
        let mut input = fs::File::open(original)?;
        let mut output = fs::File::create_new(dest)?;
        io::copy(&mut input, &mut output)?;
    }
    Ok(())
}

pub fn stage(source: &Path, folder: &Path, adapter: &Path) -> io::Result<()> {
    if source.is_dir() {
        return copy_tree(source, folder);
    }
    if !is_map(source) {
        return Err(invalid(
            "Choose an editable .SC2Map or ComponentList.SC2Components.",
        ));
    }
    let before = run(adapter, source, None)?;
    fs::create_dir(folder)?;
    let extracted = run(adapter, source, Some(folder))?;
    let actual = index(folder)?;
    if extracted != before || before.keys().ne(actual.keys()) {
        return Err(invalid(
            "Archive component inventory changed during extraction.",
        ));
    }
    for (name, file) in actual {
        if file.metadata()?.len() != before[&name] {
            return Err(invalid(format!("Incomplete component {name}")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn preflight() {
        let one =
            json!({"name":"A\\B","localPath":"A/B","locale":0,"flags":0,"size":4,"internal":false});
        let list = json!({"name":"(listfile)","localPath":"(listfile)","locale":0,"internal":true});
        let read = |rows: Vec<Value>| {
            inventory(
                &serde_json::to_vec(&json!({"entries":rows,"protocol":"sc2-mcp-storm-v1"}))
                    .unwrap(),
            )
        };
        assert_eq!(read(vec![one.clone(), list.clone()]).unwrap()["a/b"], 4);
        assert!(read(vec![one.clone()]).is_err());
        assert!(read(vec![one.clone(), one.clone(), list.clone()]).is_err());
        for (field, invalid) in [
            ("localPath", json!("../x")),
            ("name", json!("Z")),
            ("flags", json!(65536)),
            ("locale", json!(1)),
        ] {
            let mut item = one.clone();
            item[field] = invalid;
            assert!(read(vec![item, list.clone()]).is_err());
        }
    }
}
