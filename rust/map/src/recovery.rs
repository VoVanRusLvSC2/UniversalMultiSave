//! UMS schema 1 recovery archives. The caller supplies a private staging tree.
//! Verify every original payload and every destination before applying edits.
use crate::components::{compare, digest, index, invalid, key, relative};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const LIMIT: u64 = 32 * 1024 * 1024;
type Change = (String, Option<String>, Option<String>);

fn corrupt(e: impl std::fmt::Display) -> io::Error {
    invalid(format!("Damaged recovery archive: {e}"))
}

pub fn write(clean: &Path, game: &Path, destination: &Path) -> io::Result<()> {
    let before = index(clean)?;
    let after = index(game)?;
    let mut changes = Vec::<Change>::new();
    let mut scratch =
        tempfile::NamedTempFile::new_in(destination.parent().unwrap_or(Path::new(".")))?;
    let mut archive = ZipWriter::new(scratch.as_file_mut());
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut triggers = false;
    for (id, old, new) in compare(&before, &after)? {
        if old == new {
            continue;
        }
        if id == "triggers" && new.is_some() {
            triggers = true;
        }
        let name = if let Some(path) = before.get(&id) {
            archive
                .start_file(format!("before/{}", changes.len()), options)
                .map_err(corrupt)?;
            io::copy(&mut File::open(path)?, &mut archive)?;
            relative(clean, path)?
        } else {
            relative(game, &after[&id])?
        };
        changes.push((name, old, new));
    }
    if !triggers {
        return Err(invalid("No generated trigger tree to undo"));
    }
    let manifest = serde_json::to_vec(&json!({"schema":1,"changes":changes})).map_err(corrupt)?;
    if manifest.len() as u64 > LIMIT {
        return Err(invalid("Oversized undo manifest"));
    }
    archive
        .start_file("manifest.json", options)
        .map_err(corrupt)?;
    archive.write_all(&manifest)?;
    archive.finish().map_err(corrupt)?.sync_all()?;
    scratch
        .persist_noclobber(destination)
        .map_err(|e| e.error)?;
    Ok(())
}

fn read_manifest(archive: &mut ZipArchive<File>) -> io::Result<Vec<Change>> {
    let member = archive.by_name("manifest.json").map_err(corrupt)?;
    if member.size() > LIMIT {
        return Err(invalid("Oversized undo manifest"));
    }
    let mut bytes = Vec::new();
    member
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(corrupt)?;
    if bytes.len() as u64 > LIMIT {
        return Err(invalid("Oversized undo manifest"));
    }
    let mut data: Value = serde_json::from_slice(&bytes).map_err(corrupt)?;
    if data.get("schema").and_then(Value::as_u64) != Some(1) || !data["changes"].is_array() {
        return Err(invalid("Unsupported undo manifest"));
    }
    serde_json::from_value(data["changes"].take()).map_err(|_| invalid("Invalid undo entry"))
}

fn hash_valid(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn restore(folder: &Path, backup: &Path) -> io::Result<()> {
    let files = index(folder)?;
    let mut archive = ZipArchive::new(File::open(backup)?).map_err(corrupt)?;
    let rows = read_manifest(&mut archive)?;
    let mut seen = BTreeSet::new();
    let mut edits = Vec::new();
    let mut conflicts = Vec::new();
    for (name, old, new) in rows {
        let id = key(&name)?;
        if old == new || old.iter().chain(&new).any(|s| !hash_valid(s)) || !seen.insert(id.clone())
        {
            return Err(invalid("Invalid undo component"));
        }
        let existing = files.get(&id);
        if existing.map(|p| digest(p)).transpose()? != new && conflicts.len() < 4 {
            conflicts.push(name.clone());
        }
        edits.push((existing.cloned().unwrap_or_else(|| folder.join(name)), old));
    }
    if !seen.contains("triggers") || !files.contains_key("triggers") {
        return Err(invalid("Missing game trigger tree"));
    }
    if !conflicts.is_empty() {
        return Err(invalid(format!("Different build or modified UMS components — {}. Keep your changes in Edit. The map is unchanged.",conflicts.join(", "))));
    }

    let scratch = tempfile::tempdir_in(folder.parent().unwrap_or(Path::new(".")))?;
    for (i, (path, old)) in edits.iter().enumerate() {
        if let Some(expected) = old {
            let original = scratch.path().join(i.to_string());
            let mut reader = archive.by_name(&format!("before/{i}")).map_err(corrupt)?;
            let mut target = File::create_new(&original)?;
            io::copy(&mut reader, &mut target).map_err(corrupt)?;
            drop(target);
            if digest(&original)? != *expected {
                return Err(invalid(format!(
                    "Damaged original component {}",
                    path.display()
                )));
            }
        }
    }
    for (i, (path, old)) in edits.into_iter().enumerate() {
        if old.is_some() {
            fs::create_dir_all(
                path.parent()
                    .ok_or_else(|| invalid("Invalid destination"))?,
            )?;
            fs::rename(scratch.path().join(i.to_string()), path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_and_conflicts() {
        let work = tempfile::tempdir().unwrap();
        let base = work.path().join("base");
        let game = work.path().join("game");
        let undo = work.path().join("undo.zip");
        for root in [&base, &game] {
            fs::create_dir(root).unwrap();
        }
        fs::write(base.join("Triggers"), b"before").unwrap();
        fs::write(game.join("Triggers"), b"after").unwrap();
        fs::write(base.join("removed"), b"restore").unwrap();
        fs::write(game.join("added"), b"discard").unwrap();
        write(&base, &game, &undo).unwrap();
        assert!(write(&base, &game, &undo).is_err());
        fs::write(game.join("later"), b"preserve").unwrap();
        fs::write(game.join("Triggers"), b"edited").unwrap();
        assert!(restore(&game, &undo)
            .unwrap_err()
            .to_string()
            .contains("Triggers"));
        assert!(game.join("added").exists());
        fs::write(game.join("Triggers"), b"after").unwrap();
        restore(&game, &undo).unwrap();
        assert_eq!(fs::read(game.join("Triggers")).unwrap(), b"before");
        assert_eq!(fs::read(game.join("removed")).unwrap(), b"restore");
        assert_eq!(fs::read(game.join("later")).unwrap(), b"preserve");
        assert!(!game.join("added").exists());
    }
}
