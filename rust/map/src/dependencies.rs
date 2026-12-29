//! Resolve external Galaxy sources once per conversion. Both the script
//! analysis and interface audit must see identical inputs and root numbers.
use crate::components::{index, invalid, relative};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub type Source = (usize, String, String);
pub type Sources = (Vec<PathBuf>, Vec<Source>);

fn configured(base: &Path, env: Option<&OsStr>) -> io::Result<Vec<PathBuf>> {
    if let Some(paths) = env.filter(|s| !s.is_empty()) {
        return Ok(std::env::split_paths(paths)
            .filter(|p| !p.as_os_str().is_empty())
            .collect());
    }
    let file = base.join("ums-sources.txt");
    if !file.try_exists()? {
        return Ok(vec![]);
    }
    let text = fs::read_to_string(file)?;
    Ok(text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .map(|s| base.join(s))
        .collect())
}

pub fn load(base: &Path, env: Option<&OsStr>, explicit: Vec<PathBuf>) -> io::Result<Sources> {
    let mut roots = Vec::new();
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for path in configured(base, env)?.into_iter().chain(explicit) {
        let dir = std::path::absolute(path)?;
        if !dir.is_dir() {
            return Err(invalid(format!(
                "Expected dependency folder containing Galaxy source: {}",
                dir.display()
            )));
        }
        // Keep ordinary display paths for downstream tools on Windows.
        if !seen.insert(dir.canonicalize()?) {
            continue;
        }
        let number = roots.len();
        for path in index(&dir)?.into_values() {
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("galaxy"))
            {
                continue;
            }
            let key = relative(&dir, &path)?;
            let raw = fs::read_to_string(&path).map_err(|e| {
                invalid(format!("Cannot analyse dependency {}: {e}", path.display()))
            })?;
            let text = raw
                .strip_prefix('\u{feff}')
                .unwrap_or(&raw)
                .replace("\r\n", "\n")
                .replace('\r', "\n");
            files.push((number, key, text));
        }
        roots.push(dir);
    }
    Ok((roots, files))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_relative_paths_overlap_and_environment_override() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        let a = base.join("Shared");
        let b = base.join("Another");
        fs::create_dir_all(a.join("UI")).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(base.join("ums-sources.txt"), "\u{feff}  # text\n Shared \n").unwrap();
        fs::write(a.join("UI/Lib.GALAXY"), "\u{feff}a\r\nb\rc").unwrap();
        fs::write(a.join("notes.txt"), "skip").unwrap();
        fs::write(b.join("Lib.galaxy"), "other").unwrap();
        let (roots, files) = load(base, None, vec![a.clone(), b.clone()]).unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!(
            files,
            [
                (0, "UI/Lib.GALAXY".into(), "a\nb\nc".into()),
                (1, "Lib.galaxy".into(), "other".into())
            ]
        );
        let (roots, files) = load(base, Some(b.as_os_str()), vec![]).unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(files, [(0, "Lib.galaxy".into(), "other".into())]);
    }

    #[test]
    fn reject_invalid_text_with_its_path() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("Bad.galaxy"), [255]).unwrap();
        let err = load(tmp.path(), None, vec![tmp.path().into()]).unwrap_err();
        assert!(err.to_string().contains("Bad.galaxy"));
    }
}
