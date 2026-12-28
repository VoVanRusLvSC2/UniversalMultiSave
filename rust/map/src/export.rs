//! Reverse a prepared map in a private directory, verifying repacked files
//! before publishing a new sibling. The source and its recovery archive are read-only.
use crate::{
    archive,
    components::{digest, invalid},
    pack, recovery,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn backup_for(source: &Path, storage: &Path) -> io::Result<PathBuf> {
    if source.is_file() {
        let cached = storage
            .join("builds")
            .join(digest(source)?)
            .join("recovery.zip");
        if cached.is_file() {
            return Ok(cached);
        }
    }
    Ok(source.with_extension("ums-undo.zip"))
}

pub fn clean_copy(
    source: &Path,
    backup: Option<&Path>,
    storage: &Path,
    adapter: &Path,
) -> io::Result<PathBuf> {
    let source = if source
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("ComponentList.SC2Components"))
    {
        source
            .parent()
            .ok_or_else(|| invalid("Invalid component location"))?
    } else {
        source
    };
    let parent = source
        .parent()
        .ok_or_else(|| invalid("Invalid map location"))?;
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid("Invalid map name"))?;
    if source.is_dir() && !source.join("ComponentList.SC2Components").is_file() {
        return Err(invalid("Choose a map or ComponentList.SC2Components."));
    }
    let backup = match backup {
        Some(path) => path.to_owned(),
        None => backup_for(source, storage)?,
    };
    if !backup.is_file() {
        return Err(invalid(
            "Select the matching .ums-undo.zip or open the Edit project.",
        ));
    }
    let work = tempfile::Builder::new().prefix("ums-").tempdir_in(parent)?;
    let clean = work.path().join("Clean.SC2Map");
    archive::stage(source, &clean, adapter)?;
    recovery::restore(&clean, &backup)?;
    let packed = if source.is_file() {
        let required =
            ["mapinfo", "mapscript.galaxy", "componentlist.sc2components"].map(String::from);
        let (game, tree) = pack::pack(&clean, work.path(), adapter, &required)?;
        let check = work.path().join("Check.SC2Map");
        archive::stage(&game, &check, adapter)?;
        pack::verify(&tree, &check)?;
        Some(game)
    } else {
        None
    };
    for suffix in 1u64.. {
        let number = if suffix == 1 {
            String::new()
        } else {
            format!("_{suffix}")
        };
        let destination = parent.join(format!("{stem}_Clean{number}.SC2Map"));
        match fs::symlink_metadata(&destination) {
            Ok(_) => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let result = if let Some(file) = &packed {
            let mut staged = tempfile::TempPath::try_from_path(file)?;
            staged.disable_cleanup(true);
            staged.persist_noclobber(&destination).map_err(|e| e.error)
        } else {
            fs::rename(&clean, &destination)
        };
        match result {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
            Ok(()) => return Ok(destination),
        }
    }
    unreachable!()
}
