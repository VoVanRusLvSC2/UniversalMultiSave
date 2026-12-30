//! Read individual neutral components through the verified StormLib adapter.
//! Providers may be component folders or packed mods. In either case all
//! ownership analyses see the same UTF-8 text and newline offsets.
use super::{
    closure, decode_component, invalid, key, layout, metadata, read_component, Records, Types,
    MAX_SCRIPT,
};
use crate::pack::adapter_command;
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::Stdio,
};

pub struct Reader<'a> {
    pub adapter: &'a Path,
}

impl Reader<'_> {
    pub fn member(&self, root: &Path, name: &str) -> io::Result<String> {
        let path = name.replace('\\', "/");
        key(&path)?;
        if root.is_dir() {
            return read_component(root, &path);
        }
        if !root.is_file() {
            return Err(invalid("Missing library archive"));
        }
        let mut child = adapter_command(self.adapter)?
            .arg("read-binary")
            .arg(root)
            .arg(path.replace('/', "\\"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        // Never grow the host buffer to a size specified by a mod. Reap the
        // process on every path, including a read error or oversized output.
        let mut bytes = Vec::new();
        let read = child
            .stdout
            .take()
            .expect("piped adapter output")
            .take(MAX_SCRIPT + 1)
            .read_to_end(&mut bytes);
        let oversized = bytes.len() as u64 > MAX_SCRIPT;
        if oversized || read.is_err() {
            let _ = child.kill();
        }
        let result = child.wait_with_output()?;
        read?;
        if oversized {
            return Err(invalid("Oversized library script"));
        }
        if !result.status.success() {
            let error =
                serde_json::from_slice::<serde_json::Value>(&result.stderr).unwrap_or_default();
            if bytes.is_empty() && error["error"] == "NEUTRAL_ARCHIVE_ENTRY_NOT_FOUND" {
                return Ok(String::new());
            }
            return Err(invalid(format!("Cannot read {path} in {}", root.display())));
        }
        decode_component(&bytes)
    }

    pub fn scripts(
        &self,
        code: &str,
        roots: &[PathBuf],
        mods: &[PathBuf],
    ) -> Result<Vec<closure::Script>, String> {
        closure::sources(code, roots, mods, |root, name| {
            self.member(root, name).map_err(|e| e.to_string())
        })
    }

    pub fn types(&self, root: &Path, id: &str) -> io::Result<(Types, Records)> {
        let triggers = self.member(root, "Triggers")?;
        if triggers.is_empty() {
            return Ok(Default::default());
        }
        let mut strings = String::new();
        for locale in ["enUS", "ruRU"] {
            strings = self.member(
                root,
                &format!(r"{locale}.SC2Data\LocalizedData\TriggerStrings.txt"),
            )?;
            if !strings.is_empty() {
                break;
            }
        }
        metadata(&triggers, &strings, id)
    }

    pub fn descriptors(&self, roots: &[PathBuf]) -> io::Result<Vec<layout::Source>> {
        let mut docs = Vec::new();
        let mut remaining = MAX_SCRIPT;
        for root in roots {
            let index = self.member(root, r"Base.SC2Data\UI\Layout\DescIndex.SC2Layout")?;
            if index.is_empty() {
                continue;
            }
            let members = layout::members(&index)?;
            if docs.len() + members.len() > layout::LIMIT {
                return Err(invalid("Too many UI descriptors"));
            }
            for (stem, path) in members {
                let body = self.member(root, &path)?;
                remaining = remaining
                    .checked_sub(body.len() as u64)
                    .filter(|_| !body.is_empty())
                    .ok_or_else(|| {
                        invalid(format!(
                            "Missing descriptor or UI analysis limit reached at {path}"
                        ))
                    })?;
                docs.push((stem, body));
            }
        }
        Ok(docs)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn neutral_entries_match_folder_ownership_without_extracting_assets() {
        let adapter =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/packer/sc2-mcp-archive.exe");
        let reader = Reader { adapter: &adapter };
        let tmp = tempfile::tempdir().unwrap();
        let tree = tmp.path().join("Source.SC2Mod");
        let work = tmp.path().join("work");
        fs::create_dir(&work).unwrap();
        let write = |member: &str, bytes: &[u8]| {
            let path = tree.join(member);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        };
        write(
            "Base.SC2Data/LibA.galaxy",
            "\u{feff}include \"LibA_h\"\r\n// карта\r\n".as_bytes(),
        );
        write("Base.SC2Data/LibA_h.galaxy", b"int libA_gv_value;\r");
        write("Triggers",br#"<TriggerData><Library Id="A"><Element Type="Variable" Id="V"><VariableType><Type Value="int"/></VariableType></Element></Library></TriggerData>"#);
        write(
            "ruRU.SC2Data/LocalizedData/TriggerStrings.txt",
            b"Variable/Name/lib_A_V=Value\r\n",
        );
        write(
            "Base.SC2Data/UI/Layout/DescIndex.SC2Layout",
            br#"<Desc><Include path="UI/Layout/Item.SC2Layout"/></Desc>"#,
        );
        write("Base.SC2Data/UI/Layout/Item.SC2Layout", b"<Desc/>\r\n");
        write("Invalid.galaxy", &[255, 255, 255]);
        let large = tree.join("Large.galaxy");
        fs::File::create(&large)
            .unwrap()
            .set_len(MAX_SCRIPT + 1)
            .unwrap();
        let (archive, _) = crate::pack::pack(&tree, &work, &adapter, &[]).unwrap();
        let packed = tmp.path().join("Packed.SC2Mod");
        fs::rename(archive, &packed).unwrap();
        let digest = crate::components::digest(&packed).unwrap();
        let mut snapshots = Vec::new();
        for path in [&tree, &packed] {
            let paths = std::slice::from_ref(path);
            assert_eq!(reader.member(path, "missing").unwrap(), "");
            assert!(reader.member(path, "../Triggers").is_err());
            assert!(reader.member(path, "Invalid.galaxy").is_err());
            assert!(reader.member(path, "Large.galaxy").is_err());
            let scripts = reader.scripts("include \"LibA\"", &[], paths).unwrap();
            assert_eq!(scripts.len(), 2);
            assert!(scripts
                .iter()
                .any(|(_, s)| s == "include \"LibA_h\"\n// карта\n"));
            let types = reader.types(path, "A").unwrap();
            assert_eq!(types.0["value"].as_deref(), Some("int"));
            let docs = reader.descriptors(paths).unwrap();
            assert_eq!(docs, [("Item".into(), "<Desc/>\n".into())]);
            snapshots.push((scripts, types, docs));
        }
        assert_eq!(snapshots[0], snapshots[1]);
        assert_eq!(crate::components::digest(&packed).unwrap(), digest);
        let invalid = tmp.path().join("Broken.SC2Mod");
        fs::write(&invalid, b"not a mod").unwrap();
        assert!(reader.member(&invalid, "Triggers").is_err());
    }
}
