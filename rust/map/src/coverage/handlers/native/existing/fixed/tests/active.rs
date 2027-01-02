//! Use the real Recovery AST. Names are intentionally unrelated to any map.
use super::*;
use ums_recovery::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
};
const GROUP: &str = r#"
trigger gv_handler;
int[17] gv_hosts;
int[17] gv_close;
int[8] gv_flags;
int[8] gv_images;
int gv_input;
void InitGlobals(){
 int p;
 for(p=0;p<17;p+=1){gv_hosts[p]=c_invalidDialogId;gv_close[p]=c_invalidDialogControlId;}
 for(p=0;p<8;p+=1){gv_flags[p]=c_invalidDialogControlId;gv_images[p]=c_invalidDialogControlId;}
 gv_input=c_invalidDialogControlId;
}
bool CreateOverlay(bool test, bool run) {
 playergroup seats;
 playergroup users;
 int seat;
 int user;
 if (!run) { return true; }
 DialogCreate(300,200,c_anchorCenter,0,0,true);
 DialogSetFullscreen(DialogLastCreated(),true);
 DialogSetImageVisible(DialogLastCreated(),false);
 seats=PlayerGroupActive();
 seat=-1;
 while(true){
  seat=PlayerGroupNextPlayer(seats,seat);
  if(seat<0){break;}
  gv_hosts[seat]=DialogLastCreated();
 }
 libNtve_gf_CreateDialogItemButton(DialogLastCreated(),40,40,c_anchorTop,20,20,StringToText(""),StringExternal("Close"),"");
 users=PlayerGroupActive();
 user=-1;
 while(true){
  user=PlayerGroupNextPlayer(users,user);
  if(user<0){break;}
  gv_close[user]=DialogControlLastCreated();
 }
 Wait(0.5,c_timeGame);
 libNtve_gf_CreateDialogItemImage(DialogLastCreated(),42,42,c_anchorTop,1,1,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
 gv_images[2]=DialogControlLastCreated();
 libNtve_gf_CreateDialogItemCheckBox(DialogLastCreated(),40,40,c_anchorTop,4,4,StringToText(""),false);
 gv_flags[2]=DialogControlLastCreated();
 DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
 gv_input=DialogControlLastCreated();
 DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),200,50);
 DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,2,2);
 DialogCreate(32,32,c_anchorTop,10,10,false);
 return true;
}
void Register(){
 gv_handler=TriggerCreate("CreateOverlay");
 TriggerAddEventMapInit(gv_handler);
}
void InitTriggers(){Register();}
void InitMap(){InitGlobals();InitTriggers();}
"#;

#[test]
fn active_group_needs_all_real_publications_and_closed_uses() {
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
    let init = json!([["gv_handler", "CreateOverlay"]]);
    let collect = |src: &str| {
        let tree = ast.project_tree(src).unwrap();
        proof::Index::new(src, &tree, &init)
            .map(|facts| facts.active_groups(&Names::new(), &json!({})))
            .unwrap_or_default()
    };
    let groups = collect(GROUP);
    assert_eq!(groups.len(), 1);
    let g = &groups[0];
    assert_eq!(g.window, "gv_hosts");
    assert_eq!(g.button, "gv_close");
    assert_eq!(g.slots.len(), 3);
    assert_eq!(g.slots["gv_images[i0]"][&2], "c_triggerControlTypeImage");
    assert_eq!(g.slots["gv_flags[i0]"][&2], "c_triggerControlTypeCheckBox");
    assert_eq!(g.slots["gv_input"][&0], "c_triggerControlTypeEditBox");
    let image = r#"libNtve_gf_CreateDialogItemImage(DialogLastCreated(),42,42,c_anchorTop,1,1,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
        DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
        DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupSingle(user),true);"#;
    let decorated = GROUP.replace("Wait(0.5,c_timeGame);", &format!(
        "Wait(0.5,c_timeGame); users=PlayerGroupActive(); user=-1; while(true){{user=PlayerGroupNextPlayer(users,user);if(user<0){{break;}}if(true){{{image}}}else{{{image}}}}}"
    ));
    for (condition, accepted) in [
        ("true", true),
        ("false", true),
        ("(true==false)", true),
        ("run", false),
        ("(true==run)", false),
        ("true&&run", false),
    ] {
        let variant = decorated.replace("if(true)", &format!("if({condition})"));
        let result = collect(&variant);
        assert_eq!(result.len(), usize::from(accepted), "{condition}");
        if accepted {
            assert_eq!(result[0].slots, g.slots);
        }
    }
    for changed in [
        decorated.replacen("PlayerGroupSingle(user)", "PlayerGroupSingle(2)", 1),
        decorated.replacen("else{", "else{Wait(0.1,c_timeGame);", 1),
        decorated.replacen("else{", "else{gv_images[3]=DialogControlLastCreated();", 1),
    ] {
        assert!(collect(&changed).is_empty());
    }
    for (a, b) in [
        ("gv_close[user]", "gv_close[seat]"),
        ("users=PlayerGroupActive()", "users=PlayerGroupAll()"),
        ("gv_images[2]", "gv_images[seat]"),
        ("gv_flags[2]", "Wait(0.1,c_timeGame);gv_flags[2]"),
        (
            "gv_input=DialogControlLastCreated()",
            "gv_input=DialogControlLastCreated(); Use(gv_input)",
        ),
        (
            "Wait(0.5,c_timeGame);",
            "Wait(0.5,c_timeGame); DialogCreate(1,1,c_anchorTop,0,0,false);",
        ),
        ("DialogCreate(300", "Wait(0.5,c_timeGame);DialogCreate(300"),
        (
            "DialogCreate(32",
            "DialogDestroy(gv_hosts[1]);DialogCreate(32",
        ),
    ] {
        assert!(collect(&GROUP.replace(a, b)).is_empty(), "{b}");
    }
}

#[test]
fn active_group_is_atomic_and_requires_each_transfer_guard() {
    let group = || proof::Group {
        window: "panels".into(),
        button: "close".into(),
        slots: BTreeMap::from([(
            "icons[i0]".into(),
            BTreeMap::from([(2, "c_triggerControlTypeImage")]),
        )]),
    };
    let mut fields = Vec::new();
    let mut entries = Existing::default();
    for (path, kind, n) in [
        ("panels[i0]", "Dialog", 17),
        ("close[i0]", "Control", 17),
        ("icons[i0]", "Control", 4),
    ] {
        entries.handles.insert(path.into(), kind);
        fields.push(Field {
            path: path.into(),
            kind: kind.into(),
            axes: vec![("i0".into(), n.to_string())],
        });
    }
    let schedule = Schedule {
        fields,
        common: vec![0, 1, 2],
        prepare: vec![0, 1, 2],
        bounds: Default::default(),
        branches: Default::default(),
        live: Default::default(),
        images: Default::default(),
    };
    entries.bind_group(group(), &schedule, |p| p != "icons[i0]");
    assert!(entries.active.is_empty());
    entries.bind_group(group(), &schedule, |_| true);
    assert_eq!(entries.active.len(), 3);
    let mut router = Router::default();
    entries.configure(&mut router);
    let pipeline = Pipeline {
        plan: &Plan {
            expanded: true,
            ..Default::default()
        },
        schedule: &schedule,
        setup: &Setup::default(),
        closing: &Closing::default(),
        router: &router,
    };
    let mut body = pipeline
        .compile(vec![], vec![], vec![], |site, _| {
            entries.step(pipeline.plan, site.row, false)
        })
        .unwrap();
    entries.verify(&pipeline, &body).unwrap();
    // The packed owner verifier reserves direct calls for graph-owned
    // windows. An alias must go through its once-per-group check.
    let restore = body.lines.join("\n");
    assert_eq!(restore.matches("UMSF51_CheckActiveWindow(").count(), 1);
    assert!(!restore.contains("UMSF49_VerifyWindow("));
    let checks = body.checks.clone();
    body.checks
        .retain(|s| !s.contains("UMSF51_ActiveChild(k,icons"));
    assert!(entries.verify(&pipeline, &body).is_err());
    body.checks = checks;
    body.readback
        .retain(|s| !s.contains("UMSX_CheckStock47(k,close"));
    assert!(entries.verify(&pipeline, &body).is_err());
}
