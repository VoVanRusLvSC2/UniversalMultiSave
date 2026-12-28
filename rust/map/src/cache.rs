//! Content-addressed Recovery cache shared by the wizard and CLI. Entries
//! remain inert bytes. A damaged entry is a miss, never a partial answer.
use crate::components::{invalid, key as component_key};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
