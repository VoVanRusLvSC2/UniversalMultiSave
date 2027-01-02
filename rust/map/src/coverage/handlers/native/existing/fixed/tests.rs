use super::super::Names;
use super::*;
mod anchored_grid;
mod children;
mod custom;
mod publisher;
mod relative;
mod roster;
use serde_json::json;
use ums_galaxy::{
    calls::Syntax,
    transfer::{
        closing::Closing,
        phases::Setup,
        pipeline::{Field, Schedule},
        Plan,
    },
};

#[test]
fn graph_root_keeps_its_child_edges_and_lookup_when_occupancy_is_proven() {
    use super::super::super::projected::Projected;
    let input = json!({"helpers":[],"report":[],"live":{
        "links":[["icon","menus[2]",[],"c_triggerControlTypeImage"]],
        "report":[],"modules":[],
        "selected":{"edges":[["icon","menus[i0]",["2"],null]],"report":[]},
        "properties":{"meters":{},"profiles":[],"panels":{},"samples":{},"named":{},"approvals":[],"report":[]},
        "startup":{"steps":[["menus[i0]"]],"approvals":[],"cells":[],"atomic":[],"slots":[],"guards":[],"helpers":[],"report":[],"fixed":[]}
    }});
    let mut projected = Projected::collect(&input).unwrap();
    let path = "menus[i0]";
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let emit = |route: &Projected, phase| {
        let row = plan
            .row(path, "Dialog", vec![("i0".into(), "5".into())], phase)
            .unwrap();
        route.step(&plan, &row, true).unwrap()
    };
    let original = emit(&projected, Phase::Prepare);
    assert!(original.code.contains("UMSF49_ResolveWindow"));
    let window = || Window {
        anchor: None,
        slots: BTreeMap::from([(vec![2], 42)]),
    };
    projected.bind_window(path.into(), window()).unwrap();
    assert!(projected.bind_window(path.into(), window()).is_err());
    assert_eq!(original.code, emit(&projected, Phase::Prepare).code);
    let save = emit(&projected, Phase::Save);
    assert!(save
        .code
        .contains("UMSF50_StartupPresence(k,menus[i0],((i0==2)))"));
    assert!(save.checks.join("\n").contains("UMSF49_FixedCell"));
    assert!(emit(&projected, Phase::Restore)
        .code
        .contains("UMSF49_FixedCell(k,menus[i0],((i0==2)),false)"));
    let mut report = vec![];
    projected
        .install(&mut vec![], &mut vec![], &mut report)
        .unwrap();
    assert!(report.contains(&format!("StartupRoot50\tDialog\t{path}")));
    assert!(!report.iter().any(|r| r.starts_with("Partial\tDialog\t")));
    let child = plan.row("icon", "Control", vec![], Phase::Save).unwrap();
    assert!(projected
        .step(&plan, &child, true)
        .unwrap()
        .code
        .contains("UMSF48_LiveOwner(k,icon,menus[2],true)"));
}

const SOURCE: &str = r#"
trigger startup;
int[5] panels;
void InitGlobals() { panels[0]=c_invalidDialogId; }
bool Spawn(bool testConds, bool runActions) {
    if (!runActions) {return true;}
    DialogCreate(12,7,c_anchorCenter,0,0,false);
    panels[1] = DialogLastCreated();
    DialogCreate(14,7,c_anchorCenter,0,0,false);
    panels[3] = DialogLastCreated();
    return true;
}
void Register() {
    startup=TriggerCreate("Spawn");
    TriggerAddEventMapInit(startup);
}"#;

#[test]
fn persistent_windows_keep_background_and_synchronous_event_identity() {
    let update = |tree: &mut serde_json::Value| {
        tree["widgets"]["windowEffects"][0][2] =
            json!(["DialogSetImageVisible", "EventDialogOwnerRead"]);
    };
    assert!(prove(SOURCE, update).is_some());
    for name in [
        "DialogControlGetDialog",
        "EventDialogControl",
        "DialogSetImageVisible",
        "DialogIsImageVisible",
    ] {
        assert!(prove(SOURCE, |tree| {
            update(tree);
            tree["functions"]
                .as_array_mut()
                .unwrap()
                .push(json!([0, 1, name]));
        })
        .is_none());
    }
    assert!(prove(SOURCE, |tree| {
        update(tree);
        tree["widgets"]["destroyed"] = json!(["panels[]"]);
    })
    .is_none());
}

fn prove(source: &str, mutator: impl FnOnce(&mut serde_json::Value)) -> Option<Window> {
    let init = json!([["startup", "Spawn"]]);
    let at = |s: &str| source.find(s).unwrap();
    let a = at("DialogCreate(");
    let b = source.rfind("DialogCreate(").unwrap();
    let c = at("DialogLastCreated(");
    let d = source.rfind("DialogLastCreated(").unwrap();
    let mut tree = json!({
    "errors":[],
    "functions":[[at("InitGlobals()"),at("bool Spawn"),"InitGlobals"],
                 [at("Spawn("),at("void Register"),"Spawn"]],
    "calls":[[a,a+39,1,"DialogCreate",6],[b,b+39,1,"DialogCreate",6],
             [c,c+19,1,"DialogLastCreated",0],[d,d+19,1,"DialogLastCreated",0]],
    "widgets":{
        "assignmentAxes":[["panels[]",["1"],c],["panels[]",["3"],d]],
        "windowEffects":[["panels[]",2,["DialogSetVisible"],[],[]]],
        "widgetOwners":[["panels[]","Dialog",format!("#{a}")],["panels[]","Dialog",format!("#{b}")]],
    }});
    mutator(&mut tree);
    proof::Index::new(source, &tree, &init)?.prove("panels[i0]", &[5], &Names::new())
}

#[test]
fn ambiguous_lifetimes_and_escapes_remain_partial() {
    assert!(prove(SOURCE, |_| {}).is_some());
    assert!(prove(&SOURCE.replace("runActions", "executeBody"), |_| {}).is_some());
    assert!(prove(
        &SOURCE.replace("panels[1] =", "if (execute) panels[1] ="),
        |_| {}
    )
    .is_none());
    assert!(prove(SOURCE, |t| {
        t["widgets"]["all"] = json!(true);
        t["widgets"]["unknownRetirement"] = json!(false);
        t["widgets"]["widgetRetirements"] = json!([["?", "DialogControlDestroy"]]);
    })
    .is_some());
    assert!(prove(SOURCE, |t| {
        t["widgets"]["all"] = json!(true);
        t["widgets"]["unknownRetirement"] = json!(false);
        t["widgets"]["widgetRetirements"] =
            json!([["?", "DialogControlDestroy"], ["?", "DialogDestroy"]]);
    })
    .is_none());
    for tail in [
        "void Again(){TriggerExecute(startup,true,false);}",
        "void Clear(){panels[1]=c_invalidDialogId;}",
        "void RegisterAgain(){TriggerAddEventMapInit(startup);}",
    ] {
        assert!(prove(&format!("{SOURCE}\n{tail}"), |_| {}).is_none());
    }
    assert!(prove(
        &SOURCE.replace("panels[3] =", "Wait(0.1,0); panels[3] ="),
        |_| {}
    )
    .is_none());
    assert!(prove(SOURCE, |t| t["widgets"]["windowEffects"][0][4] =
        json!(["UnknownHelper"]))
    .is_none());
    assert!(prove(SOURCE, |t| t["widgets"]["assignmentAxes"][1][1] =
        json!(["5"]))
    .is_none());
    assert!(prove(SOURCE, |t| t["widgets"]["widgetRetirements"] =
        json!([["panels[]", "DialogDestroy"]]))
    .is_none());
    assert!(prove(SOURCE, |t| t["widgets"]["widgetOwners"][0][2] =
        json!("#123"))
    .is_none());
    assert!(prove(SOURCE, |t| t["widgets"]["unboundChildren"] =
        json!([["panels[]", "child"]]))
    .is_none());
}

#[test]
fn mask_axes_are_bound_to_the_getter_not_to_the_number_of_writers() {
    let incorrect = prove(SOURCE, |tree| {
        tree["widgets"]["assignmentAxes"][0][1] = json!(["3"]);
        tree["widgets"]["assignmentAxes"][1][1] = json!(["1"]);
    });
    assert!(incorrect.is_none());
    assert!(prove(&SOURCE.replace("panels[3]", "panels[i]"), |_| {}).is_none());
}

#[test]
fn nested_roster_measure_preserves_only_the_constructor_cursor() {
    let check = |ctor: &str, shadow: bool| {
        let source = SOURCE.replace("DialogCreate(12,7,c_anchorCenter,0,0,false);", ctor);
        prove(&source, |tree| {
            let syntax = Syntax::parse(&source).unwrap();
            let first = syntax.calls("DialogCreate").next().unwrap();
            tree["calls"][0][1] = json!(first.end);
            for c in syntax.calls("PlayerGroup") {
                tree["calls"].as_array_mut().unwrap().push(json!([
                    c.start,
                    c.end,
                    1,
                    c.name,
                    c.spans.len()
                ]));
            }
            if shadow {
                tree["functions"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!([0, 1, "PlayerGroupActive"]));
            }
        })
        .is_some()
    };
    let measured="DialogCreate(110,((17*PlayerGroupCount(PlayerGroupActive()))+40),c_anchorCenter,0,0,false);";
    assert!(check(measured, false));
    assert!(!check(measured, true));
    assert!(!check(
        &measured.replace("PlayerGroupActive()", "other"),
        false
    ));
    assert!(!check(
        &measured.replace("PlayerGroupActive()", "PlayerGroupActive(2)"),
        false
    ));
    assert!(!check(
        "DialogCreate(1,2,c_anchorCenter,0,0,false); PlayerGroupCount(PlayerGroupActive());",
        false
    ));
    assert!(!check(
        "DialogCreate(1,2,c_anchorCenter,0,PlayerGroupCount(PlayerGroupActive()),false);",
        false
    ));
}

#[test]
fn background_set_before_publication_preserves_the_creation_cursor() {
    let check = |method: &str| {
        let s = SOURCE.replace(
            "    panels[1] =",
            &format!("    {method}(DialogLastCreated(),\"panel.dds\"); panels[1] ="),
        );
        prove(&s, |t| {
            let syntax = Syntax::parse(&s).unwrap();
            let setter = syntax.calls(method).next().unwrap();
            let publish = s[s.find("panels[1]").unwrap()..]
                .find("DialogLastCreated(")
                .unwrap()
                + s.find("panels[1]").unwrap();
            t["widgets"]["assignmentAxes"][0][2] = json!(publish);
            t["calls"].as_array_mut().unwrap().extend([
                json!([setter.start, setter.end, 1, method, 2]),
                json!([publish, publish + 19, 1, "DialogLastCreated", 0]),
            ]);
        })
        .is_some()
    };
    assert!(check("DialogSetImage"));
    assert!(!check("DialogSetPositionRelative"));
    assert!(!check("UnknownUse"));
}

#[test]
fn async_launch_does_not_hide_a_second_suspension_or_interrupt_publication() {
    let check = |prefix: &str, during: &str| {
        let s = SOURCE
            .replace(
                "    DialogCreate(12",
                &format!("    {prefix} DialogCreate(12"),
            )
            .replace("    panels[1] =", &format!("    {during} panels[1] ="));
        prove(&s, |t| {
            let syntax = Syntax::parse(&s).unwrap();
            for call in syntax.calls("TriggerExecute") {
                t["calls"].as_array_mut().unwrap().push(json!([
                    call.start,
                    call.end,
                    1,
                    call.name,
                    call.spans.len()
                ]));
            }
        })
        .is_some()
    };
    let detached = "TriggerExecute(other, true, ((false)));";
    assert!(check(detached, ""));
    assert!(!check("TriggerExecute(other, false, true);", ""));
    assert!(!check("TriggerExecute(other, true, flag);", ""));
    assert!(!check("TriggerExecute(other, false);", ""));
    assert!(!check(
        &format!("{detached} TriggerExecute(other, true, true);"),
        ""
    ));
    assert!(!check("", detached));
}

#[test]
fn cursor_mutations_after_publication_are_checked() {
    let check = |method: &str| {
        let s = SOURCE.replace(
            "    return true;\n}",
            &format!("    {method}(DialogLastCreated(),1,2);\n    return true;\n}}"),
        );
        let method_pos = s.find(method).unwrap();
        let arg = s.rfind("DialogLastCreated(").unwrap();
        let getter = s[..method_pos].rfind("DialogLastCreated(").unwrap();
        prove(&s, |tree| {
            // Fixture builder uses the final getter as the second publish.
            tree["widgets"]["assignmentAxes"][1][2] = json!(getter);
            tree["calls"][3] = json!([getter, getter + 19, 1, "DialogLastCreated", 0]);
            tree["calls"].as_array_mut().unwrap().extend([
                json!([method_pos, arg + 25, 1, method, 3]),
                json!([arg, arg + 19, 1, "DialogLastCreated", 0]),
            ]);
        })
        .is_some()
    };
    assert!(check("DialogSetVisible"));
    assert!(!check("DialogSetPositionRelative"));
    assert!(!check("UnknownUse"));
}

#[test]
fn local_alias_can_only_reach_a_factory_parent() {
    let source = SOURCE.replace(
        "    return true;\n}",
        "    int local; local=panels[1];\n    Make(4,local);\n    return true;\n}",
    ) + "\nvoid Make(int kind,int owner) {DialogControlCreate(owner,kind);}";
    let check = |s: &str| {
        prove(s, |t| {
            t["widgets"]["windowEffects"][0][4] = json!(["BinaryExpression"]);
            let start = s.find("Make(int").unwrap();
            let ctor = s.find("DialogControlCreate(").unwrap();
            let invoke = s.find("Make(").unwrap();
            t["functions"]
                .as_array_mut()
                .unwrap()
                .push(json!([start, s.len(), "Make"]));
            t["calls"].as_array_mut().unwrap().extend([
                json!([invoke, invoke + 13, 1, "Make", 2]),
                json!([ctor, ctor + 31, 2, "DialogControlCreate", 2]),
            ]);
        })
    };
    assert!(check(&source).is_some());
    assert!(check(&source.replace("owner,kind);", "owner,kind); Escape(owner);")).is_none());
    assert!(check(&source.replace("Make(4,local);", "Make(4,local); saved=local;")).is_none());
    assert!(check(&source.replace("Make(4,local);", "Make(local,4);")).is_none());
}

#[test]
fn fixed_builder_still_calls_the_factory_only_for_a_missing_live_dialog() {
    let panel = "shop";
    let entries = Existing {
        grids: BTreeMap::new(),
        variants: BTreeMap::new(),
        panels: BTreeMap::new(),
        events: Default::default(),
        copies: Default::default(),
        rosters: BTreeMap::new(),
        grid: Default::default(),
        active: BTreeMap::new(),
        static_children: BTreeMap::new(),
        menu_children: BTreeMap::new(),
        checked_children: BTreeMap::new(),
        builders: Names::from([panel.into()]),
        handles: BTreeMap::from([(panel.into(), "Dialog")]),
        fixed: BTreeMap::from([(
            panel.into(),
            Window {
                anchor: None,
                slots: BTreeMap::from([(vec![], 25)]),
            },
        )]),
    };
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let emit = |phase| {
        entries
            .step(
                &plan,
                &plan.row(panel, "Dialog", vec![], phase).unwrap(),
                false,
            )
            .unwrap()
    };
    let capture = emit(Phase::Save);
    assert!(capture.code.contains("UMSF50_StartupPresence(k,shop,true)"));
    assert!(!capture.code.contains("UMSF50_Existing("));
    assert!(capture.checks.join("\n").contains("UMSF49_FixedCell"));
    let prepare = emit(Phase::Prepare);
    assert!(prepare
        .code
        .contains(r#"if (UMS_LoadBool(k+"Live") && shop<=0) { UMSX_UI"#));
    assert_eq!(prepare.code.matches("UMSX_UI").count(), 1);
    let restore = emit(Phase::Restore);
    assert!(restore.code.contains("UMSF49_VerifyWindow"));
    assert!(!restore.code.contains("UMSX_UI"));
}

#[test]
fn occupancy_survives_all_transfer_phases_without_duplicate_factories() {
    let path = "panels[i0]";
    let entries = Existing {
        grids: BTreeMap::new(),
        variants: BTreeMap::new(),
        panels: BTreeMap::new(),
        events: Default::default(),
        copies: Default::default(),
        rosters: BTreeMap::new(),
        grid: Default::default(),
        active: BTreeMap::new(),
        static_children: BTreeMap::new(),
        menu_children: BTreeMap::new(),
        checked_children: BTreeMap::new(),
        builders: Names::new(),
        handles: BTreeMap::from([(path.into(), "Dialog")]),
        fixed: BTreeMap::from([(path.into(), prove(SOURCE, |_| {}).unwrap())]),
    };
    let schedule = Schedule {
        fields: vec![Field {
            path: path.into(),
            kind: "Dialog".into(),
            axes: vec![("i0".into(), "5".into())],
        }],
        common: vec![0],
        prepare: vec![0],
        bounds: Default::default(),
        branches: Default::default(),
        live: Names::new(),
        images: Names::new(),
    };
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
    let script = body.lines.join("\n");
    assert!(script.contains("((i0==1) || (i0==3))"));
    assert!(script.contains("UMSF50_StartupPresence"));
    assert!(script.contains("UMSF49_VerifyWindow"));
    assert!(!script.contains("DialogCreate("));
    let mut modules = vec![];
    entries.install_fixed(&mut modules);
    entries.install_fixed(&mut modules);
    assert_eq!(modules.len(), 4);
    Syntax::parse(&modules.join("\n")).unwrap();
    let original = body.checks.clone();
    body.checks
        .retain(|line| !line.contains("UMSF49_FixedCell"));
    assert!(entries.verify(&pipeline, &body).is_err());
    body.checks = original;
    body.lines
        .retain(|line| !line.contains("UMSF49_VerifyWindow"));
    assert!(entries.verify(&pipeline, &body).is_err());
}

mod active;

mod grid;
mod players;
