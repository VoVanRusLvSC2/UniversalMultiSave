use super::*;

const LIVE: &str = r#"
Record world;
void Show() {
    libNtve_gf_CreateActorAtPoint("Flare",PointFromId(14));
    world.icons[1]=libNtve_gf_ActorLastCreated();
    UMSX_Observe("ab9a12223c0d046a","3ac7f802a6d942be");
}
void Hide(){
    if(world.icons[1]!=null){ActorSend(world.icons[1],"Destroy");world.icons[1]=null;}
    UMSX_Observe("ab9a12223c0d046a","absent");
}
"#;
const REPAINT: &str = r#"bool UMSX_Repaint(bool testConds,bool runActions){
    if(world.icons[1]!=null){ActorSend(world.icons[1],"Destroy");world.icons[1]=null;}
    n=UMSX_LoadPresentation();while(i<n){key=UMSX_Read(i);matched=false;
        if(key=="3ac7f802a6d942be"){
            libNtve_gf_CreateActorAtPoint("Flare",PointFromId(14));
            world.icons[1]=libNtve_gf_ActorLastCreated();
            matched=true;
        }
        UMSX_Result(matched); i+=1;
    }
    return true;
}"#;

fn compile(src: &str, replay: &str) -> Option<(String, Vec<String>)> {
    let mut rows = vec![format!("Partial\tactor\tworld.icons[i0]\t{PARTIAL}")];
    let mut checks = vec![];
    let mut hooks = Hooks::new();
    let helpers = plan(
        [src].into_iter(),
        replay,
        &mut rows,
        &mut Schema::default(),
        &mut checks,
        &mut hooks,
    )
    .unwrap()?;
    Some((
        format!(
            r#"{src}
        {replay}
        {helpers}
        bool UMS_AutoCapture(bool testConds,bool runActions){{ {} UMSX_SavePresentation();return true;}}
        bool UMS_AutoCheckFields(bool testConds,bool runActions){{ {} return true;}}
        void UMS_BindScenario(){{ UMSX_Bind(17,TriggerCreate("UMSX_Repaint")); {} }}
    "#,
            hooks["capture"][0], checks[0], hooks["install"][0]
        ),
        rows,
    ))
}

#[test]
fn no_credit_for_escaped_or_unpaired_slots() {
    for change in [
        "Copy(world.icons[1]);",
        "world.icons[1]=null;",
        "world=other;",
        "Copy(world.icons[x]);",
        "ActorSend(world.icons[1],\"AnimPlay Stand\");",
    ] {
        assert!(compile(&format!("{LIVE}void Escape(){{{change}}}"), REPAINT).is_none());
    }
    assert!(compile(&LIVE.replace("PointFromId(14)", "Calc()"), REPAINT).is_none());
    assert!(compile(LIVE, &REPAINT.replace("Flare", "Beam")).is_none());
    assert!(compile(&LIVE.replace("absent", "wrong"), REPAINT).is_none());
}

#[test]
fn linked_script_needs_matching_worker_slot_and_phases() {
    let (src, rows) = compile(LIVE, REPAINT).unwrap();
    let run = |s: &str| verify(&tokens(s).unwrap(), &rows, std::iter::empty());
    run(&src).unwrap();
    for (from, to) in [
        (CAPTURE, ""),
        (PREFLIGHT, ""),
        (INSTALL, ""),
        ("PointFromId(14)", "PointFromId(18)"),
        ("world.icons[1]=null;", "world.icons[2]=null;"),
        ("actual=2", "actual=1"),
        ("absent", "other"),
    ] {
        let damaged = src.replacen(from, to, 1);
        assert_ne!(damaged, src);
        assert!(run(&damaged).is_err(), "{from}");
    }
    assert!(verify(
        &tokens(&src).unwrap(),
        &rows,
        ["void F(){Copy(world.icons[1]);}"].into_iter()
    )
    .is_err());
}
