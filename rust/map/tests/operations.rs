//! Exercise the actual Windows packer and CLI without importing the bridge.
//! The demo supplies only MapInfo, all other author data is test-owned.
#![cfg(windows)]
use std::fs;
use std::path::Path;
use std::process::Command;
use ums_map::archive;
use ums_map::components::{compare, index};

#[test]
#[ignore = "uses the bundled Windows archive adapter and runtime"]
fn standalone_build_and_undo() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../src")
        .canonicalize()
        .unwrap();
    let adapter = src.join("packer/sc2-mcp-archive.exe");
    let runtime = src.join("UniversalMultiSave.SC2Mod");
    for script_only in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let original = dir.join("Source.SC2Map");
        fs::create_dir(&original).unwrap();
        fs::copy(
            src.join("UniversalMultiSave_Test.SC2Map/MapInfo"),
            original.join("MapInfo"),
        )
        .unwrap();
        for (file, data) in [
            ("DocumentInfo", "<DocInfo/>"),
            ("ComponentList.SC2Components", "<Components/>"),
            (
                "BankList.xml",
                "<BankList><Bank Name=\"Campaign\" Player=\"1\" /></BankList>",
            ),
            (
                "MapScript.galaxy",
                "include \"TriggerLibs/NativeLib\"\nvoid InitMap(){libNtve_InitLib();}\n",
            ),
        ] {
            fs::write(original.join(file), data).unwrap();
        }
        if !script_only {
            fs::write(
                original.join("Triggers"),
                "<TriggerData><!--mine--><Root/></TriggerData>",
            )
            .unwrap();
        }
        let source = index(&original).unwrap();
        let invoke = |args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_ums-map"))
                .args(args)
                .current_dir(dir)
                .env_remove("PYTHONPATH")
                .env_remove("UMS_GALAXY_SOURCES")
                .env("PYTHONHOME", dir.join("absent"))
                .env("LOCALAPPDATA", dir.join("storage"))
                .arg("--adapter")
                .arg(&adapter)
                .output()
                .unwrap()
        };
        let build = invoke(&[
            "--prepare",
            "Source.SC2Map",
            "--basic",
            "--runtime",
            runtime.to_str().unwrap(),
        ]);
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let game = dir.join("Source_UMS.SC2Map");
        let unpacked = dir.join("play");
        archive::stage(&game, &unpacked, &adapter).unwrap();
        let banks = fs::read_to_string(unpacked.join("BankList.xml")).unwrap();
        assert_eq!(banks.matches("Name=\"UMS12Source").count(), 4 * 64);
        assert!(banks.contains("Campaign"));
        let xml = fs::read_to_string(unpacked.join("Triggers")).unwrap();
        assert_eq!(xml.matches("<Identifier>UMSStart</Identifier>").count(), 1);
        assert_eq!(xml.contains("<!--mine-->"), !script_only);
        let script = fs::read_to_string(unpacked.join("MapScript.galaxy")).unwrap();
        assert_eq!(
            script
                .matches("libA55E0401_gf_LoadUMS(\"Source\", \"Source\", 1);")
                .count(),
            1
        );
        // A packaged map and its extracted components must yield the same
        // coverage even when Python is absent from the child environment.
        let inspect = |path: &str| {
            let data = src.join("ums_scenario");
            let result = invoke(&[
                "--coverage",
                path,
                "--compiler-data",
                data.to_str().unwrap(),
            ]);
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
        };
        let report = inspect("Source_UMS.SC2Map");
        assert_eq!(report, inspect("play"));
        assert_eq!(report["waitCapacity"], 512);
        assert!(report["files"]["MapScript.galaxy"].is_object());
        let undo = invoke(&["--remove", "Source_UMS.SC2Map"]);
        assert!(
            undo.status.success(),
            "{}",
            String::from_utf8_lossy(&undo.stderr)
        );
        let clean = dir.join("check");
        archive::stage(&dir.join("Source_UMS_Clean.SC2Map"), &clean, &adapter).unwrap();
        let restored = index(&clean).unwrap();
        assert!(source.keys().eq(restored.keys()));
        assert!(compare(&source, &restored)
            .unwrap()
            .iter()
            .all(|(_, a, b)| a == b));
        let broken = dir.join("bad.zip");
        fs::write(&broken, b"not a zip").unwrap();
        let failed = invoke(&["--remove", "Source_UMS.SC2Map", "--backup", "bad.zip"]);
        assert!(!failed.status.success());
        assert!(!dir.join("Source_UMS_Clean_2.SC2Map").exists());
    }
}
