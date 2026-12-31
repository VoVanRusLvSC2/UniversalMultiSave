use std::path::Path;
use ums_recovery::{
    analysis::Analysis,
    frontend::Frontend,
    query::{Cache, Policy, Session},
};

#[test]
fn only_the_unique_child_of_a_proven_publisher_can_be_rebound() {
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
    let map = "void Map() { DialogDestroyAll(); Publish(); }";
    let source = include_str!("fixtures/provider_caption.galaxy");
    let mut collect = |provider: &str| {
        let linked = format!("{map}\n{provider}");
        let mut rows = reader
            .provider_windows(&linked, map, &["hud.panel".into(), "hud.caption".into()])
            .unwrap();
        assert_eq!(rows.len(), 1);
        rows.pop().unwrap().6
    };
    let valid = collect(source);
    assert_eq!(valid.len(), 1);
    assert_eq!(valid[0].0, "hud.caption");
    assert_eq!(valid[0].5, "\"edge.dds\"");
    for extra in [
        "DialogControlDestroy(hud.caption);",
        "Use(hud.caption);",
        "hud.caption=DialogControlLastCreated();",
    ] {
        assert!(collect(&format!("{source} void Test(){{{extra}}}")).is_empty());
    }
    assert!(
        collect(&source.replace("SetDialogItemBorderImage", "SetDialogItemTooltip")).is_empty()
    );
    assert!(collect(&source.replace("DialogLastCreated(),80", "other,80")).is_empty());
}

#[test]
fn restore_published_and_retired_captions() {
    use rquickjs::{CatchResultExt, Context, Runtime};
    let mut source = include_str!("../../../src/ums_scenario/galaxy/ProviderCaption56.galaxy")
        .replace("@field", "hud.caption")
        .replace("@key", "Test")
        .replace("@width", "300")
        .replace("@height", "90")
        .replace("@anchor", "2")
        .replace("@modal", "true")
        .replace("@caption", "'initial'")
        .replace("@panel", "300,90,2,0,0,true")
        .replace("@args", "80,20,2,0,-1,'initial',0,false,1.0")
        .replace("@style", "'Caption'")
        .replace("@border", "")
        .replace("void UMSP", "function UMSP")
        .replace("bool UMSP", "function UMSP")
        .replace("int UMSP", "function UMSP")
        .replace("(int ", "(")
        .replace(",int ", ",");
    for ty in ["string ", "playergroup ", "bool ", "int "] {
        source = source.replace(ty, "let ");
    }
    source.push_str(include_str!("provider_caption.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(source).catch(&ctx).unwrap());
}
