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
