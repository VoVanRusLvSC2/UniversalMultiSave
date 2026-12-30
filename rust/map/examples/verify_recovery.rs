//! Verify a UMS removal against its input, including maps with no GUI file.
//! Both sources may be component directories or MPQ archives.
use std::{env, io, path::PathBuf};
use ums_map::{
    archive,
    components::{compare, index},
};

fn main() -> io::Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let [original, recovered, adapter] = &args[..] else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Usage: verify_recovery <original> <recovered> <archive-adapter>",
        ));
    };
    let temp = tempfile::tempdir()?;
    let stage = |source: &PathBuf, name: &str| {
        let path = temp.path().join(name);
        archive::stage(source, &path, adapter)?;
        index(&path)
    };
    let left = stage(original, "original")?;
    let right = stage(recovered, "recovered")?;
    if left.is_empty() || !left.contains_key("mapscript.galaxy") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "No original Galaxy script",
        ));
    }
    let changes = compare(&left, &right)?
        .into_iter()
        .filter(|(_, l, r)| l != r)
        .collect::<Vec<_>>();
    if !changes.is_empty() {
        for (path, old, new) in changes.iter().take(10) {
            eprintln!("{path} {old:?} -> {new:?}");
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} missing, extra or changed components", changes.len()),
        ));
    }
    println!("{} components matched", left.len());
    Ok(())
}
