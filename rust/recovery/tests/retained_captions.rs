//! Recovery must not publish standalone placeholder captions.
use std::path::Path;
use ums_galaxy::inventory::dialog_projection;
use ums_recovery::{
    frontend::Frontend,
    query::{Cache, Policy, Session},
    Scalar,
};

#[test]
fn captions_require_a_complete_retained_family() {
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
    let mut projection = |source: &str, imports: &[&str], hide: bool| {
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
        let data = dialog_projection::normalize(&raw, &names, hide, false).unwrap();
        serde_json::from_str::<serde_json::Value>(&data).unwrap()
    };
    let input = include_str!("fixtures/retained_captions.galaxy").replace("\r\n", "\n");
    let source = input.as_str();
    let plan = projection(source, &[], true);
    assert_eq!(
        plan["retained"]["panel"],
        serde_json::json!(["Setup", 1, ["first", "second"]])
    );
    for id in ["first", "second"] {
        let recipe = plan["children"][id][1].as_str().unwrap();
        assert!(recipe.contains("StringToText(\"\")"));
        assert!(!recipe.contains("amount"));
    }
    assert!(plan["children"]["first"][1]
        .as_str()
        .unwrap()
        .contains("DialogControlSetEnabled"));
    let mixed = source.replacen("IntToText(amount)", "StringToText(\"fixed\")", 1);
    let combined = projection(&mixed, &[], true);
    assert_eq!(combined["retained"], plan["retained"]);
    assert!(combined["children"]["first"][1]
        .as_str()
        .unwrap()
        .contains("fixed"));
    assert_eq!(combined["children"]["second"], plan["children"]["second"]);
    // Reject the dynamic recipe if an include can publish its static sibling.
    let conflict = projection(&mixed, &["first"], true);
    assert!(conflict["retained"]["panel"].is_null());
    assert!(conflict["children"]["second"].is_null());

    let rejected = |plan: serde_json::Value| {
        assert!(plan["retained"]["panel"].is_null());
        for id in ["first", "second"] {
            assert!(plan["children"][id].is_null(), "{id} leaked");
        }
    };
    rejected(projection(source, &[], false));
    for name in ["panel", "second", "c_invalidDialogControlId"] {
        rejected(projection(source, &[name], true));
    }
    for (from, to) in [
        ("bool run", "int amount"),
        ("int amount;", "fixed amount;"),
        ("IntToText(amount)", "Opaque(amount)"),
        ("IntToText(amount)", "IntToText(amount+1)"),
        (
            "int amount;",
            "int amount; text IntToText(int n){return StringToText(\"x\");}",
        ),
        (
            "first=DialogControlLastCreated();",
            "Wait(1.0,c_timeGame); first=DialogControlLastCreated();",
        ),
        ("DialogControlSetEnabled", "OtherSetter"),
        (
            "PlayerGroupAll(),false);\n    libNtve_gf_SetDialogItemBackgroundVisible",
            "PlayerGroupSingle(2),false);\n    libNtve_gf_SetDialogItemBackgroundVisible",
        ),
        (
            "return true;",
            "Observe(DialogControlLastCreated()); return true;",
        ),
    ] {
        let bad = source.replace(from, to);
        assert_ne!(bad, source);
        rejected(projection(&bad, &[], true));
    }
}

// Execute the actual history, property codec and preflight bodies with an
// in-memory engine boundary for historical labels and projected buttons.
#[test]
fn archived_labels_restore_the_saved_seat_text() {
    use rquickjs::{CatchResultExt, Context, Runtime};
    let mut script = String::new();
    for (source, names) in [
        (
            include_str!("../../../src/ums_scenario/galaxy/FamilyHistory50.galaxy"),
            &["UMSF50_OldChild"][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/GraphControl49.galaxy"),
            &[
                "UMSF49_CheckJournal",
                "UMSF49_FadeMatches",
                "UMSF50_SeatPayload",
                "UMSF50_SeatProperties",
                "UMSF49_SeatRecord",
                "UMSF49_GraphControl",
            ][..],
        ),
        (
            include_str!("../../../src/mod/tracked/ControlProperties.galaxy"),
            &["UMSX_ControlPayload", "UMSX_Properties"][..],
        ),
    ] {
        let source = source.replace("\r\n", "\n");
        for name in names {
            let start = source
                .lines()
                .find(|line| {
                    !line.starts_with(' ')
                        && line
                            .split_whitespace()
                            .nth(1)
                            .is_some_and(|s| s.starts_with(&format!("{name}(")))
                })
                .unwrap();
            let args = start.split_once('(').unwrap().1.split_once(')').unwrap().0;
            let params = args
                .split(',')
                .map(|arg| arg.split_whitespace().last().unwrap())
                .collect::<Vec<_>>()
                .join(",");
            let mut body = source
                .split_once(start)
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0
                .to_owned();
            for ty in ["string", "bool", "fixed", "int"] {
                body = body.replace(&format!("    {ty} "), "    let ");
            }
            body = body.replace("let issue;", "let issue=\"\";");
            script.push_str(&format!("function {name}({params}) {{{body}\n}}\n"));
        }
    }
    script.push_str(include_str!("retained_captions.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
