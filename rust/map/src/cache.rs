//! Content-addressed Recovery cache shared by the wizard and CLI. Entries
//! remain inert bytes. A damaged entry is a miss, never a partial answer.
use crate::components::{invalid, key as component_key};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub mod queries;

fn part(state: &mut Sha256, data: &[u8]) {
    state.update((data.len() as u64).to_be_bytes());
    state.update(data);
}

pub fn fingerprint(
    engine: &[u8],
    settings: &[u8],
    files: &[(String, String)],
    rules: &mut [(String, PathBuf)],
) -> io::Result<String> {
    let mut state = Sha256::new();
    part(&mut state, b"recovery-index-v2");
    part(&mut state, engine);
    part(&mut state, settings);
    // Include order matters, but enumeration order of independent rules does not.
    for (name, text) in files {
        part(&mut state, name.as_bytes());
        part(&mut state, text.as_bytes());
    }
    rules.sort_by(|a, b| a.0.cmp(&b.0));
    for (label, path) in rules {
        part(&mut state, label.as_bytes());
        part(&mut state, &fs::read(path)?);
    }
    Ok(format!("{:x}", state.finalize()))
}

/// A checkout can move between builds. Keep its rules relative but keep
/// external paths distinct, including two libraries with identical filenames.
pub fn rule_paths(root: Option<&Path>, paths: Vec<PathBuf>) -> io::Result<Vec<(String, PathBuf)>> {
    paths
        .into_iter()
        .map(|path| {
            let name = if let Some(root) = root.filter(|root| path.starts_with(root)) {
                format!("rule/{}", crate::components::relative(root, &path)?)
            } else {
                let text = path
                    .to_str()
                    .ok_or_else(|| invalid("Invalid cache input path"))?;
                format!("external/{}", text.replace(std::path::MAIN_SEPARATOR, "/"))
            };
            Ok((name, path))
        })
        .collect()
}

/// Only a complete dependency set can have a persistent cache entry. A
/// missing or linked subtree disables persistence for this project alone.
pub fn project_rules(root: &Path, dependencies: &[PathBuf]) -> io::Result<Vec<(String, PathBuf)>> {
    fn append(paths: &mut Vec<PathBuf>, folder: &Path, extensions: &[&str]) -> io::Result<()> {
        for (_, path) in crate::components::index(folder)? {
            if path
                .extension()
                .and_then(|v| v.to_str())
                .is_some_and(|ext| extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)))
            {
                paths.push(path);
            }
        }
        Ok(())
    }
    let mut paths = Vec::new();
    append(&mut paths, root, &["js", "json", "py"])?;
    if paths.is_empty() {
        return Err(invalid("Missing Recovery rules"));
    }
    for path in dependencies {
        if path.is_file() {
            paths.push(path.clone());
        } else {
            append(
                &mut paths,
                path,
                &["galaxy", "triggerlib", "sc2lib", "sc2mod", "xml"],
            )?;
        }
    }
    rule_paths(Some(root), paths)
}

fn location(scope: &Path, key: &str) -> io::Result<PathBuf> {
    if key.contains('/') || key.len() > 128 {
        return Err(invalid("Invalid cache key"));
    }
    component_key(key)?;
    Ok(scope.join(format!("{key}.json")))
}

fn checksum(scope: &Path, key: &str, payload: &[u8]) -> io::Result<String> {
    let name = scope
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(|| invalid("Invalid cache directory"))?;
    let mut state = Sha256::new();
    state.update(name.as_bytes());
    state.update(key.as_bytes());
    state.update(payload);
    Ok(format!("{:x}", state.finalize()))
}

pub fn read(scope: &Path, key: &str) -> io::Result<Option<Vec<u8>>> {
    let mut data = match fs::read(location(scope, key)?) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if data.get(64) != Some(&b'\n') || data[..64] != *checksum(scope, key, &data[65..])?.as_bytes()
    {
        return Ok(None);
    }
    data.drain(..65);
    Ok(Some(data))
}

pub fn write(scope: &Path, key: &str, payload: &[u8]) -> io::Result<()> {
    let target = location(scope, key)?;
    let checksum = checksum(scope, key, payload)?;
    fs::create_dir_all(scope)?;
    let mut file = tempfile::NamedTempFile::new_in(scope)?;
    writeln!(file, "{checksum}")?;
    file.write_all(payload)?;
    file.persist(target).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_tracks_nested_libraries_and_external_locations() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("compiler");
        let lib = dir.path().join("lib");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(lib.join("nested")).unwrap();
        fs::write(root.join("parser.js"), "rules").unwrap();
        fs::write(root.join("rules.json"), "catalog").unwrap();
        fs::write(root.join("ignored.txt"), "log").unwrap();
        let module = lib.join("nested/Library.TriggerLib");
        fs::write(&module, "functions").unwrap();
        let stamp = |dep: &Path| {
            let mut paths = project_rules(&root, &[dep.to_owned()])?;
            assert_eq!(paths.len(), 3);
            assert!(paths.iter().any(|(label, _)| label == "rule/parser.js"));
            fingerprint(b"v1", b"{}", &[], &mut paths)
        };
        let before = stamp(&lib).unwrap();
        fs::write(lib.join("README.md"), "unrelated").unwrap();
        assert_eq!(stamp(&lib).unwrap(), before);
        fs::write(&module, "changed").unwrap();
        let changed = stamp(&lib).unwrap();
        assert_ne!(before, changed);
        let other = dir.path().join("Library.TriggerLib");
        fs::write(&other, "changed").unwrap();
        assert_ne!(stamp(&other).unwrap(), changed);
        fs::remove_file(&other).unwrap();
        assert!(stamp(&other).is_err());
    }
    #[test]
    fn integrity_scope_and_atomic_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let scope = dir.path().join("trees");
        write(&scope, "a", b"old").unwrap();
        assert_eq!(read(&scope, "a").unwrap().unwrap(), b"old");
        let bytes = fs::read(scope.join("a.json")).unwrap();
        fs::write(scope.join("b.json"), &bytes).unwrap();
        assert!(read(&scope, "b").unwrap().is_none());
        for len in 0..bytes.len() {
            fs::write(scope.join("a.json"), &bytes[..len]).unwrap();
            assert!(read(&scope, "a").unwrap().is_none());
        }
        write(&scope, "a", b"new").unwrap();
        assert_eq!(read(&scope, "a").unwrap().unwrap(), b"new");
        assert!(write(&scope, "../other", b"outside").is_err());
    }
    #[test]
    fn fingerprint_preserves_include_order_and_engine() {
        let files = [
            ("a".to_string(), "b".to_string()),
            ("c".to_string(), "d".to_string()),
        ];
        let stamp = |engine: &[u8], files: &[(String, String)]| {
            fingerprint(engine, b"{}", files, &mut []).unwrap()
        };
        let one = stamp(b"one", &files);
        assert_ne!(one, stamp(b"two", &files));
        assert_ne!(one, stamp(b"one", &[files[1].clone(), files[0].clone()]));
    }
}
