use super::*;
use ums_recovery::query::Policy;

#[test]
fn event_player_requires_a_unique_startup_listener_and_fixed_filters() {
    use ums_recovery::analysis::triggers::Startup;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let src = r#"trigger gt_Notice;
bool gt_Notice_Func(bool testConds,bool runActions){return true;}
void InitMap(){
    gt_Notice=TriggerCreate("gt_Notice_Func");
    TriggerAddEventPlayerPropChange(gt_Notice,EventPlayer(),c_playerPropMinerals);
    TriggerAddEventPlayerEffectUsed(gt_Notice,EventPlayer(),"sample");
    TriggerAddEventKeyPressed(gt_Notice,EventPlayer(),c_keyB,true,0,0,0);
}"#;
    let mut proof = |source: &str, enabled| {
        ast.startup(
            source.into(),
            Startup {
                observe_players: true,
                observe_event_player: enabled,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let value = proof(src, true);
    assert_eq!(
        value["players"]["gt_Notice"],
        json!([
            [
                "TriggerAddEventPlayerPropChange",
                "EventPlayer()",
                "c_playerPropMinerals"
            ],
            [
                "TriggerAddEventPlayerEffectUsed",
                "EventPlayer()",
                "\"sample\""
            ],
            [
                "TriggerAddEventKeyPressed",
                "EventPlayer()",
                "c_keyB|true|0|0|0"
            ]
        ]),
        "{value}"
    );
    assert!(proof(src, false)["triggers"].get("gt_Notice").is_none());
    for bad in [
        src.replace("c_keyB", "RandomInt(1,2)"),
        src.replace("EventPlayer()", "EventPlayer(1)"),
        src.replace("\"sample\"", "GetFilter()"),
        src.replace("TriggerAddEventKey", "if (true) TriggerAddEventKey"),
        format!("int EventPlayer(){{return 1;}}{src}"),
        format!("int c_keyB;{src}"),
        src.replace(
            "gt_Notice=TriggerCreate",
            "gt_Notice=null;gt_Notice=TriggerCreate",
        ),
    ] {
        let value = proof(&bad, true);
        assert!(
            value["triggers"].get("gt_Notice").is_none(),
            "{bad}: {value}"
        );
        assert!(value["players"].get("gt_Notice").is_none());
    }
}

#[test]
fn group_selector_is_observed_only_after_unconditional_empty_initialization() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let source = r#"unitgroup gv_team;
trigger gt_Zone;
bool gt_Zone_Func(bool testConds, bool runActions){return true;}
void InitGlobals(){gv_team = UnitGroupEmpty();}
void InitMap(){
    InitGlobals();
    gt_Zone=TriggerCreate("gt_Zone_Func");
    TriggerAddEventUnitRangePoint(gt_Zone, UnitRefFromUnit(UnitGroupUnit(gv_team,1)), PointFromId(7), 2.0, true);
}"#;
    let mut run = |s: &str| {
        ast.selectors_with_points(s, s.into(), String::new(), &[], &[8], Some(&[7]))
            .unwrap()
    };
    let (code, script, _, entries) = run(source);
    assert_eq!(entries.len(), 1, "{code}");
    assert!(code.contains("UMSE50_Unit1(gv_team,1)"));
    assert!(script
        .contains("UMSX_TriggerAddEventUnitRangePoint(handler,selector,center,radius,enters)"));
    assert!(script.contains("umse50Empty1=value==null"));
    for (event,call) in [("UnitDamaged(gt_Zone, null, c_unitDamageTypeAny, c_unitDamageEither, EventUnitDamageEffect())","EventUnitDamageEffect()"),
        ("UnitGainLevel(gt_Zone, UnitRefFromUnit(EventUnit()))","EventUnit()")] {
        let src=source.replace("UnitRangePoint(gt_Zone, UnitRefFromUnit(UnitGroupUnit(gv_team,1)), PointFromId(7), 2.0, true)",event);
        let (code,body,_,entries)=run(&src);
        assert_eq!(entries.len(),1,"{src}");
        assert!(code.contains("UMSE50_Unit1()") && body.contains(call) && !body.contains("@params"));
        assert!(run(&src.replace(call,"Unsafe()")).3.is_empty());
    }
    let created = source
        .replace("unitgroup gv_team;", "unitgroup gv_team; int[4] gv_limits;")
        .replace("UnitRangePoint", "UnitCreated")
        .replace(
            "gv_team,1",
            "libNtve_gf_ConvertUnitToUnitGroup(EventUnit()),gv_limits[0]",
        )
        .replace("PointFromId(7), 2.0, true", r#""Train", null"#);
    let (observed, worker, _, bindings) = run(&created);
    assert_eq!(bindings.len(), 1, "{observed}");
    assert!(observed
        .contains("UMSE50_Unit1(libNtve_gf_ConvertUnitToUnitGroup(EventUnit()),gv_limits[0])"));
    assert!(
        worker.contains("TriggerAddEventUnitCreated(handler,selector,abilityFilter,unitFilter)")
    );
    for bad in [
        created.replace("[0]", "[4]"),
        created.replace("EventUnit()", "OtherUnit()"),
        created.replace("gv_limits[0]", "NextIndex()"),
        created.replace("\"Train\"", "WhichAbility()"),
        created.replace("null", "WhichType()"),
        format!("{created} unit EventUnit(){{return null;}}"),
        format!("{created} void F(){{int gv_limits;}}"),
    ] {
        assert!(run(&bad).3.is_empty(), "{bad}");
    }
    for changed in [
        source.replace("PointFromId(7)", "PointFromId(8)"),
        source.replace("InitGlobals();", ""),
        source.replace(
            "InitGlobals();",
            "InitGlobals(); UnitGroupAdd(gv_team,UnitFromId(2));",
        ),
        source.replace("gv_team,1", "gv_team,Pick()"),
        source.replace("UnitGroupEmpty()", "GetGroup()"),
        source.replace("InitGlobals();", "InitGlobals(); TriggerDestroy(gt_Zone);"),
    ] {
        assert!(run(&changed).3.is_empty(), "{changed}");
    }
}

#[test]
fn event_timer_local_requires_a_unique_capture_and_bounded_comparisons() {
    use ums_recovery::analysis::triggers::Startup;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let source = r#"timer[3] gv_pool;
trigger gt_Watch;
bool gt_Watch_Func(bool testConds, bool runActions){
    timer sampled;
    if(testConds && EventTimer()!=gv_pool[1]){return false;}
    sampled=EventTimer();
    if(sampled==gv_pool[2]){return true;}
    return false;
}
void InitGlobals(){
    int i;
    for(i=0; i<3; i+=1){gv_pool[i]=TimerCreate();}
}
void InitMap(){
    InitGlobals();
    gt_Watch=TriggerCreate("gt_Watch_Func");
    TriggerAddEventTimer(gt_Watch,null);
}"#;
    let mut run = |s: String| {
        ast.startup(
            s,
            Startup {
                timers: vec!["gv_pool[3]".into()],
                observe_timers: true,
                filters: true,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let good = run(source.into());
    assert_eq!(
        good["filters"]["gt_Watch"],
        serde_json::json!(["gv_pool[i0]"]),
        "{good}"
    );
    for change in [
        "sampled=EventTimer(); sampled=EventTimer();",
        "sampled=EventTimer(); Store(sampled);",
        "if(runActions){sampled=EventTimer();}",
        "if(sampled==gv_pool[1]){return false;} sampled=EventTimer();",
    ] {
        assert!(
            run(source.replace("sampled=EventTimer();", change))["triggers"]
                .get("gt_Watch")
                .is_none()
        );
    }
    assert!(run(source.replace("gv_pool[2]", "gv_pool[3]"))["triggers"]
        .get("gt_Watch")
        .is_none());
}

#[test]
fn placed_unit_region_requires_both_manifest_entries_and_one_live_owner() {
    use ums_galaxy::events::rewind;
    use ums_recovery::analysis::triggers::Startup;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let source = r#"trigger gt_Watch;
bool gt_Watch_Func(bool testConds, bool runActions){return true;}
void gt_Watch_Init(){
    gt_Watch=TriggerCreate("gt_Watch_Func");
    TriggerAddEventUnitRegion(gt_Watch, UnitRefFromUnit(UnitFromId(42)), RegionFromId(7), false);
}
void InitMap(){gt_Watch_Init();}"#;
    let facts = ast
        .rewind_with_placements(source, vec![], vec![7], vec![42])
        .unwrap();
    let units = ["42".to_owned()].into();
    let listeners = rewind::placed(&facts, &units);
    assert_eq!(
        listeners,
        [(
            "UnitRegion".into(),
            "gt_Watch".into(),
            "42".into(),
            ", RegionFromId(7), false".into(),
            false
        )]
    );
    assert!(rewind::placed(&facts, &Default::default()).is_empty());
    let startup = |regions| Startup {
        regions,
        listeners: listeners.clone(),
        ..Default::default()
    };
    let proven = ast.startup(source.into(), startup(vec![7])).unwrap();
    assert_eq!(proven["triggers"]["gt_Watch"][3][0][2], "42", "{proven}");
    let wrong = ast.startup(source.into(), startup(vec![8])).unwrap();
    assert!(wrong["triggers"].get("gt_Watch").is_none());
    let patch = rewind::plan(
        "",
        vec!["gt_Watch".into()],
        facts,
        &listeners,
        &Default::default(),
    )
    .unwrap();
    assert!(patch.code.contains(
        "TriggerAddEventUnitRegion(gt_Watch,UnitRefFromUnit(u), RegionFromId(7), false)"
    ));
    assert!(patch.code.contains("u!=umsrLast0"));
    for bad in [
        source.replace("RegionFromId(7)", "RegionFromId(8)"),
        source.replace("RegionFromId(7)", "RegionFromId(GetId())"),
        source.replace("RegionFromId(7)", "gv_dynamic"),
        source.replace(", false);", ", gv_enter);"),
        format!("{source} void Retire(){{TriggerDestroy(gt_Watch);}}"),
        format!("{source} region RegionFromId(int i){{return null;}}"),
    ] {
        let facts = ast
            .rewind_with_placements(&bad, vec![], vec![7], vec![42])
            .unwrap();
        assert!(rewind::placed(&facts, &units).is_empty(), "{bad}");
    }
    let range = source
        .replace("UnitRegion", "UnitRange")
        .replace("RegionFromId(7)", "UnitFromId(77), 1.25");
    let facts = ast
        .rewind_with_placements(&range, vec![], vec![], vec![42, 77])
        .unwrap();
    assert!(rewind::placed(&facts, &units).is_empty());
    let listeners = rewind::placed(&facts, &["42".into(), "77".into()].into());
    assert_eq!(listeners.len(), 1);
    let opts = Startup {
        listeners: listeners.clone(),
        units: vec![42, 77],
        observe_ranges: true,
        ..Default::default()
    };
    let proven = ast.startup(range.clone(), opts).unwrap();
    assert_eq!(proven["triggers"]["gt_Watch"][3][0][2], "42", "{proven}");
    let patch = rewind::plan(
        "",
        vec!["gt_Watch".into()],
        facts,
        &listeners,
        &Default::default(),
    )
    .unwrap();
    assert!(patch
        .code
        .contains("TriggerAddEventUnitRange(gt_Watch,UnitRefFromUnit(u),center, 1.25, false)"));
    assert!(patch
        .code
        .contains("(u!=umsrLast0 || center!=umsrLast0Center)"));
    assert!(patch.code.contains("center=UMS_Placed(77);"));
    let variable = range.replace(
        "UnitRefFromUnit(UnitFromId(42))",
        r#"UnitRefFromVariable("gv_team[0]")"#,
    );
    for (sample, expected) in [
        (&variable, "UnitRefFromVariable(\"gv_team[0]\"),u"),
        (
            &range
                .replace("UnitRange(", "UnitRangePoint(")
                .replace("UnitFromId(77)", "UnitGetPosition(UnitFromId(77))"),
            "UnitRefFromUnit(u), UMSX_RangeOrigin(gt_Watch)",
        ),
    ] {
        let facts = ast
            .rewind_with_placements(sample, vec![], vec![], vec![42, 77])
            .unwrap();
        let listeners = rewind::placed(&facts, &["42".into(), "77".into()].into());
        let result = ast
            .startup(
                sample.to_string(),
                Startup {
                    listeners: listeners.clone(),
                    variable_units: true,
                    observe_ranges: true,
                    units: vec![42, 77],
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            result["triggers"]["gt_Watch"][3].as_array().map(Vec::len),
            Some(1),
            "{sample} {result}"
        );
        let patch = rewind::plan(
            "",
            vec!["gt_Watch".into()],
            facts,
            &listeners,
            &Default::default(),
        )
        .unwrap();
        assert!(patch.code.contains(expected), "{}", patch.code);
    }
    for bad in [
        range.replace("UnitFromId(77)", "UnitFromId(78)"),
        range.replace("UnitFromId(77)", "UnitFromId(42)"),
        range.replace("UnitFromId(77)", "CurrentCenter()"),
        range.replace("1.25", "gv_radius"),
    ] {
        let facts = ast
            .rewind_with_placements(&bad, vec![], vec![], vec![42, 77])
            .unwrap();
        assert!(facts.3.is_empty(), "{bad}");
    }
}

#[test]
fn editor_bank_requires_an_unreferenced_uninitialized_declaration() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let collect = |main: &str, original: &str, published: &str| {
        crate::gui::storage::collect(
            &ast,
            "<TriggerData/>",
            main,
            vec![published.into()],
            Default::default(),
            vec![],
            &[main.into(), original.into()],
        )
        .unwrap()
        .plan
        .unused
    };
    let map =
        "const int N=6; bank[N+1] gv_profiles; bank gv_active; void Use(){ Read(gv_active); }";
    assert_eq!(collect(map, "", ""), ["gv_profiles".to_string()].into());
    let reader = "void Resume(){ Read(gv_profiles[1]); }";
    for (before, after) in [(reader, ""), ("", reader), (reader, reader)] {
        assert!(collect(map, before, after).is_empty());
    }
    for extra in [
        reader,
        "void Write(){ gv_profiles[2]=BankLastCreated(); }",
        r#"void Lookup(){ Find("gv_profiles"); }"#,
    ] {
        assert!(collect(&format!("{map} {extra}"), "", "").is_empty());
    }
    assert!(collect("bank gv_file=BankLastCreated();", "", "").is_empty());
}

#[test]
fn placement_journal_spans_map_and_workers_and_rejects_missing_callbacks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let folder = tempfile::tempdir().unwrap();
    fs::write(
        folder.path().join("Objects"),
        r#"<Objects><ObjectDoodad Id="5" Position="1.0,2.0,0.0" TintColor="1,2,3 1.0"/></Objects>"#,
    )
    .unwrap();
    let map = r#"// Global Structures
void tint(doodad site,color c,fixed brightness){
    ActorSend(ActorFromDoodad(site),libNtve_gf_SetTintColor(c,brightness,0.0));
}"#;
    let worker = r#"void step(){
    ActorSend(ActorFromDoodad(DoodadFromId(5)),"SetZ 4");
    ActorSend(ActorFromDoodad(DoodadFromId(5)),libNtve_gf_SetPosition2DH(7.0,8.0));
}"#;
    let (observed, workers, report) = crate::doodads::project(
        &mut ast,
        map.into(),
        worker.into(),
        [5].into(),
        Some(folder.path()),
    )
    .unwrap();
    assert!(report.contains("EstimatedDoodad\t3\t"));
    assert!(observed.contains("UMSD47_Tint(site,c,brightness)"));
    assert!(workers.contains("UMSD47_Height(DoodadFromId(5),4.0)"));
    assert!(workers.contains("UMSD47_Move(DoodadFromId(5),7.0,8.0)"));
    let rows = report.lines().map(String::from).collect::<Vec<_>>();
    let linked =
        format!("{observed}\n{workers}\nvoid cycle(){{UMSD47_IO(true);UMSD47_IO(false);}}");
    ast.verify_doodad_actions(&linked, &rows).unwrap();
    for bad in [
        linked.replace("UMSD47_IO(true);", ""),
        linked.replace("UMSD47_IO(false);", "UMSD47_IO(true);"),
        linked.replace("UMSD47_One(5,save);", "UMSD47_One(6,save);"),
    ] {
        assert!(ast.verify_doodad_actions(&bad, &rows).is_err());
    }
}

#[test]
fn timer_parameters_are_captured_once_without_replacing_shared_inputs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let periodic = r#"/* 🕰 */ trigger gt_Wave;
bool gt_Wave_Func(bool testConds,bool runActions){return true;}
void gt_Wave_Init(){ gt_Wave=TriggerCreate("gt_Wave_Func"); TriggerAddEventTimePeriodic(gt_Wave, 5.0, c_timeGame); }
void umsSourceInit(){gt_Wave_Init();}"#;
    let clock = ast
        .project_clocks(periodic, Default::default(), Some("umsSourceInit".into()))
        .unwrap();
    assert!(
        clock.keys.contains_key("gt_Wave"),
        "{}",
        clock.output.diagnostics
    );
    assert!(!clock.output.code.contains("TriggerAddEventTimePeriodic("));
    assert!(!clock.output.runtime.is_empty());
    let xml = r#"<TriggerData><Root><Item Type="Trigger" Id="T"/></Root>
            <Element Type="Trigger" Id="T"><Identifier>Wave</Identifier><Event Type="FunctionCall" Id="C"/></Element>
            <Element Type="FunctionCall" Id="C"><FunctionDef Library="Ntve" Id="6D565EB4"/><Parameter Id="P"/><Parameter Id="Q"/></Element>
            <Element Type="Param" Id="P"><Value>old</Value></Element></TriggerData>"#;
    let bind = crate::gui::document::clocks::bind;
    let (trimmed, literal) = bind(&mut ast, xml.into(), periodic.into(), &[], &mut []).unwrap();
    assert!(!trimmed.contains("<Event "));
    assert_eq!(literal.keys, clock.keys);
    let dynamic = periodic.replace("5.0", "NextPeriod()");
    let (changed, computed) = bind(&mut ast, xml.into(), dynamic.clone(), &[], &mut []).unwrap();
    assert!(changed.contains(r#"Id="00000049""#), "{changed}");
    assert!(changed.contains("<Value>old</Value>"));
    assert_eq!(changed.matches("NextPeriod()").count(), 1);
    assert_eq!(computed.output.code.matches("NextPeriod()").count(), 1);
    assert!(!computed.output.runtime.contains("NextPeriod()"));
    let shared = xml.replace(
        "</TriggerData>",
        r#"<Library><Event Id="C"/></Library></TriggerData>"#,
    );
    let (same, skip) = bind(&mut ast, shared.clone(), dynamic.clone(), &[], &mut []).unwrap();
    assert_eq!(same, shared);
    assert_eq!(skip.output.code, dynamic);
    assert!(skip.keys.is_empty());
}

#[test]
fn dormant_actions_require_an_unreferenced_callback_in_both_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.syntax,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let source = "int gv_slot = c_invalidDialogControlId; void gf_show(int p){gv_slot=p;}";
    let live = "void InitMap(){gf_show(7);}";
    let names = Default::default();
    let inert = "int gv_slot; void InitMap(){gv_slot=c_invalidDialogControlId; gv_slot=gv_slot;}";
    let proof = ast.dormant_widgets(inert, &names, &[]).unwrap();
    assert_eq!(
        proof.vacant.get("gv_slot").map(String::as_str),
        Some("Control")
    );
    for replacement in [
        "gv_slot=other;",
        "gv_slot=DialogControlLastCreated();",
        "Consume(gv_slot=gv_slot);",
    ] {
        let changed = inert.replace("gv_slot=gv_slot;", replacement);
        assert!(
            ast.dormant_widgets(&changed, &names, &[])
                .unwrap()
                .vacant
                .is_empty(),
            "{changed}"
        );
    }
    let unused = ast.dormant_widgets(source, &names, &[]).unwrap();
    assert!(unused.unused.contains("gf_show"));
    for (export, libraries) in [
        (format!("{source} {live}"), vec![]),
        (source.into(), vec![live.to_owned()]),
        (source.into(), vec!["void DialogDestroy(int id){}".into()]),
        (format!("{source} void broken("), vec![]),
    ] {
        let proof = ast.dormant_widgets(&export, &names, &libraries).unwrap();
        assert!(proof.unused.is_empty());
    }
}

#[test]
fn linked_screen_action_can_invalidate_the_original_startup_proof() {
    use ums_recovery::analysis::triggers::Startup;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let source = r#"int gv_button=c_invalidDialogControlId; trigger button;
            bool handler(bool testConds,bool runActions){return true;}
            void gf_Show(int p){libNtve_gf_DisplayScreenButton(1,null,25,25,0,0,0,button);}
            void InitMap(){button=TriggerCreate("handler");}"#;
    for (extra, expected) in [("", true), ("void Enable(){gf_Show(1);}", false)] {
        let linked = format!("{source} {extra}");
        let tree = ast.project_tree(&linked).unwrap();
        let proof = Startup {
            unused: vec!["gf_Show".into()],
            linked_unused: serde_json::from_value(tree["widgets"]["unusedActions"].clone())
                .unwrap(),
            ..Default::default()
        };
        let rows = ast.startup(linked, proof).unwrap();
        assert_eq!(rows["triggers"].get("button").is_some(), expected, "{rows}");
    }
}

#[test]
fn editor_event_pairing_and_shadowing() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let call = "TriggerAddEventTimer(gt_Expired, gv_wave);";
    let action = format!(
        r#"<Element Type="FunctionCall" Id="A"><ScriptCode Flag="keep">{call}</ScriptCode></Element>"#
    );
    let library = format!("<Library>{action}</Library>");
    let source=format!("timer gv_wave; trigger gt_Expired; bool gt_Expired_Func(bool testConds,bool runActions){{return true;}} void Init(){{{call}}}");
    let xml = format!("<TriggerData>{library}{action}</TriggerData>");
    let (updated, events) =
        crate::gui::document::events::bind(&mut ast, xml.clone(), source.clone()).unwrap();
    assert!(updated.contains(&library));
    assert!(
        updated.contains(r#"<ScriptCode Flag="keep">UMSE_1Bind"#),
        "{updated}"
    );
    assert!(events.code.contains("UMSE_1Bind"));
    assert!(events.runtime.contains("UMSE_IO"));
    let duplicate = source.replace(call, &call.repeat(2));
    let (unchanged, events) =
        crate::gui::document::events::bind(&mut ast, xml.clone(), duplicate.clone()).unwrap();
    assert_eq!(xml, unchanged);
    assert_eq!(duplicate, events.code);
    assert!(events.runtime.is_empty());
    assert!(events.diagnostics.contains("ambiguous"));
}

#[test]
fn region_batch_joins_script_fields_with_aliased_trigger_owners() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("Arena.SC2Map");
    fs::create_dir(&folder).unwrap();
    let script = r#"bool gv_first;
region[3] gv_ring;
trigger gt_Enter;
trigger[2] gv_slots;
int gv_count;
void Bind(trigger owner) {
    gv_count = (gv_count + 1);
    gv_slots[gv_count] = owner;
}
void Toggle(bool flag) {
    if (gv_slots[1] != null) { TriggerEnable(gv_slots[1],flag); }
}
bool gt_Enter_Func(bool testConds, bool runActions) {return true;}
void InitGlobals() { gv_first = true; }
void InitMap() {
    InitGlobals();
    gt_Enter = TriggerCreate("gt_Enter_Func");
    TriggerEnable(gt_Enter,false);
}
void OpenArena() {
    if (gv_first) {
        gv_ring[1] = RegionRect(1.0,2.0,3.0,4.0);
        TriggerAddEventUnitRegion(gt_Enter,null,gv_ring[1],true);
        gv_ring[2] = RegionRect(5.0,6.0,7.0,8.0);
        TriggerAddEventUnitRegion(gt_Enter,null,gv_ring[2],true);
        gv_first = false;
    }
    Bind(gt_Enter);
}
"#;
    for (name, data) in [
        ("MapInfo", ""),
        ("ComponentList.SC2Components", "<Components/>"),
        ("DocumentInfo", "<DocInfo/>"),
        (
            "Triggers",
            r#"<TriggerData><Root><Item Type="Trigger" Id="A"/></Root>
        <Element Type="Trigger" Id="A"><Identifier>Enter</Identifier></Element></TriggerData>"#,
        ),
        ("MapScript.galaxy", script),
    ] {
        fs::write(folder.join(name), data).unwrap();
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let run = || {
        let project = Project::plan(
            &folder,
            crate::project::Options {
                players: Some(vec![1]),
                ..Default::default()
            },
        )
        .unwrap();
        compile(&project, Path::new("unused"), &root, temp.path()).unwrap()
    };
    let module = run();
    assert_eq!(module.regions.batches.batches.len(), 1);
    assert_eq!(module.regions.batches.regions.len(), 2);
    assert!(module.triggers["dispatch"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry[0] == "gv_slots" && entry[2] == serde_json::json!(["gt_Enter"])));
    fs::write(
        folder.join("MapScript.galaxy"),
        script.replace(
            "Bind(gt_Enter);",
            "Bind(gt_Enter); TriggerDestroy(gt_Enter);",
        ),
    )
    .unwrap();
    assert!(run().regions.batches.batches.is_empty());
}

#[test]
fn compile_component_map_without_publishing_or_editing_author_sources() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("Campaign.SC2Map");
    fs::create_dir(&folder).unwrap();
    let xml = r#"<TriggerData><Root><Item Type="Trigger" Id="A"/><Item Type="Trigger" Id="B2"/><Item Type="Variable" Id="V"/></Root>
            <Element Type="Variable" Id="V"><VariableType><Type Value="int"/><ArraySize Value="1"/></VariableType></Element>
            <Element Type="CustomScript" Id="B"><ScriptCode>int[3] progress; int stale;</ScriptCode></Element>
            <Element Type="Trigger" Id="B2"><Identifier>Immediate</Identifier><Action Type="FunctionCall" Id="NOW"/></Element>
            <Element Type="FunctionCall" Id="NOW"><FunctionDef Library="Ntve" Id="00000123"/><ScriptCode>Respond();</ScriptCode></Element>
            <Element Type="Trigger" Id="A"><Identifier>Pay</Identifier>
            <Action Type="FunctionCall" Id="W"/></Element>
            <Element Type="FunctionCall" Id="W"><FunctionDef Library="Ntve" Id="00000242"/></Element></TriggerData>"#;
    let script = r#"include "TriggerLibs/NativeLib"
int[3] progress;
int[2] gv_abcdefghijklmnop;
timer gv_waveTimer;
trigger gt_Pay;
trigger gt_Immediate;
bool gt_Pay_Func(bool testConds, bool runActions) {
    doodad lv_prop;
    if (!runActions) {return true;}
    VisRevealerCreate(1,RegionEntireMap());
    lv_prop = DoodadFromId(5);
    Wait(1.0, c_timeGame);
    if (lv_prop == null) { return false; }
    Reward();
    return true;
}
bool gt_Immediate_Func(bool testConds, bool runActions) {
    // Actions
    if (!runActions) {return true;}
    Respond();
    return true;
}
void InitMap() {
    gt_Immediate=TriggerCreate("gt_Immediate_Func");
    BankLoad("LocalSave",1);
    UserDataSetInt("Shop","Item","Price",0,7);
    DoodadFromId(6);
    gt_Pay = TriggerCreate("gt_Pay_Func");
    TriggerAddEventUnitSelected(gt_Pay,UnitRefFromUnit(UnitFromId(2)),c_playerAny,true);
    TriggerAddEventUnitSelected(gt_Pay,UnitRefFromUnit(UnitFromId(99)),c_playerAny,true);
}
"#;
    for (path, text) in [
        ("MapInfo", ""),
        (
            "Regions",
            r#"<Regions><region id="9"><name value="Base"/></region></Regions>"#,
        ),
        (
            "Objects",
            r#"<Objects><ObjectDoodad Id="5"/><ObjectPoint Id="4"/><ObjectPoint Id="4"/><ObjectUnit Id="2"/></Objects>"#,
        ),
        ("ComponentList.SC2Components", "<Components/>"),
        ("DocumentInfo", "<DocInfo/>"),
        ("Triggers", xml),
        ("MapScript.galaxy", script),
    ] {
        fs::write(folder.join(path), text).unwrap();
    }
    let labels = folder.join("frFR.SC2Data/LocalizedData");
    fs::create_dir_all(&labels).unwrap();
    fs::write(
        labels.join("TriggerStrings.txt"),
        "\u{feff}Variable/Name/V=abcd efgh ijkl mnop",
    )
    .unwrap();
    let original_revision = crate::sources::revision(&folder).unwrap();
    let project = Project::plan(
        &folder,
        crate::project::Options {
            players: Some(vec![1]),
            ..Default::default()
        },
    )
    .unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let snapshot = || {
        crate::components::index(&folder)
            .unwrap()
            .into_iter()
            .map(|(key, path)| (key, crate::components::digest(&path).unwrap()))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = snapshot();
    let module = compile(&project, Path::new("unused"), &root, temp.path()).unwrap();
    assert_eq!(
        module.wait_sites, 1,
        "{:?} {:?} {:?}",
        module.references.doodads, module.output.notes, module.output.runtime.frames.notes
    );
    assert_eq!(module.revision, original_revision);
    assert!(module
        .fields
        .iter()
        .all(|(path, _, _)| path != "gt_UMSStart" && path != "progress[i0]"));
    assert_eq!(module.pins["gv_abcdefghijklmnop[i0]"], "V");
    assert!(module
        .fields
        .iter()
        .any(|(path, kind, _)| path == "gv_abcdefghijklmnop[i0]" && kind == "int"));
    let artifact = module.artifact();
    let summary = module.transfer_summary();
    assert_eq!(summary["countdowns"]["gv_waveTimer"], "timer");
    assert_eq!(summary["clockIssues"], serde_json::json!([]));
    assert_eq!(
        summary["values"],
        artifact["typedValues"]["steps"].as_array().unwrap().len()
    );
    assert!(summary.get("runtime").is_none());
    assert_eq!(
        summary["xmlControls"].as_array().unwrap().len(),
        artifact["xmlControls"]["steps"].as_array().unwrap().len()
    );
    assert_eq!(summary["xmlIssues"], serde_json::json!([]));
    let user = &artifact["fieldInventory"]["userData"];
    assert_eq!(
        user["fields"],
        serde_json::json!([[r#""Shop""#, r#""Price""#, "Int", "Int"]])
    );
    for key in ["save", "check", "restore"] {
        assert_eq!(user[key].as_array().unwrap().len(), 1);
    }
    let refs = &artifact["references"];
    assert_eq!(refs["banks"], serde_json::json!(["LocalSave"]));
    assert_eq!(refs["doodads"], serde_json::json!([5]));
    assert_eq!(refs["points"], serde_json::json!([]));
    assert_eq!(refs["units"], serde_json::json!([2]));
    assert_eq!(refs["regions"], serde_json::json!([9]));
    assert_eq!(
        artifact["fieldInventory"]["timerFields"],
        serde_json::json!(["gv_waveTimer"])
    );
    assert!(artifact["fieldInventory"]["startup"]["triggers"].is_object());
    let placed = artifact["presentation"]["placedListeners"]
        .as_array()
        .unwrap();
    assert_eq!(placed.len(), 1, "{placed:?}");
    assert_eq!(placed[0][2], "2");
    assert_eq!(artifact["presentation"]["pauseGuards"], 1);
    assert!(module.output.xml.contains("UMSX_Held()"));
    assert!(module.output.code.contains("UMSX_Held()"));
    let fields = artifact["scriptStorage"]["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0][0], "progress[i0]");
    assert_eq!(module.output.runtime.frames.workers.len(), 1);
    let runtime = &module.output.runtime.frames.script;
    assert!(runtime.contains("if (value==DoodadFromId(5)) { return 1; }"));
    assert!(!runtime.contains("DoodadFromId(6)"));
    assert!(runtime.contains("void UMSR47_LoadVision()"));
    let calls = runtime
        .lines()
        .chain(module.output.code.lines())
        .chain(module.includes.iter().flat_map(|(_, body)| body.lines()))
        .filter(|line| line.contains("VisRevealerCreate(1,"))
        .collect::<Vec<_>>();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        calls[0].contains("UMSR47_VisRevealerCreate(1,UMSR47_RegionEntireMap())"),
        "{calls:?}"
    );
    assert!(module.vision.capture.contains(&"UMSR47_SaveVision();"));
    assert!(module.vision.restore.contains(&"UMSR47_LoadVision();"));
    assert_eq!(
        module
            .output
            .runtime
            .frames
            .script
            .matches("Reward();")
            .count(),
        1
    );
    assert_eq!(before, snapshot());
    assert!(!project.target.exists());
}

#[test]
fn native_build_links_array_and_wait_before_publication() {
    // Match the stack size used by both native entry points.
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(build_array_and_wait)
        .unwrap()
        .join()
        .unwrap();
}

fn build_array_and_wait() {
    use crate::build::Compiler as _;
    let temp = tempfile::tempdir().unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let input = temp.path().join("Source.SC2Map");
    let target = temp.path().join("Result.SC2Map");
    fs::create_dir(&input).unwrap();
    let xml = r#"<TriggerData><Root><Item Type="CustomScript" Id="B"/><Item Type="Trigger" Id="A"/></Root>
            <Element Type="CustomScript" Id="B"><ScriptCode>int[3] progress; bool running;</ScriptCode></Element>
            <Element Type="Trigger" Id="A"><Identifier>Advance</Identifier><Action Type="FunctionCall" Id="W"/></Element>
            <Element Type="FunctionCall" Id="W"><FunctionDef Library="Ntve" Id="00000123"/><ScriptCode>progress[1]=1; running=true; Wait(8.0,c_timeGame); progress[1]=2; running=false;</ScriptCode></Element></TriggerData>"#;
    let script = r#"include "TriggerLibs/NativeLib"
int[3] progress;
bool running;
trigger gt_Advance;
bool gt_Advance_Func(bool testConds, bool runActions) {
    if (!runActions) {return true;}
    progress[1]=1;
    running=true;
    Wait(8.0,c_timeGame);
    progress[1]=2;
    running=false;
    return true;
}
void InitMap() {
    gt_Advance=TriggerCreate("gt_Advance_Func");
    TriggerAddEventMapInit(gt_Advance);
}
"#;
    for (name, text) in [
        ("MapInfo", ""),
        ("ComponentList.SC2Components", "<Components/>"),
        ("DocumentInfo", "<DocInfo/>"),
        ("Triggers", xml),
        ("MapScript.galaxy", script),
    ] {
        fs::write(input.join(name), text).unwrap();
    }
    let project = Project::plan(
        &input,
        crate::project::Options {
            players: Some(vec![1]),
            ..Default::default()
        },
    )
    .unwrap();
    let revision = crate::sources::revision(&input).unwrap();
    let compiler = native::Native {
        adapter: Path::new("unused"),
        data: &data,
        base: temp.path(),
    };
    // Each run owns a new staging folder. Startup binding edits the staged
    // MapScript before the transfer plan can be linked.
    let rejected = temp.path().join("Stale.SC2Map");
    let staged = temp.path().join("Staged.SC2Map");
    crate::archive::copy_tree(&input, &rejected).unwrap();
    crate::archive::copy_tree(&input, &staged).unwrap();
    let next = temp.path().join("Rejected.SC2Map");
    let stale = compiler
        .compile(&project, &rejected, &next, "different revision")
        .unwrap_err();
    assert!(
        stale.to_string().contains("changed during compilation"),
        "{stale}"
    );
    assert!(!next.exists());
    compiler
        .compile(&project, &staged, &target, &revision)
        .unwrap();
    let code = crate::xml::read(&target.join("MapScript.galaxy")).unwrap();
    for needle in [
        "UMS_SaveInt(k,progress[i0])",
        "progress[i0]=UMS_LoadInt(k)",
        "UMS_SaveBool(k,running)",
        "running=UMS_LoadBool(k)",
        "UMSW_Park(1,1,",
        "UMSX_Bind(24,TriggerCreate(\"UMS_AutoCheckFields\"))",
    ] {
        assert_eq!(code.matches(needle).count(), 1, "{needle}");
    }
    assert!(target.join("Triggers").exists());
    assert_eq!(
        fs::read_to_string(input.join("MapScript.galaxy")).unwrap(),
        script
    );
    assert_eq!(fs::read_to_string(input.join("Triggers")).unwrap(), xml);
}

#[test]
fn permanent_marker_without_a_release_requires_one_private_elapsed_event() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let src = r#"int gv_pointer;
trigger gt_E;
void InitGlobals(){gv_pointer=c_invalidPingId;}
bool gt_E_Func(bool testConds,bool runActions){
    if(!runActions){return true;}
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Signal",Point(5,6),Color(1,2,3),0.0,270.0);
    gv_pointer=PingLastCreated();
    Wait(3.0,c_timeGame);
    return true;
}
void gt_E_Init(){
    gt_E=TriggerCreate("gt_E_Func");
    TriggerAddEventTimeElapsed(gt_E,12.0,c_timeGame);
}
void InitTriggers(){gt_E_Init();}
void InitMap(){InitGlobals();InitTriggers();}"#;
    let mut accepted = |s: &str| ast.marker_plan(s).unwrap().checked.contains("gv_pointer");
    assert!(accepted(src));
    for broken in [
        src.replace("TimeElapsed", "TimePeriodic"),
        src.replace("gt_E_Init();", "gt_E_Init();gt_E_Init();"),
        src.replace("0.0,270.0", "524287.0,270.0"),
        src.replace("if(!runActions)", "if(TriggerIsEnabled(gt_E))"),
        format!("{src} void Again(){{gt_E_Func(false,true);}}"),
        format!("{src} void Alias(){{int other=gv_pointer;}}"),
        format!("{src} void Again(){{TriggerExecute(gt_E,false,false);}}"),
        format!("{src} void Reset(){{PingDestroyAll();}}"),
        format!("{src} void Other(){{TriggerCreate(\"gt_E_Func\");}}"),
        src.replace(
            "gv_pointer=PingLastCreated();",
            "while(true){gv_pointer=PingLastCreated();}",
        ),
    ] {
        assert!(!accepted(&broken), "{broken}");
    }
}

#[test]
fn respawn_window_rebinds_an_event_index_without_replaying_the_event() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let tools = frontend(&root).unwrap();
    let mut compiler = Compiler::new(&tools).unwrap();
    let mut ast = Analysis {
        frontend: &tools,
        worker: &mut compiler.worker,
        cache: &compiler.cache,
        policy: Policy::Memory,
    };
    let src = r#"timer[17] gv_clock; int[17] gv_win;
void Show() {
    TimerWindowCreate(gv_clock[EventPlayer()],StringExternal("Title"),false,false);
    gv_win[EventPlayer()] = TimerWindowLastCreated();
    TimerWindowSetAnchor(TimerWindowLastCreated(),c_anchorCenter,0,0);
    TimerWindowSetFormat(TimerWindowLastCreated(),StringToText("<sectotal/>"));
    TimerWindowShow(TimerWindowLastCreated(),PlayerGroupSingle(EventPlayer()),true);
}"#;
    let recipes = ast.window_templates(src).unwrap();
    let template = recipes["gv_win[]"].as_ref().unwrap();
    assert!(template.contains("gv_clock[i0]") && template.contains("gv_win[i0]"));
    assert!(template.contains("TimerWindowSetFormat") && template.contains("TimerWindowSetAnchor"));
    assert!(!template.contains("EventPlayer") && !template.contains("TimerWindowShow"));
    for case in [
        src.replace("gv_clock[EventPlayer()]", "gv_clock[other]"),
        src.replace("EventPlayer()", "NextPlayer()"),
        format!("{src} int EventPlayer(){{return 1;}}"),
        src.replace("gv_win[EventPlayer()]", "gv_win[EventPlayer()+1]"),
    ] {
        assert!(ast.window_templates(&case).unwrap().is_empty(), "{case}");
    }
}
