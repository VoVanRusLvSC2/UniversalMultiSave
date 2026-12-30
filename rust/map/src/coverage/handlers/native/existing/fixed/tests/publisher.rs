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
    let syntax = Syntax::parse(source).unwrap();
    let factory = source.find("MakeWindow(int width) {").unwrap();
    let spawn = source.find("Spawn(bool cond").unwrap();
    let register = source.find("Register()").unwrap();
    let create = source.find("DialogCreate(").unwrap();
    let publish = source.find("hud=DialogLastCreated()").unwrap() + 4;
    let calls = syntax
        .calls("")
        .filter(|c| c.start > factory && c.start < register && c.start != spawn && c.name != "if")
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
    let tree = json!({
        "errors":[],
        "functions":[[factory,spawn,"MakeWindow"],[spawn,register,"Spawn"]],
        "calls":calls,
        "widgets":{
            "assignmentAxes":[["hud",null,publish]],
            "windowEffects":[["hud",1,["DialogSetVisible"],[],[]]],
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
