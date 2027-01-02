use super::*;

#[test]
fn scroll_checks_need_the_same_published_child_and_wait_steps() {
    let slots = "ScrollSlot50\t86\tuwDatacontrol1\tline\t4,7\n";
    let review = "ChildPresence48\tControl\tline\tparent\n";
    let key = crate::keys::binding_key("line", "Control");
    let bound = scroll(SCROLL_CHECKS, slots, review).unwrap();
    assert!(bound.contains(&format!(
        r#"owner==86 && !UMSF50_ScrollSlot(k+"control1","{key}","#,
    )));
    assert!(bound.contains("step==4") && bound.contains("step==7"));
    assert!(!bound.contains(SCROLL_CHECKS));
    assert!(
        scroll(SCROLL_CHECKS, slots, &review.replace("line", "other"))
            .unwrap()
            .is_empty()
    );
    assert!(scroll(&SCROLL_CHECKS.repeat(2), slots, review).is_err());
}

fn make(id: u32, code: &str, fields: &[(&str, u32)]) -> Worker {
    (
        id,
        format!("gt_{id}"),
        code.into(),
        3,
        fields.iter().map(|(k, n)| (k.to_string(), *n)).collect(),
    )
}
fn frames(workers: Vec<Worker>) -> Input {
    Input {
        workers,
        ..Input::default()
    }
}

#[test]
fn global_cinema_uses_explicit_markers_and_validates_before_replay() {
    let mut input = frames(vec![make(1, "", &[])]);
    let (unchanged, _) = compile(frames(vec![make(1, "", &[])])).unwrap();
    assert!(!unchanged.contains("UWGlobalCinema"));
    input.global_cinema = true;
    let (script, _) = compile(input).unwrap();
    assert_eq!(
        script
            .matches("UMS_SaveInt(\"UWGlobalCinema\",1+BoolToInt(uwGlobalCinema))")
            .count(),
        1
    );
    assert!(script.contains("mode==1 || mode==2"));
    let validate = script.split_once("bool UMSW_Validate(").unwrap().1;
    assert!(validate.contains("if (!UMSW_CheckCinema()) { return false; }"));
    let load = script.split_once("bool UMSW_Load(").unwrap().1;
    let check = load.find("if (!UMSW_Validate(false,true))").unwrap();
    let mode = load.find("UMSW_RestoreCinema();").unwrap();
    assert!(check < mode && mode < load.find("uwEpoch+=1;").unwrap());
}

#[test]
fn slot_counts_are_maxima_and_owners_are_slot_specific() {
    let input = frames(vec![
        make(2, "", &[("unit", 1), ("control", 2)]),
        make(4, "", &[("unit", 2), ("control", 1)]),
    ]);
    let (rt, _) = compile(input).unwrap();
    assert!(rt.contains("unit[513] uwDataunit2;"));
    assert!(!rt.contains("uwDataunit3"));
    assert!(rt.contains("if (uwOwner[i]==4) {\n        k=key+\"unit2\";"));
    assert!(rt.contains("if ((owner==2) && !UMSW48_ValidControlKey(k+\"control2\"))"));
}

#[test]
fn runtime_rejects_missing_layout_and_unknown_template_variables() {
    assert!(compile(frames(vec![make(1, "", &[("doodad", 1)])])).is_err());
    assert!(compile(frames(vec![make(1, "", &[("unknown", 1)])])).is_err());
    assert!(expand("@unbound", &Values::new()).is_err());
    let substitutions = Values::from([("caption", "@ownerSlots 👋".to_string())]);
    assert_eq!(
        expand("@caption", &substitutions).unwrap(),
        "@ownerSlots 👋"
    );
}

#[test]
fn cursor_is_checked_before_mutating_a_parked_loop() {
    let mut input = frames(vec![make(
        7,
        "    uwLoop[uwSlot]=IntLoopCurrent(); // cursor 2\n",
        &[],
    )]);
    input.independent = true;
    let (runtime, _) = compile(input).unwrap();
    assert!(runtime.contains("uwStep[i]==2"));
    assert!(runtime.contains("owner==7 && (step==2)"));
    assert!(runtime.contains("Missing loop cursor"));
    assert!(runtime.contains("UMSW_GameNow()"));
}

#[test]
fn nested_workers_require_one_corresponding_park() {
    let body="bool A(){\n    int uwSlot;\n    uwSlot=UMSW_Claim(3);\n        uwSlot=UMSW_Park(3,2,uwDelay,t);\n    if (!UMSW_Call(uwSlot,t)) { return true; }\n    return true;\n}";
    let (rt, w) = compile(frames(vec![make(3, body, &[])])).unwrap();
    assert!(rt.contains("owner==3 && step==2"));
    assert!(w[0].contains("\n        if (uwSlot>0) { uwParentId[uwSlot]=uwParent; }"));
    assert!(compile(frames(vec![make(3, "UMSW_Call(uwSlot,t);", &[])])).is_err());
    let (_, w) = compile(frames(vec![make(
        4,
        "string s=\"UMSW_Call(uwSlot,t)\";",
        &[],
    )]))
    .unwrap();
    assert!(!w[0].contains("uwParent"));
}

#[test]
fn countdown_aliases_bind_individually() {
    let src="UMSD_Start(x);\nUMSD_Bind(t, i);\nitems[udIndex[t]].clock = udWindow[t];\nUMSD_Bind(t, j);\nother[udIndex[t]] = udWindow[t];";
    let (rt, workers) = compile(frames(vec![make(2, src, &[])])).unwrap();
    assert!(workers[0].contains("UMSD_Bind(t, i,1);"));
    assert!(workers[0].contains("UMSD_Bind(t, j,2);"));
    assert!(rt.contains("items[udIndex[i]].clock"));
    assert!(rt.contains("other[udIndex[i]]"));
}

#[test]
fn wide_conditions_keep_order() {
    let terms = (0..512).map(|p| format!("x=={p}")).collect::<Vec<_>>();
    let test = any_of(terms.clone());
    assert_eq!(test.replace(['(', ')'], ""), terms.join(" || "));
    assert!(test.starts_with("(("));
}
