//! Wizard state independent of the window toolkit. Each in-flight request
//! owns its own gate. A late Cancel cannot interrupt a file publication.
pub mod jobs;
use crate::components::invalid;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

const RUNNING: u8 = 0;
const CANCELLED: u8 = 1;
const PUBLISHING: u8 = 2;
pub const PUBLISH: &str = "Publishing files";

#[derive(Default)]
pub struct Job(AtomicU8);

impl Job {
    pub fn cancel(&self) -> bool {
        self.0
            .compare_exchange(RUNNING, CANCELLED, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }
    pub fn publishing(&self) -> bool {
        self.0.load(Ordering::Acquire) == PUBLISHING
    }
    pub fn progress(&self, stage: &str) -> io::Result<()> {
        if stage == PUBLISH {
            let _ =
                self.0
                    .compare_exchange(RUNNING, PUBLISHING, Ordering::AcqRel, Ordering::Acquire);
        }
        if self.cancelled() {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Cancelled before publication.",
            ))
        } else {
            Ok(())
        }
    }
}

pub fn selection(path: &Path) -> PathBuf {
    if path
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("ComponentList.SC2Components"))
    {
        return path.parent().unwrap_or(path).to_owned();
    }
    path.to_owned()
}

pub fn slots(input: &str) -> io::Result<Option<Vec<i32>>> {
    let text = input.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let mut result = Vec::new();
    for field in text.split(',') {
        let id = field
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|n| (1..=15).contains(n))
            .ok_or_else(|| invalid("Enter player slots from 1 to 15 separated by commas."))?;
        if !result.contains(&id) {
            result.push(id);
        }
    }
    Ok(Some(result))
}

const LIMIT: usize = 6;
pub struct Recent {
    path: PathBuf,
    items: Vec<String>,
}

impl Recent {
    pub fn open(storage: &Path) -> Self {
        let path = storage.join("recent.json");
        let mut items: Vec<String> = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        items.truncate(LIMIT);
        Self { path, items }
    }
    pub fn items(&self) -> &[String] {
        &self.items
    }
    pub fn update(&mut self, source: Option<String>) -> io::Result<()> {
        let mut next = self.items.clone();
        if let Some(path) = source {
            next.retain(|p| p != &path);
            next.insert(0, path);
            next.truncate(LIMIT);
        } else {
            next.clear();
        }
        let folder = self
            .path
            .parent()
            .ok_or_else(|| invalid("Missing history directory"))?;
        fs::create_dir_all(folder)?;
        let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer(tmp.as_file(), &next)?;
        // Windows readers can briefly deny atomic replacement. Reuse the
        // same file and keep the previous list intact on permanent failure.
        let mut delays = [10, 25, 50, 100].into_iter();
        while let Err(e) = tmp.persist(&self.path) {
            if !cfg!(windows) || !matches!(e.error.raw_os_error(), Some(5 | 32 | 33)) {
                return Err(e.error);
            }
            let Some(ms) = delays.next() else {
                return Err(e.error);
            };
            tmp = e.file;
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        self.items = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_history_write_does_not_change_the_current_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut recent = Recent::open(dir.path());
        fs::create_dir(&recent.path).unwrap();
        assert!(recent.update(Some("map".into())).is_err());
        assert!(recent.items().is_empty());
        assert!(recent.path.is_dir());
    }

    #[test]
    fn cancellation_and_publication_are_exclusive() {
        for cancel_first in [true, false] {
            let job = Job::default();
            job.progress("Preparing").unwrap();
            if cancel_first {
                assert!(job.cancel());
            }
            assert_eq!(job.progress(PUBLISH).is_err(), cancel_first);
            assert!(!job.cancel());
            assert_eq!(job.publishing(), !cancel_first);
            assert_eq!(job.cancelled(), cancel_first);
        }
    }
    #[test]
    fn inputs_and_history_survive_a_restart() {
        assert_eq!(slots(" ").unwrap(), None);
        assert_eq!(slots("3, 1,3").unwrap(), Some(vec![3, 1]));
        for bad in ["0", "1,16", "3,,4", "2,foo"] {
            assert!(slots(bad).is_err());
        }
        assert_eq!(
            selection(Path::new("雪.SC2Map/ComponentList.SC2Components")),
            Path::new("雪.SC2Map")
        );
        let dir = tempfile::tempdir().unwrap();
        let mut recent = Recent::open(dir.path());
        for i in [1, 2, 3, 4, 5, 6, 7, 5] {
            recent.update(Some(format!("Карта {i}"))).unwrap();
        }
        let mut recent = Recent::open(dir.path());
        assert_eq!(
            recent.items(),
            [
                "Карта 5",
                "Карта 7",
                "Карта 6",
                "Карта 4",
                "Карта 3",
                "Карта 2"
            ]
        );
        recent.update(None).unwrap();
        assert!(Recent::open(dir.path()).items().is_empty());
        fs::write(&recent.path, "{").unwrap();
        assert!(Recent::open(dir.path()).items().is_empty());
    }
}
