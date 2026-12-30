//! Exercise the real Recovery query rather than assembling synthetic links.
use super::*;
use ums_recovery::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
};

const START: &str = r#"
trigger startup;
int menu;
int[5] widgets;
void InitGlobals() {
    int i;
    menu = c_invalidDialogId;
    for (i=0;i<5;i+=1) { widgets[i] = c_invalidDialogControlId; }
}
bool Spawn(bool testConds, bool runActions) {
    if (!runActions) {return true;}
    DialogCreate(12,7,c_anchorCenter,0,0,false);
    menu = DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(), 20, 50, c_anchorCenter, 0, 0, StringExternal("a"), "icon.dds", c_triggerImageTypeNormal, false, Color(1,1,1), c_triggerBlendModeNormal);
    widgets[1] = DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(), 20, 50, c_anchorCenter, 0, 0, StringExternal("b"), ColorWithAlpha(0,0,0,0), false, 2.0);
    widgets[3] = DialogControlLastCreated();
    return true;
}
void Register() {
    startup = TriggerCreate("Spawn");
    TriggerAddEventMapInit(startup);
}
void Update() {
    DialogControlSetPosition(widgets[1],PlayerGroupAll(),c_anchorTop,4,0);
    libNtve_gf_SetDialogItemText(widgets[3],StringExternal("c"),PlayerGroupAll());
}
"#;

#[test]
fn loop_published_controls_require_an_unconditional_bounded_cursor() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let api = crate::coverage::frontend(&root).unwrap();
    let cache = Cache::default();
    let mut vm = Session::new(api.bundle("worker").unwrap(), false);
    let ast = Analysis {
        frontend: &api,
        worker: &mut vm,
        cache: &cache,
        policy: Policy::Memory,
    };
    let inspect = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let init = json!([["startup", "Spawn"]]);
        let imports = Names::new();
        let index = proof::Index::new(source, &tree, &init)?;
        let window = index.prove("menu", &[], &imports)?;
        let parents = BTreeMap::from([("menu".into(), window)]);
        let recipe = index.loop_family("widgets[i0]", 5, &parents, &imports, &json!({}))?;
        Some((recipe.parent, recipe.slots))
    };
    let source = r#"
trigger startup;
int menu;
int[5] widgets;
void InitGlobals() {
    int i;
    menu = c_invalidDialogId;
    for (i=0;i<5;i+=1) { widgets[i] = c_invalidDialogControlId; }
}
bool Spawn(bool testConds, bool runActions) {
    if (!runActions) {return true;}
    DialogCreate(12,7,c_anchorCenter,0,0,false);
    menu = DialogLastCreated();
    IntLoopBegin(1,3);
    for (; !IntLoopDone(); IntLoopStep()) {
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(), 20, 50, c_anchorCenter, 0, 0, StringExternal("a"), "icon.dds", c_triggerImageTypeNormal, false, Color(1,1,1), c_triggerBlendModeNormal);
        widgets[IntLoopCurrentDeprecated()] = DialogControlLastCreated();
    }
    IntLoopEnd();
    return true;
}
void Register() {
    startup = TriggerCreate("Spawn");
    TriggerAddEventMapInit(startup);
}
void Update() {DialogControlSetVisible(widgets[1],PlayerGroupAll(),true);}
"#;
    let (parent, slots) = inspect(source).unwrap();
    assert_eq!(parent, "menu");
    assert_eq!(slots.keys().copied().collect::<Vec<_>>(), [1, 2, 3]);
    for (find, change) in [
        ("IntLoopBegin(1,3)", "IntLoopBegin(1,5)"),
        (
            "IntLoopBegin(1,3)",
            "Wait(1.0, c_timeGame); IntLoopBegin(1,3)",
        ),
        ("IntLoopCurrentDeprecated()", "IntLoopCurrentDeprecated()+1"),
        ("IntLoopEnd();", ""),
        (
            "widgets[IntLoop",
            "if (testConds) {continue;} widgets[IntLoop",
        ),
        ("void Update() {", "void Update() {widgets[2] = 0;"),
        ("void Update() {", "void Update() {Unknown(widgets[1]);"),
        (
            "void Update() {",
            "void Update() {DialogControlDestroy(widgets[2]);",
        ),
    ] {
        assert!(inspect(&source.replace(find, change)).is_none(), "{change}");
    }
}

#[test]
fn mixed_cells_require_one_permanent_owner_and_literal_destinations() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let api = crate::coverage::frontend(&root).unwrap();
    let cache = Cache::default();
    let mut vm = Session::new(api.bundle("worker").unwrap(), false);
    let ast = Analysis {
        frontend: &api,
        worker: &mut vm,
        cache: &cache,
        policy: Policy::Memory,
    };
    let inspect = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let init = json!([["startup", "Spawn"]]);
        let imports = Names::new();
        let index = proof::Index::new(source, &tree, &init)?;
        let window = index.prove("menu", &[], &imports)?;
        let parents = BTreeMap::from([("menu".into(), window)]);
        index.children("widgets[i0]", 5, "menu", &parents, &imports, &json!({}))
    };
    assert_eq!(
        inspect(START),
        Some(BTreeMap::from([
            (1, "c_triggerControlTypeImage"),
            (3, "c_triggerControlTypeLabel")
        ]))
    );
    let models = START
        .replace(
            "    return true;\n}",
            r#"    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeUnitModel);
    libNtve_gf_SetDialogItemCamera(DialogControlLastCreated(),"camera",PlayerGroupAll());
    libNtve_gf_SetDialogItemUnitLink(DialogControlLastCreated(),kinds[1],PlayerGroupAll());
    widgets[2]=DialogControlLastCreated();
    return true;
}"#,
        )
        .replace("int menu;", "int menu; string[5] kinds;")
        .replace(
            "void Update() {",
            r#"void Update() {
        libNtve_gf_SetDialogItemCamera(widgets[2],"other",PlayerGroupSingle(2));
        libNtve_gf_SetDialogItemUnitLink(widgets[2],kinds[3],PlayerGroupSingle(1));"#,
        );
    assert_eq!(
        inspect(&models).unwrap()[&2],
        "c_triggerControlTypeUnitModel"
    );
    for (from, to) in [
        ("kinds[1],PlayerGroupAll()", "kinds[1],PlayerGroupSingle(1)"),
        (
            "Camera(DialogControlLastCreated()",
            "UnitLink(DialogControlLastCreated()",
        ),
        ("kinds[1],PlayerGroupAll()", "GetUnit(),PlayerGroupAll()"),
        ("Camera(widgets[2]", "Camera(widgets[1]"),
        ("widgets[2]=", "widgets[3]="),
        (
            "widgets[2]=DialogControlLastCreated();",
            "widgets[2]=DialogControlLastCreated(); Escape(DialogControlLastCreated());",
        ),
        ("void Update() {", "void Update() { Unknown(widgets[2]);"),
        (
            "void Update() {",
            "void Update() { DialogControlDestroy(widgets[2]);",
        ),
    ] {
        assert!(inspect(&models.replace(from, to)).is_none(), "{to}");
    }
    let lists = START.replace(
        "    return true;\n}",
        r#"    DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("alpha"));
    DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    widgets[4]=DialogControlLastCreated();
    return true;
}"#,
    );
    let kinds = inspect(&lists).expect("mixed labels, images and pull-downs");
    assert_eq!(kinds[&4], "c_triggerControlTypePulldown");
    assert!(inspect(&lists.replace(
        "c_triggerControlTypePulldown",
        "c_triggerControlTypeListBox"
    ))
    .is_some());
    for changed in [
        lists.replace("void Update() {", "void Update() { Escape(widgets[4]);"),
        lists.replace("widgets[4]=", "widgets[1]="),
        lists.replace("widgets[4]=", "if (optional) widgets[4]="),
        lists.replace("widgets[4]=", "Wait(1.0,0); widgets[4]="),
        lists.replace(
            "void Update() {",
            "void Update() { DialogControlGetSelectedItem(widgets[1],1);",
        ),
    ] {
        assert!(inspect(&changed).is_none());
    }
    let aligned=START.replace("int menu;","int[5] menu;")
        .replace("menu = c_invalidDialogId;","menu[0] = c_invalidDialogId;")
        .replace("menu = DialogLastCreated();","menu[1] = DialogLastCreated();")
        .replace("    libNtve_gf_CreateDialogItemLabel", "    DialogCreate(1,2,c_anchorCenter,0,0,true);\n    menu[3]=DialogLastCreated();\n    libNtve_gf_CreateDialogItemLabel");
    let same_axis = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let init = json!([["startup", "Spawn"]]);
        let imports = Names::new();
        let index = proof::Index::new(source, &tree, &init)?;
        let window = index.prove("menu[i0]", &[5], &imports)?;
        let parents = BTreeMap::from([("menu[i0]".into(), window)]);
        index.children("widgets[i0]", 5, "menu[i0]", &parents, &imports, &json!({}))
    };
    assert!(same_axis(&aligned).is_some());
    assert!(same_axis(&aligned.replace("menu[3]=", "menu[4]=")).is_none());
    assert!(same_axis(&aligned.replace("menu[1] =", "menu[2] =")).is_none());
    assert!(same_axis(&aligned.replace(
        "menu[3]=DialogLastCreated();",
        "menu[3]=DialogLastCreated(); OpaqueFactory();"
    ))
    .is_none());
    for changed in [
        START.replace("widgets[3] =", "widgets[1] ="),
        START.replace("widgets[3] =", "widgets[5] ="),
        START.replace("widgets[3] =", "Wait(1.0, c_timeGame); widgets[3] ="),
        START.replace("widgets[3] =", "OpaqueCall(); widgets[3] ="),
        START.replace(
            "void Update() {",
            "void Update() { DialogControlDestroy(widgets[1]);",
        ),
        START.replace(
            "void Update() {",
            "void Update() { widgets[1] = widgets[3];",
        ),
        START.replace("void Update() {", "void Update() { Unexpected(widgets[3]);"),
    ] {
        assert!(
            inspect(&changed).is_none(),
            "unexpected proof for {changed}"
        );
    }

    let source = START.split("void Update()").next().unwrap();
    let before = source
        .split("    libNtve_gf_CreateDialogItemImage")
        .next()
        .unwrap();
    let source = format!(
        r#"{before}
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeSlider);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),20,6);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
    libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),12.0,PlayerGroupAll());
    widgets[4]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),12,6,c_anchorTop,0,0,StringExternal("a"),StringExternal("b"),"");
    widgets[2]=DialogControlLastCreated();
    return true;
}}
trigger click;
trigger changed;
bool Click(bool testConds,bool runActions){{return EventDialogControl()==widgets[2];}}
bool Changed(bool testConds,bool runActions){{return EventDialogControl()==widgets[4];}}
void Register(){{
    startup=TriggerCreate("Spawn");
    TriggerAddEventMapInit(startup);
    click=TriggerCreate("Click");
    changed=TriggerCreate("Changed");
    TriggerAddEventDialogControl(click,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
    TriggerAddEventDialogControl(changed,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeValueChanged);
}}"#
    );
    let triggers = json!({"fixed":[["click","Click"],["changed","Changed"]],"report":[
        "Supported\ttrigger\tclick\tSingle startup binding Click, TriggerAddEventDialogControl.",
        "Supported\ttrigger\tchanged\tSingle startup binding Changed, TriggerAddEventDialogControl."
    ]});
    let lists_and_buttons = source
        .replace("c_triggerControlTypeSlider", "c_triggerControlTypePulldown")
        .replace("c_triggerControlEventTypeValueChanged", "c_triggerControlEventTypeSelectionChanged")
        .replace("return EventDialogControl()==widgets[4];",
            "return (EventDialogControl()==widgets[4]) || (widgets[2]==EventDialogControl());")
        .replace("TriggerAddEventDialogControl(changed,", "TriggerAddEventDialogControl(changed,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);\n    TriggerAddEventDialogControl(changed,");
    let lists_and_buttons = lists_and_buttons
        .lines()
        .filter(|s| !s.contains("libNtve_gf_SetDialogItem"))
        .collect::<Vec<_>>()
        .join("\n");
    let dual = |s: &str| {
        let tree = ast.project_tree(s).unwrap();
        let init = json!([["startup", "Spawn"]]);
        let imports = Names::new();
        let index = proof::Index::new(s, &tree, &init)?;
        let window = index.prove("menu", &[], &imports)?;
        let parents = BTreeMap::from([("menu".into(), window)]);
        let mut dual_triggers = triggers.clone();
        dual_triggers["report"][1]=json!("Supported\ttrigger\tchanged\tSingle startup binding Changed, TriggerAddEventDialogControl, TriggerAddEventDialogControl.");
        index.children("widgets[i0]", 5, "menu", &parents, &imports, &dual_triggers)
    };
    assert!(dual(&lists_and_buttons).is_some());
    assert!(dual(&lists_and_buttons.replace(
        "c_triggerControlEventTypeSelectionChanged",
        "c_triggerControlEventTypeClick"
    ))
    .is_none());
    assert!(dual(&lists_and_buttons.replace(
        "widgets[2]==EventDialogControl()",
        "widgets[3]==EventDialogControl()"
    ))
    .is_none());
    let events = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let init = json!([["startup", "Spawn"]]);
        let imports = Names::new();
        let index = proof::Index::new(source, &tree, &init)?;
        let window = index.prove("menu", &[], &imports)?;
        let parents = BTreeMap::from([("menu".into(), window)]);
        index.children("widgets[i0]", 5, "menu", &parents, &imports, &triggers)
    };
    assert_eq!(
        events(&source),
        Some(BTreeMap::from([
            (2, "c_triggerControlTypeButton"),
            (4, "c_triggerControlTypeSlider")
        ]))
    );
    for changed in [
        source.replace(
            "c_triggerControlEventTypeClick",
            "c_triggerControlEventTypeValueChanged",
        ),
        source.replace(
            "c_triggerControlEventTypeValueChanged",
            "c_triggerControlEventTypeClick",
        ),
        source.replace(
            "click,c_playerAny,c_invalidDialogControlId",
            "click,c_playerAny,widgets[2]",
        ),
        source.replace("widgets[2];", "widgets[1];"),
        source.replace(
            "libNtve_gf_SetDialogItemMaximumValue",
            "ReadFromOpaqueLibrary",
        ),
    ] {
        assert!(
            events(&changed).is_none(),
            "unexpected event proof for {changed}"
        );
    }
}

#[test]
fn literal_buttons_bind_each_window_and_reject_uncertain_owners() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let api = crate::coverage::frontend(&root).unwrap();
    let cache = Cache::default();
    let mut vm = Session::new(api.bundle("worker").unwrap(), false);
    let ast = Analysis {
        frontend: &api,
        worker: &mut vm,
        cache: &cache,
        policy: Policy::Memory,
    };
    let source = r#"
trigger startup;
int left;
int right;
int[6] widgets;
void InitGlobals(){
    int i;
    for (i=0;i<6;i+=1) {widgets[i] = c_invalidDialogControlId;}
}
void Window(){
    DialogCreate(1,2,c_anchorCenter,0,0,true);
}
bool Spawn(bool testConds,bool runActions){
    if (!runActions) {return true;}
    Window();
    left = DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),5,10,c_anchorCenter,0,0,StringExternal("a"),StringExternal("b"),"");
    libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"a.dds",PlayerGroupAll());
    widgets[4] = DialogControlLastCreated();
    DialogCreate(4,5,c_anchorCenter,0,0,true);
    right = DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),6,20,c_anchorCenter,0,0,StringExternal("c"),StringExternal("d"),"");
    widgets[1] = DialogControlLastCreated();
    return true;
}
void Register(){
    startup = TriggerCreate("Spawn");
    TriggerAddEventMapInit(startup);
}
void Change(){
    DialogControlFadeTransparency(widgets[4],PlayerGroupAll(),1.0,0.0);
    DialogControlSetVisible(widgets[1],PlayerGroupAll(),true);
}
"#;
    let inspect = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let init = json!([["startup", "Spawn"]]);
        let index = proof::Index::new(source, &tree, &init)?;
        index.indexed_buttons(
            "widgets[i0]",
            6,
            &BTreeMap::new(),
            |n, h| matches!(n, "left" | "right") && h == "Spawn",
            &Names::new(),
            &json!({}),
        )
    };
    assert_eq!(
        inspect(source),
        Some(BTreeMap::from([(1, "right".into()), (4, "left".into())]))
    );
    for (old, new) in [
        ("widgets[1] =", "widgets[4] ="),
        ("widgets[1] =", "widgets[6] ="),
        ("widgets[4],", "widgets[3],"),
        ("widgets[4],", "widgets[who],"),
        ("right = DialogLastCreated", "unbound = DialogLastCreated"),
        ("right = DialogLastCreated", "left = DialogLastCreated"),
        (
            "right = DialogLastCreated();",
            "right = DialogLastCreated(); Wait(1.0,c_timeGame);",
        ),
        (
            "right = DialogLastCreated();",
            "right = DialogLastCreated(); UnknownAction();",
        ),
        ("DialogControlSetVisible", "Untracked"),
    ] {
        assert_eq!(inspect(&source.replace(old, new)), None, "{new}");
    }
}
