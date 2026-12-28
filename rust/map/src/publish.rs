//! Keep private recovery data outside the map directory. Never overwrite another build.
use crate::components::{digest, invalid};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

pub fn store(source: &Path, destination: &Path) -> io::Result<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("Invalid cache path"))?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    io::copy(&mut File::open(source)?, temp.as_file_mut())?;
    temp.as_file_mut().sync_all()?;
    temp.persist(destination).map_err(|e| e.error)?;
    Ok(())
}

pub fn publish(
    game: &Path,
    target: &Path,
    backup: &Path,
    report: &Path,
    storage: &Path,
) -> io::Result<PathBuf> {
    let id = digest(game)?;
    let records = storage.join("builds").join(&id);
    for (source, name) in [(backup, "recovery.zip"), (report, "report.tsv")] {
        if source.is_file() {
            store(source, &records.join(name))?;
        }
    }
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid("Invalid destination"))?;
    let mut candidate = target.to_owned();
    for number in 2u64.. {
        match fs::symlink_metadata(&candidate) {
            Ok(meta) if meta.is_file() && digest(&candidate)? == id => return Ok(candidate),
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // The build directory and target share a parent volume. A normal
                // rename can replace a file another compiler just published.
                let mut staged = tempfile::TempPath::try_from_path(game)?;
                staged.disable_cleanup(true);
                match staged.persist_noclobber(&candidate) {
                    Ok(()) => return Ok(candidate),
                    Err(error) => {
                        if error.error.kind() != io::ErrorKind::AlreadyExists {
                            return Err(error.error);
                        }
                        if candidate.is_file()
                            && !candidate.is_symlink()
                            && digest(&candidate)? == id
                        {
                            return Ok(candidate);
                        }
                    }
                }
            }
            Err(e) => return Err(e),
        }
        candidate = target.with_file_name(format!("{stem}_{number}.SC2Map"));
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_public_copy_and_private_backup() {
        let work = tempfile::tempdir().unwrap();
        let dir = work.path();
        let old = dir.join("map.SC2Map");
        let game = dir.join("built");
        let backup = dir.join("backup");
        fs::write(&old, b"original").unwrap();
        fs::write(&game, b"new").unwrap();
        fs::write(&backup, b"private").unwrap();
        let result = publish(&game, &old, &backup, &dir.join("missing"), dir).unwrap();
        assert_eq!(result, dir.join("map_2.SC2Map"));
        fs::write(&game, b"new").unwrap();
        assert_eq!(
            result,
            publish(&game, &old, &backup, &dir.join("missing"), dir).unwrap()
        );
        assert_eq!(fs::read(old).unwrap(), b"original");
        let path = dir
            .join("builds")
            .join(digest(&result).unwrap())
            .join("recovery.zip");
        assert_eq!(fs::read(path).unwrap(), b"private");
    }
}
