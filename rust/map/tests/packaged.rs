//! Opt-in release tests for the wizard and the native Windows distribution. No campaign or
//! recovery data is written to the checkout or to the author's map folder.
#![cfg(windows)]
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};
use ums_map::{
    archive,
    components::{compare, digest, index},
};

fn input(name: &str) -> PathBuf {
    let path = PathBuf::from(
        env::var_os(name).unwrap_or_else(|| panic!("Set {name} to an absolute file path")),
    );
    assert!(
        path.is_absolute() && path.is_file(),
        "{name} must point to a file"
    );
    path
}

#[test]
#[ignore = "set UMS_SETUP_EXE and UMS_TEST_ARCHIVE to a local build and a clean editable .SC2Map"]
fn expanded_build_and_remove() -> io::Result<()> {
    round_trip(input("UMS_SETUP_EXE"), false)
}

#[test]
#[ignore = "set UMS_NATIVE_CLI to the packaged ums-map.exe and UMS_TEST_ARCHIVE to an editable .SC2Map"]
fn portable_native_round_trip() -> io::Result<()> {
    round_trip(input("UMS_NATIVE_CLI"), true)
}

fn round_trip(exe: PathBuf, native: bool) -> io::Result<()> {
    let source = input("UMS_TEST_ARCHIVE");
    let adapter =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/packer/sc2-mcp-archive.exe");
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let maps = root.join("Maps");
    let local = root.join("Local");
    fs::create_dir(&maps)?;
    fs::create_dir(&local)?;
    // Always exercise spaces and Unicode even when the fixture has an ASCII name.
    let original = maps.join("Проверка карты.SC2Map");
    let game = maps.join("Проверка карты_UMS.SC2Map");
    let clean = maps.join("Проверка карты_UMS_Clean.SC2Map");
    fs::copy(&source, &original)?;
    let before = digest(&original)?;
    let run = |mode: &str, map: &Path| -> io::Result<()> {
        let start = Instant::now();
        let mut command = Command::new(&exe);
        // Both entry points must work without the developer's tools on PATH.
        let windows = PathBuf::from(env::var_os("SystemRoot").expect("Windows directory"));
        command.env(
            "PATH",
            env::join_paths([windows.join("System32"), windows]).unwrap(),
        );
        if native && mode == "--prepare" {
            command.arg("--expanded");
        }
        let result = command
            .current_dir(root)
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .env("LOCALAPPDATA", &local)
            .env("UMS_AST_CACHE", root.join("cache"))
            .args([mode])
            .arg(map)
            .output()?;
        eprintln!("{mode} took {:.2}s", start.elapsed().as_secs_f64());
        assert!(
            result.status.success(),
            "{mode} {} {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        );
        let printed = String::from_utf8(result.stdout).expect("wizard output must be UTF-8");
        let target = if mode == "--prepare" { &game } else { &clean };
        assert!(
            printed.contains(target.file_name().unwrap().to_str().unwrap()),
            "missing output path: {printed}"
        );
        Ok(())
    };
    run("--prepare", &original)?;
    assert_eq!(digest(&original)?, before);
    assert!(game.is_file());
    assert_eq!(fs::read_dir(&maps)?.count(), 2, "unexpected sidecars");
    let built = digest(&game)?;
    let records = local.join("UniversalMultiSave/builds").join(&built);
    assert!(records.join("recovery.zip").is_file());
    assert!(records.join("report.tsv").metadata()?.len() > 0);
    archive::stage(&game, &root.join("play"), &adapter)?;
    let script = fs::read_to_string(root.join("play/MapScript.galaxy"))?;
    for name in ["UMS_AutoSave(", "UMS_AutoRestore(", "UMS_AutoCheckFields("] {
        assert!(
            script.contains(name),
            "missing {name} in expanded game copy"
        );
    }
    let startup = Command::new(&exe)
        .arg("--check-startup")
        .arg(&game)
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .env(
            "PATH",
            PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32"),
        )
        .current_dir(root)
        .output()?;
    assert!(
        startup.status.success(),
        "Invalid GUI or Galaxy startup: {}",
        String::from_utf8_lossy(&startup.stderr)
    );
    run("--remove", &game)?;
    assert_eq!(digest(&original)?, before);
    assert_eq!(digest(&game)?, built);
    assert!(clean.is_file());
    assert_eq!(fs::read_dir(&maps)?.count(), 3);
    archive::stage(&original, &root.join("original"), &adapter)?;
    archive::stage(&clean, &root.join("clean"), &adapter)?;
    let a = index(&root.join("original"))?;
    let b = index(&root.join("clean"))?;
    assert!(!a.is_empty());
    let changed: Vec<_> = compare(&a, &b)?
        .into_iter()
        .filter(|(_, l, r)| l != r)
        .collect();
    assert!(changed.is_empty(), "component differences: {changed:?}");
    assert!(a.keys().eq(b.keys()));
    eprintln!("{} original components restored", a.len());
    Ok(())
}
