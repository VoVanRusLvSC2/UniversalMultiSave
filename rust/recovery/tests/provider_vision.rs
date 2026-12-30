//! Provider-only toggles bypass the map observer. The linked proof and
//! producer proof deliberately make different claims about those calls.
use std::path::Path;
use ums_recovery::{
    analysis::Analysis,
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

#[test]
fn the_map_may_toggle_but_only_the_provider_can_publish_by_player() {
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
    let provider = "revealer[7] eyes; void Init(int n) {
        VisRevealerCreate(n,RegionFromId(14));
        eyes[n]=VisRevealerLastCreated();
    }";
    let linked = format!("{provider} void Click(int p) {{ VisRevealerEnable(eyes[p],false); }}");
    assert_eq!(
        reader.vision_origin(provider, "eyes", &[14], true).unwrap(),
        Some(14)
    );
    assert_eq!(
        reader.player_vision(&linked, "eyes", &[14]).unwrap(),
        Some(14)
    );
    assert_eq!(
        reader.vision_origin(&linked, "eyes", &[14], true).unwrap(),
        None
    );
    for broken in [
        provider.replace("eyes[n]", "eyes[1]"),
        provider.replace("eyes[n]", "Wait(1.0,1); eyes[n]"),
        provider.replace("RegionFromId(14)", "RegionFromId(15)"),
        format!("{provider} void Break() {{ Escape(eyes[1]); }}"),
        format!("{provider} void Break() {{ VisRevealerDestroy(eyes[1]); }}"),
        format!("{provider} region RegionFromId(int x) {{ return null; }}"),
    ] {
        assert_eq!(
            reader.vision_origin(&broken, "eyes", &[14], true).unwrap(),
            None,
            "{broken}"
        );
    }
}
