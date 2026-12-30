//! Fingerprint the Recovery host independently of the wizard and map emitter.
//! The query itself also hashes the exact JS bundle, operation and scalar inputs.
use sha2::{Digest, Sha256};
use std::{env, fs, io, path::Path, process::Command};

fn part(hash: &mut Sha256, data: &[u8]) {
    hash.update((data.len() as u64).to_le_bytes());
    hash.update(data);
}

fn add(hash: &mut Sha256, path: &Path) -> io::Result<()> {
    if path.is_dir() {
        let mut files = fs::read_dir(path)?
            .map(|e| e.map(|e| e.path()))
            .collect::<io::Result<Vec<_>>>()?;
        files.sort();
        for file in files {
            add(hash, &file)?;
        }
    } else {
        part(hash, path.to_string_lossy().as_bytes());
        part(hash, &fs::read(path)?);
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut hash = Sha256::new();
    for file in [
        "build.rs",
        // The disk cache stores only the VM's raw scalar responses. Analysis
        // and projection consume them again on every run. Their code changes
        // cannot change the VM's response for the same bundle, name and args.
        "src/lib.rs",
        "src/query.rs",
        "src/bundle.rs",
        "src/frontend.rs",
        "src/parse.rs",
        "Cargo.toml",
        "../../Cargo.toml",
        "../../Cargo.lock",
    ] {
        println!("cargo:rerun-if-changed={file}");
        add(&mut hash, Path::new(file))?;
    }
    for key in [
        "TARGET",
        "PROFILE",
        "OPT_LEVEL",
        "DEBUG",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_CFG_TARGET_FEATURE",
    ] {
        part(&mut hash, env::var(key).unwrap_or_default().as_bytes());
    }
    let compiler = Command::new(env::var_os("RUSTC").unwrap())
        .arg("-vV")
        .output()?;
    if !compiler.status.success() {
        return Err(io::Error::other("Unable to identify Recovery compiler"));
    }
    part(&mut hash, &compiler.stdout);
    println!(
        "cargo:rustc-env=UMS_RECOVERY_REVISION={:x}",
        hash.finalize()
    );
    Ok(())
}
