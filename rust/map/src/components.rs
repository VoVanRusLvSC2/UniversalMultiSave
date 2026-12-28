//! Case-insensitive component identities and bounded tree comparisons.
//! Both the packer and recovery code use the same path rules on every host.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use unicode_casefold::UnicodeCaseFold;

pub type Index = BTreeMap<String, PathBuf>;
pub type Comparison = (String, Option<String>, Option<String>);

pub(crate) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

pub fn key(name: &str) -> io::Result<String> {
    if name.contains(['\\', ':', '\0']) || name.is_empty() {
        return Err(invalid("Invalid component name"));
    }
    for part in name.split('/') {
        let ident = part
            .split('.')
            .next()
            .unwrap()
            .trim_end_matches(' ')
            .to_ascii_uppercase();
        let device = matches!(
            ident.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|prefix| {
            ident.strip_prefix(prefix).is_some_and(|s| {
                matches!(
                    s,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
        if part.is_empty()
            || part.ends_with([' ', '.'])
            || device
            || part.chars().any(|ch| ch < ' ' || "<>\"|?*".contains(ch))
        {
            return Err(invalid("Unsafe component path"));
        }
    }
    Ok(name.case_fold().collect())
}

pub fn relative(root: &Path, path: &Path) -> io::Result<String> {
    let name = path
        .strip_prefix(root)
        .ok()
        .and_then(Path::to_str)
        .ok_or_else(|| invalid("Invalid component name"))?;
    Ok(name.replace(std::path::MAIN_SEPARATOR, "/"))
}

fn inspect(path: &Path) -> io::Result<fs::Metadata> {
    let info = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        info.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let linked = info.is_symlink();
    if linked {
        return Err(invalid("Linked components are not supported"));
    }
    Ok(info)
}

pub fn index(root: &Path) -> io::Result<Index> {
    inspect(root)?;
    let mut files = Index::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for file in fs::read_dir(dir)? {
            let path = file?.path();
            let info = inspect(&path)?;
            let id = key(&relative(root, &path)?)?;
            if info.is_dir() {
                pending.push(path);
            } else if !info.is_file() {
                return Err(invalid("Invalid map component"));
            } else if files.insert(id, path).is_some() {
                return Err(invalid("Duplicate component"));
            }
        }
    }
    Ok(files)
}

pub fn digest(path: &Path) -> io::Result<String> {
    Ok(format!("{:x}", file_hash(path)?))
}

pub(crate) fn file_hash(path: &Path) -> io::Result<sha2::digest::Output<Sha256>> {
    let mut file = File::open(path)?;
    let mut buf = vec![0; 128 * 1024];
    let mut state = Sha256::new();
    loop {
        let bytes = file.read(&mut buf)?;
        if bytes == 0 {
            break;
        }
        state.update(&buf[..bytes]);
    }
    Ok(state.finalize())
}

fn pair(left: &Index, right: &Index, id: &str) -> io::Result<Comparison> {
    let hash = |files: &Index| files.get(id).map(|p| digest(p)).transpose();
    Ok((id.to_owned(), hash(left)?, hash(right)?))
}

pub fn compare(left: &Index, right: &Index) -> io::Result<Vec<Comparison>> {
    let keys: Vec<_> = left
        .keys()
        .chain(right.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut results = Vec::with_capacity(keys.len());
    if keys.len() < 16 {
        for id in keys {
            results.push(pair(left, right, id)?);
        }
    } else {
        // Preserve the sorted manifest order even if a large asset reads slowly.
        std::thread::scope(|scope| -> io::Result<()> {
            let mut workers = Vec::new();
            for batch in keys.chunks(keys.len().div_ceil(4)) {
                workers.push(std::thread::Builder::new().spawn_scoped(scope, move || {
                    batch
                        .iter()
                        .map(|id| pair(left, right, id))
                        .collect::<io::Result<Vec<_>>>()
                })?);
            }
            for worker in workers {
                results.extend(
                    worker
                        .join()
                        .map_err(|_| io::Error::other("Component worker failed"))??,
                );
            }
            Ok(())
        })?;
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_names() {
        assert_eq!(
            key("Base.SC2Data/Straße/Карта").unwrap(),
            "base.sc2data/strasse/карта"
        );
        for bad in [
            "",
            "a/b.",
            "a//b",
            "C:/dir",
            "../escape",
            "a/../b",
            "x/./y",
            "/root",
            "a\\b",
            "aux.txt",
            "Lpt1 .txt",
            "NUL",
            "abc:extra",
            "x\tname",
            "lpt²",
        ] {
            assert!(key(bad).is_err(), "{bad}");
        }
    }
}
