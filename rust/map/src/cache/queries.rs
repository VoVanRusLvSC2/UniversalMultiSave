//! Persist immutable Recovery results only when the developer supplies
//! a cache directory. Never create sidecars next to a player's map.
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use ums_recovery::query::{Policy, Storage};

pub struct Files(pub PathBuf);

impl Files {
    fn shard(&self, key: &str) -> Option<PathBuf> {
        (key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| self.0.join(&key[..2]))
    }
}

impl Storage for Files {
    fn read(&self, key: &str) -> Option<Vec<u8>> {
        super::read(&self.shard(key)?, key).ok().flatten()
    }

    fn write(&self, key: &str, value: &[u8]) {
        if let Some(dir) = self.shard(key) {
            let _ = super::write(&dir, key, value);
        }
    }
}

pub enum Queries {
    Disabled,
    Memory,
    Disk(Files),
}
impl Queries {
    pub fn configured() -> Self {
        Self::select(
            std::env::var_os("UMS_AST_CACHE").as_deref().map(Path::new),
            || {
                let mut binary = std::fs::File::open(std::env::current_exe()?)?;
                let mut digest = Sha256::new();
                std::io::copy(&mut binary, &mut digest)?;
                Ok(format!("{:x}", digest.finalize()))
            },
        )
    }

    fn select(root: Option<&Path>, revision: impl FnOnce() -> std::io::Result<String>) -> Self {
        match root {
            Some(p) if p == Path::new("off") => Self::Disabled,
            Some(p) if !p.as_os_str().is_empty() => match revision() {
                Ok(id) => Self::Disk(Files(p.join("queries-v2").join(id))),
                Err(_) => Self::Memory,
            },
            _ => Self::Memory,
        }
    }
    pub fn policy(&self) -> Policy<'_> {
        match self {
            Self::Disabled => Policy::Disabled,
            Self::Memory => Policy::Memory,
            Self::Disk(store) => Policy::Persistent(store),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_executable_can_reuse_a_valid_record() {
        assert!(matches!(
            Queries::select(None, || panic!()),
            Queries::Memory
        ));
        assert!(matches!(
            Queries::select(Some(Path::new("off")), || panic!()),
            Queries::Disabled
        ));
        let root = tempfile::tempdir().unwrap();
        let store = |id: &str| {
            let Queries::Disk(files) = Queries::select(Some(root.path()), || Ok(id.into())) else {
                panic!()
            };
            files
        };
        let key = "a".repeat(64);
        store("first").write(&key, b"tree");
        assert_eq!(store("first").read(&key).unwrap(), b"tree");
        assert!(store("second").read(&key).is_none());
        let file = store("first")
            .shard(&key)
            .unwrap()
            .join(format!("{key}.json"));
        std::fs::write(file, b"truncated").unwrap();
        assert!(store("first").read(&key).is_none());
        assert!(store("first").shard("../").is_none());
    }
}
