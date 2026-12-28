//! Generate the packer's ordered input and independently check the extracted tree.
use crate::components::{compare, digest, index, invalid, relative, Index};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const PACKER_DIGEST: &str = "d2954c6b906551d4f8c947a55c49ebaf3e70f07b4c81fdbdaf729b59b246a576";

pub(crate) fn adapter_command(adapter: &Path) -> io::Result<Command> {
    if !adapter.is_file() || digest(adapter)? != PACKER_DIGEST {
        return Err(io::Error::other(
            "Missing or damaged map packer. Reinstall UMS Setup.",
        ));
    }
    let mut command = Command::new(adapter);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    Ok(command)
}

pub fn pack(
    root: &Path,
    work: &Path,
    adapter: &Path,
    required: &[String],
) -> io::Result<(PathBuf, Index)> {
    let mut command = adapter_command(adapter)?;
    let files = index(root)?;
    for name in required {
        if !files.contains_key(name) {
            return Err(invalid(format!("Missing game component {name}")));
        }
    }
    if files.len() > 50000 {
        return Err(invalid("Too many components to verify this map."));
    }
    let plan = work.join("plan.tsv");
    let mut output = BufWriter::new(File::create_new(&plan)?);
    for path in files.values() {
        let name = relative(root, path)?;
        writeln!(output, "{name}\t{name}\t0\t0\t0")?;
    }
    output.flush()?;
    drop(output);
    let packed = work.join("Packed.SC2Map");
    if packed.try_exists()? {
        return Err(invalid("Packing destination must be empty"));
    }
    let result = command
        .current_dir(work)
        .arg("pack")
        .args([root, &packed, &plan])
        .output()?;
    if !result.status.success() || !packed.is_file() {
        let bytes = if result.stderr.is_empty() {
            result.stdout
        } else {
            result.stderr
        };
        let tail = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(400)..]);
        return Err(io::Error::other(format!("Map packing failed. {tail}")));
    }
    Ok((packed, files))
}

pub fn verify(files: &Index, check: &Path) -> io::Result<()> {
    let actual = index(check)?;
    if files.keys().ne(actual.keys()) {
        return Err(invalid("Packed map component list changed."));
    }
    for (name, expected, unpacked) in compare(files, &actual)? {
        if expected != unpacked {
            return Err(invalid(format!(
                "Packed component failed verification: {name}"
            )));
        }
    }
    Ok(())
}
