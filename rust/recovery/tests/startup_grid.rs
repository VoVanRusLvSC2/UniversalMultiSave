//! Both implicit cursors must be closed before a conditional dialog
//! can be retired independently of the following grid.
use std::path::Path;
use ums_recovery::{
    analysis::Analysis,
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

#[test]
fn conditional_grid_checks_zero_iterations_and_event_back_edges() {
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
    let mut reader = Analysis {
        frontend: &frontend,
        worker: &mut session,
        cache: &cache,
        policy: Policy::Memory,
    };
    let mut check = |source: &str| {
        let tree = reader.project_tree(source).unwrap();
        let recipes = reader
            .dialog_builders(source, &tree, &Default::default(), &Default::default())
            .unwrap();
        recipes["conditional"].get("panel").is_some()
    };
    let source = include_str!("fixtures/startup_grid.galaxy");
    assert!(check(source));
    for (old, new) in [
        (
            "DialogCreate(300,300",
            "int leak=DialogControlLastCreated(); DialogCreate(300,300",
        ),
        ("PlayerName(i)", "PlayerName(DialogControlLastCreated())"),
        ("x+=1;}", "Wait(1.0, c_timeGame); x+=1;}"),
        ("x+=1;}", "Opaque(choice); x+=1;}"),
        ("PlayerGroupAll()", "PlayerGroupSingle(2)"),
        ("TriggerLibs/CampaignLib", "External"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert!(!check(&changed), "unsafe handoff through {new}");
    }
}
