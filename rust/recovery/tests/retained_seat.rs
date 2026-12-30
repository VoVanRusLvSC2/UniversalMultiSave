//! Retained dialogs may have seat-local visibility before their first child.
//! The next dialog and the next control replace different implicit handles.
use std::path::Path;
use ums_galaxy::inventory::dialog_projection;
use ums_recovery::{
    frontend::Frontend,
    query::{Cache, Policy, Session},
    Scalar,
};

#[test]
fn visibility_loop_requires_fresh_cursors_on_every_path() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let read = |name: &str| std::fs::read_to_string(root.join("catalog").join(name)).unwrap();
    let frontend = Frontend::load(
        &root.join("frontend/recovery"),
        &read("sdk_types.json"),
        &read("signatures.json"),
    )
    .unwrap();
    let cache = Cache::default();
    let mut session = Session::new(frontend.bundle("worker").unwrap(), false);
    let mut eligible = |source: &str, imports: &[&str]| {
        let Scalar::Text(raw) = session
            .analyze(
                &cache,
                Policy::Memory,
                "umsDialogBuilders",
                &[Scalar::Text(source.to_owned()), Scalar::Boolean(true)],
            )
            .unwrap()
        else {
            panic!("Missing constructor projection")
        };
        let names = imports.iter().map(|s| s.to_string()).collect();
        let data = dialog_projection::normalize(&raw, &names, false, false).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&data).unwrap();
        parsed["retained"]["panel"] == serde_json::json!(["Setup", 1, ["pin"], "presence"])
    };
    let source = include_str!("fixtures/retained_seat.galaxy");
    assert!(eligible(source, &[]));
    for name in [
        "Active",
        "PlayerStatus",
        "PlayerGroupSingle",
        "DialogCreate",
    ] {
        assert!(!eligible(source, &[name]));
    }
    for (from, to) in [
        (
            "DialogCreate(300,600",
            "i2=DialogLastCreated(); DialogCreate(300,600",
        ),
        (
            "other=DialogLastCreated();",
            "other=DialogControlLastCreated();",
        ),
        ("if(Active(i))", "if(DialogControlLastCreated()==i)"),
        (
            "PlayerStatus(p)",
            "PlayerStatus(DialogControlLastCreated())",
        ),
        ("PlayerGroupSingle(i)", "PlayerGroupSingle(2)"),
        ("i<=8; i+=1", "i<=20; i+=1"),
        (
            "pin=DialogControlLastCreated();",
            "Wait(1.0,c_timeGame); pin=DialogControlLastCreated();",
        ),
        (
            "other=DialogLastCreated();",
            "other=DialogLastCreated(); Wait(1.0,c_timeGame);",
        ),
        (
            "i2=DialogControlLastCreated();",
            "pin=DialogControlLastCreated();",
        ),
        ("libNtve_gf_CreateDialogItemLabel(", "Opaque("),
    ] {
        let bad = source.replace(from, to);
        assert_ne!(bad, source);
        assert!(!eligible(&bad, &[]), "unsafe handoff through {to}");
    }
}
