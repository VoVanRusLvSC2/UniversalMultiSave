use super::{json, proof, BTreeMap, Names, Phase, Plan, Syntax, Window};

const SOURCE: &str = r#"
trigger boot;
trigger tick;
int panel;
int stats;
void BuildParent() {
    DialogCreate(1,2,0,0,0,true);
    panel=DialogLastCreated();
}
void BuildStats() {
    DialogCreate(2,3,0,0,0,true);
    stats=DialogLastCreated();
    DialogSetPositionRelative(DialogLastCreated(),1,panel,2,0,0);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    TriggerExecute(tick,false,false);
}
bool OnTick(bool test,bool act) {
    libNtve_gf_SetDialogItemText(label,IntToText(3),PlayerGroupSingle(1));
    return true;
}
bool Start(bool test,bool act) {
    if (!act) {return true;}
    BuildParent();
    BuildStats();
    Wait(0.1,0);
    return true;
}
void Register() {
    tick=TriggerCreate("OnTick");
    boot=TriggerCreate("Start");
    TriggerAddEventMapInit(boot);
}
"#;

fn resolve(source: &str) -> Option<Window> {
    let syntax = Syntax::parse(source).unwrap();
    let mut calls = vec![];
    let mut functions = vec![];
    for (i, name) in ["BuildParent", "BuildStats", "OnTick", "Start", "Register"]
        .iter()
        .enumerate()
    {
        let start = source.find(&format!("{name}(")).unwrap();
        let end = start + source[start..].find("\n}").unwrap() + 2;
        functions.push(json!([start, end, name]));
        calls.extend(
            syntax
                .calls("")
                .filter(|c| start < c.start && c.start < end && c.name != "if")
                .map(|c| json!([c.start, c.end, i, c.name, c.spans.len()])),
        );
    }
    let first = source.find("DialogCreate(").unwrap();
    let second = source.find("DialogCreate(2").unwrap();
    let getter =
        |name: &str| source.find(&format!("{name}=DialogLastCreated()")).unwrap() + name.len() + 1;
    let escapes: Vec<_> = if source.contains("DialogSetPositionRelative(stats,") {
        vec!["DialogSetPositionRelative"]
    } else {
        vec![]
    };
    let tree = json!({
        "errors":[], "functions":functions, "calls":calls,
        "widgets":{
            "assignmentAxes":[["panel",null,getter("panel")],["stats",null,getter("stats")]],
            "windowEffects":[["panel",1,[],[],["DialogSetPositionRelative"]],["stats",1,[],[],escapes]],
            "widgetOwners":[["panel","Dialog",format!("#{first}")],["stats","Dialog",format!("#{second}")]]
        }
    });
    let boot = json!([["boot", "Start"]]);
    let mut index = proof::Index::new(source, &tree, &boot)?;
    let imports = Names::new();
    let parent = index.prove("panel", &[], &imports)?;
    assert!(index
        .relative("stats", &BTreeMap::new(), &imports)
        .is_none());
    index.relative(
        "stats",
        &BTreeMap::from([("panel".into(), parent)]),
        &imports,
    )
}

#[test]
fn earlier_parent_and_detached_text_refresh_keep_the_original_layout() {
    let window = resolve(SOURCE).unwrap();
    assert_eq!(window.anchor.as_deref(), Some("panel"));
    let mut out = super::Output::default();
    let plan = Plan::default();
    window
        .capture(
            &plan.row("stats", "Dialog", vec![], Phase::Save).unwrap(),
            &mut out,
        )
        .unwrap();
    let id = ums_galaxy::keys::binding_key("panel", "Dialog");
    let edge = format!(r#"UMSF50_Relative(k,stats,"{id}",panel,"#);
    assert!(out.code.contains(&format!("{edge}0)")));
    assert!(out.checks.join("\n").contains(&format!("{edge}1)")));
    let restore = window.restore(&plan.row("stats", "Dialog", vec![], Phase::Restore).unwrap());
    assert!(restore.contains(&format!("UMSF49_VerifyWindow(k,stats) || !{edge}2)")));
    assert!(resolve(&SOURCE.replace("TriggerExecute(tick,false,false);", "")).is_some());
    assert!(resolve(&SOURCE.replace(
        "DialogSetPositionRelative(DialogLastCreated(),",
        "DialogSetPositionRelative(stats,"
    ))
    .is_some());
}

#[test]
fn uncertain_parent_order_and_refresh_side_effects_stay_partial() {
    for (from, to) in [
        (
            "BuildParent();\n    BuildStats();",
            "BuildStats(); BuildParent();",
        ),
        ("BuildStats();", "if (act) BuildStats();"),
        ("BuildParent();", "BuildParent(); BuildParent();"),
        ("1,panel,2", "1,alias,2"),
        ("1,panel,2", "1,panel+1,2"),
        ("1,panel,2", "1,stats,2"),
        ("BuildStats() {", "BuildStats() { int panel;"),
        (
            "DialogSetVisible(",
            "DialogSetPositionRelative(DialogLastCreated(),3,panel,4,0,0); DialogSetVisible(",
        ),
        (
            "DialogSetPositionRelative(",
            "if (option) DialogSetPositionRelative(",
        ),
        (
            "DialogSetVisible(",
            "DialogSetPosition(stats,1,2,3); DialogSetVisible(",
        ),
        (
            "TriggerExecute(tick,false,false);",
            "TriggerExecute(tick,false,true);",
        ),
        ("IntToText(3)", "HiddenUpdate()"),
        (
            "libNtve_gf_SetDialogItemText",
            "Wait(1.0,0); libNtve_gf_SetDialogItemText",
        ),
        (
            "libNtve_gf_SetDialogItemText",
            "DialogDestroy(DialogLastCreated()); libNtve_gf_SetDialogItemText",
        ),
    ] {
        assert!(resolve(&SOURCE.replace(from, to)).is_none(), "{to}");
    }
}
