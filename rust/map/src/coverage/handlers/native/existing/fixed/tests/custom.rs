//! Use the real Recovery AST. Names are intentionally unrelated to any map.
use super::*;
use ums_recovery::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
};

const SOURCE: &str = r#"
struct Controls {
    int[7] filters;
    int search;
    int panel;
    int slider;
};
Controls gv_ui;
int[2] gv_windows;
trigger host;
trigger setup;
trigger listen;
void InitGlobals() {
    int i;
    for(i=0;i<7;i+=1){gv_ui.filters[i]=c_invalidDialogControlId;}
    gv_ui.search=c_invalidDialogControlId;
    gv_ui.panel=c_invalidDialogControlId;
    gv_ui.slider=c_invalidDialogControlId;
    for(i=0;i<2;i+=1){gv_windows[i]=c_invalidDialogId;}
}
void Group(int hostId,fixed w,fixed h,int anchor,fixed x,fixed y){
    DialogControlCreate(hostId,c_triggerControlTypePanel);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),anchor,FixedToInt(x),FixedToInt(y));
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),FixedToInt(w),FixedToInt(h));
}
void Add(int kind,int owner,int group,fixed w,fixed h,int side,int place,fixed x,fixed y){
    DialogControlCreate(owner,kind);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,20,20);
    if((group>0)&&(group!=DialogControlLastCreated())){}else{
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),side,FixedToInt(x),FixedToInt(y));
    }
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),FixedToInt(w),FixedToInt(h));
}
bool Host(bool test,bool run) {
    if(!run){return true;}
    DialogCreate(200,100,c_anchorCenter,0,0,false);
    gv_windows[1]=DialogLastCreated();
    Add(c_triggerControlTypeSlider,DialogLastCreated(),0,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
    libNtve_gf_SetDialogItemMaximumValue(DialogControlLastCreated(),5.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMinimumValue(DialogControlLastCreated(),1.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(DialogControlLastCreated(),2.0,PlayerGroupAll());
    gv_ui.slider=DialogControlLastCreated();
    return true;
}
bool Setup(bool test,bool run) {
    int parent;
    int scratch;
    int next;
    parent=gv_windows[1];
    scratch=c_invalidDialogControlId;
    if(!run){return true;}
    Group(parent,24.0,12.0,c_anchorTop,0.0,0.0);
    gv_ui.panel=DialogControlLastCreated();
    scratch=DialogControlLastCreated();
    Add(c_triggerControlTypeEditBox,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Input",PlayerGroupAll());
    gv_ui.search=DialogControlLastCreated();
    Add(c_triggerControlTypeImage,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
    IntLoopBegin(1,3);
    for(;!IntLoopDone();IntLoopStep()){
        Add(c_triggerControlTypeCheckBox,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
        gv_ui.filters[IntLoopCurrentDeprecated()]=DialogControlLastCreated();
        Add(c_triggerControlTypeLabel,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
    }
    IntLoopEnd();
    IntLoopBegin(1,2);
    for(;!IntLoopDone();IntLoopStep()){
        next=(IntLoopCurrentDeprecated()+3);
        Add(c_triggerControlTypeCheckBox,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
        gv_ui.filters[next]=DialogControlLastCreated();
        Add(c_triggerControlTypeLabel,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
    }
    IntLoopEnd();
    return true;
}
bool Change(bool test,bool run){
    if(gv_ui.filters[1]==EventDialogControl()){return true;}
    if(gv_ui.search==EventDialogControl()){return true;}
    return false;
}
void HostInit(){
    host=TriggerCreate("Host");
    TriggerAddEventMapInit(host);
}
void SetupInit(){
    setup=TriggerCreate("Setup");
    TriggerAddEventMapInit(setup);
}
void ListenInit(){
    listen=TriggerCreate("Change");
    TriggerAddEventDialogControl(listen,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
    TriggerAddEventDialogControl(listen,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeTextChanged);
}
void InitMap(){HostInit();SetupInit();ListenInit();}
"#;

#[test]
fn alias_and_cursor_are_bound_per_site_and_listener() {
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
    let triggers = json!({"initializers":[["host","Host"],["setup","Setup"]],
        "fixed":[["listen","Change"]],
        "report":["Supported\ttrigger\tlisten\tSingle startup binding Change, TriggerAddEventDialogControl, TriggerAddEventDialogControl."]});
    let imports = Names::new();
    let inspect = |source: &str, path: &str| {
        let tree = ast.project_tree(source).unwrap();
        let ix = proof::Index::new(source, &tree, &triggers["initializers"])?;
        let line = source.lines().position(|s| s.contains("DialogCreate("))? + 1;
        let parent = Window {
            slots: BTreeMap::from([(vec![1], line)]),
            anchor: None,
        };
        let fixed = BTreeMap::from([("gv_windows[i0]".to_string(), parent)]);
        ix.wrapped_controls(
            (path, if path.ends_with("[i0]") { 7 } else { 1 }),
            "gv_windows[1]",
            &fixed,
            None,
            &imports,
            &triggers,
        )
    };
    let filters = "gv_ui.filters[i0]";
    assert_eq!(
        inspect(SOURCE, filters),
        Some(
            (1..=5)
                .map(|i| (i, "c_triggerControlTypeCheckBox"))
                .collect()
        )
    );
    assert_eq!(
        inspect(SOURCE, "gv_ui.search"),
        Some(BTreeMap::from([(0, "c_triggerControlTypeEditBox")]))
    );
    assert_eq!(
        inspect(SOURCE, "gv_ui.panel"),
        Some(BTreeMap::from([(0, "c_triggerControlTypePanel")]))
    );
    assert_eq!(
        inspect(SOURCE, "gv_ui.slider"),
        Some(BTreeMap::from([(0, "c_triggerControlTypeSlider")]))
    );
    for (path, find, replacement) in [
        (
            "gv_ui.slider",
            "libNtve_gf_SetDialogItemMinimumValue",
            "libNtve_gf_SetDialogItemMaximumValue",
        ),
        (
            "gv_ui.slider",
            "    Add(c_triggerControlTypeSlider",
            "    DialogCreate(1,2,0,0,0,false); Add(c_triggerControlTypeSlider",
        ),
        (
            "gv_ui.search",
            "c_anchorTop,20,20",
            "c_anchorInjected(),20,20",
        ),
        (filters, "parent=gv_windows[1]", "parent=gv_windows[0]"),
        (
            filters,
            "IntLoopBegin(1,3);",
            "parent=gv_windows[0]; IntLoopBegin(1,3);",
        ),
        (
            filters,
            "HostInit();SetupInit();",
            "SetupInit();HostInit();",
        ),
        (
            filters,
            "    }\n    IntLoopEnd();",
            "parent=gv_windows[0]; }\n    IntLoopEnd();",
        ),
        (filters, "Deprecated()+3", "Deprecated()+2"),
        (filters, "Deprecated()+3", "Deprecated()+5"),
        (
            filters,
            "IntLoopBegin(1,2);",
            "Wait(0.5,c_timeGame); IntLoopBegin(1,2);",
        ),
        (
            filters,
            "gv_ui.filters[next]",
            "if(run){continue;} gv_ui.filters[next]",
        ),
        (filters, "ControlEventTypeChecked", "ControlEventTypeClick"),
        (
            filters,
            "if(gv_ui.filters",
            "Escapes(gv_ui.filters[1]); if(gv_ui.filters",
        ),
        (
            "gv_ui.search",
            "ControlEventTypeTextChanged",
            "ControlEventTypeChecked",
        ),
        (
            "gv_ui.search",
            "gv_ui.search=Dialog",
            "SaveAlias(DialogControlLastCreated()); gv_ui.search=Dialog",
        ),
        (
            "gv_ui.search",
            "DialogControlCreate(owner,kind)",
            "DialogControlCreate(group,kind)",
        ),
        (
            "gv_ui.search",
            "gv_ui.search=Dialog",
            "DialogControlCreate(parent,c_triggerControlTypeImage); gv_ui.search=Dialog",
        ),
        (
            "gv_ui.panel",
            "scratch=Dialog",
            "Unknown(scratch); scratch=Dialog",
        ),
        (
            "gv_ui.panel",
            "if((group",
            "DialogControlDestroy(group); if((group",
        ),
        (
            "gv_ui.panel",
            "IntLoopBegin(1,3);",
            "SaveAlias(scratch); IntLoopBegin(1,3);",
        ),
    ] {
        let altered = SOURCE.replace(find, replacement);
        assert_ne!(altered, SOURCE);
        assert!(
            inspect(&altered, path).is_none(),
            "unexpected approval for {replacement}"
        );
    }
}

#[test]
fn journaled_caption_needs_an_unconditional_final_constructor_and_a_fixed_owner() {
    use super::super::super::super::projected::Projected;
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
    let source = SOURCE
        .replace("void InitMap(){", "void InitMap(){InitGlobals();")
        .replace("int search;", "int search; int hostId; int[5] values;")
        .replace("gv_ui.search=c_invalidDialogControlId;", r#"
            gv_ui.search=c_invalidDialogControlId;
            for(i=0;i<5;i+=1){gv_ui.values[i]=c_invalidDialogControlId;}"#)
        .replace("gv_windows[1]=DialogLastCreated();", "gv_ui.hostId=DialogLastCreated();")
        .replace("parent=gv_windows[1];", "parent=gv_ui.hostId;")
        .replace("bool Setup(", "int Span(int index){return index+1;} bool Setup(")
        .replace("    IntLoopEnd();\n    return true;",r#"    IntLoopEnd();
    IntLoopBegin(2,4);
    for(;!IntLoopDone();IntLoopStep()){
        next=Span(IntLoopCurrentDeprecated());
        Add(c_triggerControlTypeLabel,parent,scratch,1.0,1.0,c_anchorTop,c_anchorTop,0.0,0.0);
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("price")+IntToText(RandomInt(3,98)),PlayerGroupAll());
        gv_ui.values[IntLoopCurrentDeprecated()]=DialogControlLastCreated();
    }
    IntLoopEnd();
    return true;"#);
    let source = source.replace(
        "if(gv_ui.filters[1]",
        r#"
        DialogControlSetVisible(gv_ui.values[2],PlayerGroupSingle(1),false);
        libNtve_gf_SetDialogItemText(gv_ui.values[2],StringToText("new"),PlayerGroupSingle(1));
        if(gv_ui.filters[1]"#,
    );
    let path = "gv_ui.values[i0]";
    let startup = json!({"fixed":[["gv_ui.hostId",["Host"]]]});
    let triggers = json!({"initializers":[["host","Host"],["setup","Setup"]]});
    let inspect = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let ix = proof::Index::new(source, &tree, &triggers["initializers"])?;
        ix.caption_loop(path, 5, &startup, &Names::new(), &triggers)
    };
    let (parent, slots) = inspect(&source).expect("startup label");
    assert_eq!(parent, "gv_ui.hostId");
    assert_eq!(
        slots,
        (2..=4).map(|k| (k, "c_triggerControlTypeLabel")).collect()
    );
    let init = "for(i=0;i<5;i+=1){gv_ui.values[i]=c_invalidDialogControlId;}";
    let earlier = source.replace(
        init,
        &format!("for(i=0;i<3;i+=1){{if(i==2){{gv_ui.panel=c_invalidDialogControlId;}}}}{init}"),
    );
    assert_ne!(source, earlier);
    assert_eq!(inspect(&earlier), Some((parent.clone(), slots.clone())));
    for changed in [
        earlier.replace("if(i==2){", "if(i==2){return;"),
        earlier.replace(init, &format!("if(i==2){init}")),
        earlier.replace(init, &format!("if(i==2){{{init}}}")),
        earlier.replace(
            "gv_ui.values[i]=c_invalidDialogControlId;",
            "if(i!=2){gv_ui.values[i]=c_invalidDialogControlId;}",
        ),
    ] {
        assert_ne!(changed, earlier);
        assert!(inspect(&changed).is_none());
    }
    let mut projected = Projected::default();
    projected.adopt_aligned(path, &parent, slots).unwrap();
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let emit = |phase| {
        let row = plan
            .row(path, "Control", vec![("i0".into(), "5".into())], phase)
            .unwrap();
        projected.step(&plan, &row, true).unwrap()
    };
    let save = emit(Phase::Save);
    for body in [
        &save.code,
        &save.checks.join("\n"),
        &save.readback.join("\n"),
    ] {
        assert!(body.contains("UMSF50_PersistentChild(k,gv_ui.values[i0],gv_ui.hostId,"));
    }
    let prepare = emit(Phase::Prepare);
    assert!(prepare.code.contains("UMSX_Control"));
    assert!(!prepare.code.contains("RandomInt") && !prepare.code.contains("Add("));
    for (from, to) in [
        ("IntLoopBegin(2,4)", "IntLoopBegin(2,5)"),
        ("i<5;i+=1", "i<4;i+=1"),
        ("int next;", "int next; int c_triggerControlTypeLabel;"),
        ("next=Span", "parent=0;next=Span"),
        (
            "InitGlobals();HostInit();",
            "HostInit();InitGlobals();InitGlobals();",
        ),
        ("next=Span", "next=DialogControlLastCreated();next=Span"),
        ("parent=gv_ui.hostId;", "parent=gv_windows[1];"),
        ("HostInit();SetupInit();", "SetupInit();HostInit();"),
        ("return index+1;", "IntLoopStep();return index;"),
        ("RandomInt(3,98)", "External(3,98)"),
        (
            "IntToText(RandomInt",
            "IntToText(DialogControlCreate(parent,1)+RandomInt",
        ),
        (
            "PlayerGroupAll());\n        gv_ui.values",
            "PlayerGroupSingle(2));\n        gv_ui.values",
        ),
        ("next=Span", "if(false){break;}next=Span"),
        (
            "gv_ui.values[IntLoop",
            "Wait(1.0,c_timeGame);gv_ui.values[IntLoop",
        ),
        (
            "gv_ui.values[IntLoop",
            "gv_ui.values[1]=0;gv_ui.values[IntLoop",
        ),
        ("next=Span", "Unknown(gv_ui.values[3]);next=Span"),
        (
            "next=Span",
            "DialogControlDestroy(gv_ui.values[2]);next=Span",
        ),
        (
            "DialogControlSetVisible(gv_ui.values[2]",
            "Unknown(gv_ui.values[2]",
        ),
    ] {
        let changed = source.replace(from, to);
        assert_ne!(changed, source);
        assert!(inspect(&changed).is_none(), "unexpected proof after {to}");
    }
}
