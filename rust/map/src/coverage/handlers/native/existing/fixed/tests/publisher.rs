use super::{proof, Names, Syntax};
use serde_json::json;

const SOURCE: &str = r#"
trigger startup;
int hud;
void MakeWindow(int width);
void MakeWindow(int width) {
    DialogCreate(width,20,c_anchorCenter,0,0,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    hud=DialogLastCreated();
}
bool Spawn(bool cond,bool act) {
    if (!act) {return true;}
    MakeWindow(23);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    return true;
}
void Register() {
    startup=TriggerCreate("Spawn");
    TriggerAddEventMapInit(startup);
}"#;

// Keep offsets and call arities aligned when changing the shape of either
// frame. Recovery's function spans start at the function name.
fn accepted(source: &str) -> bool {
    with_consumers(source, &[], &[])
}

fn with_consumers(source: &str, helpers: &[&str], consumers: &[&str]) -> bool {
    let syntax = Syntax::parse(source).unwrap();
    let factory = source.find("MakeWindow(int width) {").unwrap();
    let spawn = source.find("Spawn(bool cond").unwrap();
    let register = source.find("Register()").unwrap();
    let create = source.find("DialogCreate(").unwrap();
    let publish = source.find("hud=DialogLastCreated()").unwrap() + 4;
    let mut calls = syntax
        .calls("")
        .filter(|c| {
            // Syntax::calls matches any name before a parenthesis. Recovery
            // only publishes CallExpressions, never control-flow keywords.
            c.start > factory
                && c.start < register
                && c.start != spawn
                && !matches!(c.name, "if" | "while" | "for" | "switch")
        })
        .map(|c| {
            json!([
                c.start,
                c.end,
                usize::from(c.start > spawn),
                c.name,
                c.spans.len()
            ])
        })
        .collect::<Vec<_>>();
    let mut functions = vec![
        json!([factory, spawn, "MakeWindow"]),
        json!([spawn, register, "Spawn"]),
    ];
    for (i, &helper) in helpers.iter().enumerate() {
        let start = source.rfind(&format!("void {helper}(")).unwrap() + 5;
        let end = source[start..].find("\n}").unwrap() + start + 2;
        functions.push(json!([start, end, helper]));
        calls.extend(
            syntax
                .calls("")
                .filter(|c| start < c.start && c.start < end && c.name != "if")
                .map(|c| json!([c.start, c.end, i + 2, c.name, c.spans.len()])),
        );
    }
    let tree = json!({
        "errors":[],
        "functions":functions,
        "calls":calls,
        "widgets":{
            "assignmentAxes":[["hud",null,publish]],
            "windowEffects":[["hud",1,["DialogSetVisible"],[],consumers]],
            "widgetOwners":[["hud","Dialog",format!("#{create}")]]
        }
    });
    let initializers = json!([["startup", "Spawn"]]);
    proof::Index::new(source, &tree, &initializers)
        .and_then(|index| index.prove("hud", &[], &Names::new()))
        .is_some()
}

#[test]
fn single_void_publisher_and_caller_cursor_are_resolved() {
    assert!(accepted(SOURCE));
    assert!(accepted(&SOURCE.replace("void MakeWindow(int width);", "")));
}

#[test]
fn mouse_capture_setter_cannot_publish_or_replace_a_window() {
    let tail =
        "libNtve_gf_SetDialogItemAcceptMouse(DialogControlLastCreated(),false,PlayerGroupAll());";
    let source = SOURCE.replace(
        "hud=DialogLastCreated();",
        &format!("hud=DialogLastCreated(); {tail}"),
    );
    assert!(accepted(&source));
    assert!(!accepted(
        &source.replace(",false,PlayerGroupAll()", ",PlayerGroupAll()")
    ));
    assert!(!accepted(
        &source.replace("DialogControlLastCreated()", "Unknown()")
    ));
    assert!(!accepted(
        &source.replace("DialogControlLastCreated()", "CreateAnother()")
    ));
}

#[test]
fn nested_control_decoration_cannot_escape_or_replace_the_dialog() {
    let source = SOURCE.replace(
        "hud=DialogLastCreated();",
        "hud=DialogLastCreated(); while (more) { DrawChild(); }",
    ) + "\nvoid DrawChild() { DialogControlCreate(DialogLastCreated(),1);\n}";
    let check = |s: &str| with_consumers(s, &["DrawChild"], &[]);
    assert!(check(&source));
    for call in [
        "DialogCreate(10,10,0,0,0,true);",
        "Store(DialogLastCreated());",
        "Wait(1.0,0);",
        "DialogSetPositionRelative(DialogLastCreated(),0,other,1,1,1);",
    ] {
        assert!(!check(
            &source.replace("DialogControlCreate(DialogLastCreated(),1);", call)
        ));
    }
    assert!(!check(&source.replace(
        "hud=DialogLastCreated();",
        "if (opt) hud=DialogLastCreated();"
    )));
}

#[test]
fn anchor_is_a_borrow_only_in_the_relative_parent_slot() {
    let check = |action: &str| {
        let source = SOURCE.replace("MakeWindow(23);", &format!("MakeWindow(23); {action}"));
        with_consumers(&source, &[], &["DialogSetPositionRelative"])
    };
    assert!(check(
        "DialogSetPositionRelative(GetPage(2,3),0,hud,1,2,3);"
    ));
    assert!(!check("DialogSetPositionRelative(hud,0,other,1,2,3);"));
    assert!(!check("DialogSetPositionRelative(hud,0,hud,1,2,3);"));
    assert!(!check(
        "DialogSetPositionRelative(other,0,Store(hud),1,2,3);"
    ));
    assert!(!check("DialogSetPositionRelative(other,0,hud,1,2);"));
    assert!(!check(""));
}

#[test]
fn retained_hide_and_forwarded_parent_need_independent_proofs() {
    let source = SOURCE.replace(
        "MakeWindow(23);",
        "MakeWindow(23); BuildButtons(hud,3); UMSL47_HideDialog(hud);",
    ) + "\nvoid BuildButtons(int p,int n) { DialogControlCreate(p,n);\n}\n"
        + include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/ums_scenario/galaxy/RetainDialog.galaxy"
        ));
    let methods = ["BuildButtons", "UMSL47_HideDialog"];
    let check = |s: &str| with_consumers(s, &methods, &methods);
    assert!(check(&source));
    assert!(!check(&source.replace("handleId>0", "handleId>1")));
    assert!(!check(&source.replace(
        "DialogControlCreate(p,n);",
        "DialogControlCreate(p,n); Store(DialogLastCreated());"
    )));
    assert!(!check(
        &source.replace("BuildButtons(hud,3)", "BuildButtons(3,hud)")
    ));
    assert!(!check(&source.replace(
        "DialogControlCreate(p,n);",
        "DialogControlCreate(p,n); Store(p);"
    )));
}

#[test]
fn conditional_or_escaping_publisher_stays_partial() {
    for invocation in [
        "if (cond) MakeWindow(23);",
        "if (cond) { MakeWindow(23); }",
        "if (cond) { return false; } MakeWindow(23);",
        "Wait(0.1,0); MakeWindow(23);",
        "MakeWindow(23); MakeWindow(42);",
        "MakeWindow(23); Escape(MakeWindow);",
        "MakeWindow(23); TriggerCreate(\"MakeWindow\");",
        "MakeWindow(23); DialogSetPositionRelative(DialogLastCreated(),0,other,1,1,1);",
    ] {
        assert!(
            !accepted(&SOURCE.replace("MakeWindow(23);", invocation)),
            "{invocation}"
        );
    }
    for change in [
        SOURCE.replace("void MakeWindow", "int MakeWindow"),
        SOURCE.replace(
            "hud=DialogLastCreated();",
            "Wait(0.1,0); hud=DialogLastCreated();",
        ),
        SOURCE.replace("DialogCreate(width", "if (width>0) DialogCreate(width"),
        SOURCE.replace(
            "DialogCreate(width",
            "DialogCreate(1,2,0,0,0,false); DialogCreate(width",
        ),
    ] {
        assert!(!accepted(&change), "{change}");
    }
}
