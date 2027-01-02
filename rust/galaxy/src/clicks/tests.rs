use super::{dispatch::tokens, indexed_path, packed::verify, Evidence};
use crate::transfer::{Names, Routes};

fn callback(body: &str) -> String {
    format!(
        r#"bool Pick(bool c,bool a){{ {body} return true; }}
        void Init(){{gt=TriggerCreate("Pick");
            TriggerAddEventDialogControl(gt,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
        }}"#
    )
}

#[test]
fn direct_child_keeps_event_direction_and_owner() {
    let fields = Names::from(["panel.item".into()]);
    let owners = Routes::from([("gt".into(), "Pick".into())]);
    for (event, tag) in [
        ("Click", "ChildReverseClick57"),
        ("MouseEnter", "ChildPointer50"),
    ] {
        let mut proof = Evidence::default();
        proof
            .events
            .reverse
            .push(("Pick".into(), "panel.item".into()));
        if event == "Click" {
            proof.listeners.insert("gt".into(), 1);
        } else {
            proof.events.pointers =
                std::collections::HashMap::from([("gt".to_owned(), event.to_owned())]).into();
        }
        let mut rows = proof.describe(&owners, &fields, &Names::new(), true);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].starts_with(tag));
        rows.push("ChildPresence48\tControl\tpanel.item\tpanel.win".into());
        let source = callback("if(panel.item==EventDialogControl()){Apply();}")
            .replace("EventTypeClick", &format!("EventType{event}"));
        let check = |s: &str| verify(&tokens(s).unwrap(), &rows);
        assert_eq!(check(&source), Ok(1));
        for bad in [
            source.replace(
                "panel.item==EventDialogControl()",
                "EventDialogControl()==panel.item",
            ),
            source.replace("panel.item", "other.item"),
            source.replace("c_playerAny", "2"),
            source.replace("==", "!="),
        ] {
            assert!(check(&bad).is_err(), "{bad}");
        }
        rows.pop();
        assert!(verify(&tokens(&source).unwrap(), &rows).is_err());
    }
}

#[test]
fn indexed_checked_event_does_not_require_a_click_subscription() {
    let fields = Names::from(["panel.box[i0]".into()]);
    let owners = Routes::from([("gt".into(), "Pick".into())]);
    let mut proof = Evidence::default();
    proof.events.checks = std::collections::HashMap::from([("gt".into(), 1)]).into();
    proof
        .events
        .indexed
        .push(("Pick".into(), "panel.box[i]".into()));
    let mut rows = proof.describe(&owners, &fields, &fields, false);
    assert_eq!(
        rows,
        ["ProjectedChecked49\tControl\tpanel.box[i0]\tgt\tPick\tpanel.box[i]\t1"]
    );
    rows.push("LiveControl48\tControl\tpanel.box[i0]".into());
    let source = callback("if(EventDialogControl()==panel.box[i]){Apply();}")
        .replace("EventTypeClick", "EventTypeChecked");
    let check = |body: &str| verify(&tokens(body).unwrap(), &rows);
    assert_eq!(check(&source), Ok(1));
    for bad in [
        source.replace("EventTypeChecked", "EventTypeClick"),
        source.replace("[i]", "[j]"),
        source.replace("c_playerAny", "3"),
        source.replace("==", "!="),
    ] {
        assert!(check(&bad).is_err());
    }
    proof.events.checks = std::collections::HashMap::from([("gt".into(), 2)]).into();
    assert!(proof.describe(&owners, &fields, &fields, false).is_empty());
}

#[test]
fn keep_dynamic_operands_separate_from_projected_storage() {
    assert_eq!(
        indexed_path("gv_r[EventPlayer()].page[IntLoopCurrent()][12]"),
        "gv_r[i0].page[i1][i2]"
    );
    assert_eq!(
        indexed_path("gv_r[Next()].item[4]"),
        "gv_r[Next()].item[i0]"
    );
    let mut ev = Evidence::default();
    ev.listeners.insert("gt".into(), 1);
    ev.events
        .indexed
        .push(("Pick".into(), "gv_r[EventPlayer()]".into()));
    let mut names = Routes::from([("gt".into(), "Pick".into())]);
    let fields = Names::from(["gv_r[i0]".into()]);
    let rows = ev.describe(&names, &fields, &fields, false);
    assert_eq!(
        rows,
        ["IndexedClick49\tControl\tgv_r[i0]\tgt\tPick\tgv_r[EventPlayer()]\t1"]
    );
    names.insert("gt2".into(), "Pick".into());
    assert!(ev.describe(&names, &fields, &fields, false).is_empty());
}

#[test]
fn local_dispatch_must_park_under_the_claimed_frame_and_trigger() {
    let rows = vec![
        "LiveControl48\tControl\tgv_button".into(),
        "LocalClick49\tControl\tgv_button\tgt\tPick\tgv_button\t1\tchoice".into(),
    ];
    let source = callback("UMSW_Run2();")
        + r#"bool UMSW_Run2(){
        int choice;
        uwSlot=UMSW_Claim(2);
        if(uwSlot>0){uwEventDialogControl=uwDatacontrol1[uwSlot];}
        else{uwEventDialogControl=EventDialogControl();}
        if(uwPc==0){choice=uwEventDialogControl;}
        if(uwPc==0 || false){
            if(false || (uwPc==0 && (choice==gv_button))){Apply();}
        }
        uwSlot=UMSW_Park(2,1,uwDelay,gt);
        if(uwSlot>0){uwDatacontrol1[uwSlot]=uwEventDialogControl;}
        return true;
    }"#;
    let check = |s: &str| verify(&tokens(s).unwrap(), &rows);
    assert_eq!(check(&source), Ok(1));
    let nested = source
        .replace("Claim(2);", "Claim(2);uwParent=UMSW_Parent(gt,uwSlot);")
        .replace(
            "uwDelay,gt);",
            "uwDelay,gt);if(uwSlot>0){uwParentId[uwSlot]=uwParent;}",
        );
    assert_eq!(check(&nested), Ok(1));
    for bad in ["uwParentId[other]=uwParent;", "uwParentId[uwSlot]=0;", ""] {
        assert!(check(&nested.replace("uwParentId[uwSlot]=uwParent;", bad)).is_err());
    }
    for bad in [
        "Parent(other,uwSlot)",
        "Parent(gt,other)",
        "Parent(gt,uwSlot);uwParent=UMSW_Parent(gt,uwSlot)",
    ] {
        assert!(check(&nested.replace("Parent(gt,uwSlot)", bad)).is_err());
    }
    for (a, b) in [
        ("UMSW_Run2", "UMSW_Run3"),
        ("Claim(2)", "Claim(1)"),
        ("Park(2", "Park(4"),
        ("uwDelay,gt", "uwDelay,other"),
        ("uwDatacontrol1[uwSlot]=", "uwDatacontrol2[uwSlot]="),
        ("choice=uwEventDialogControl", "choice=other"),
        ("choice==gv_button", "choice==other"),
        ("if(uwSlot>0){uwDatacontrol1", "if(uwSlot<0){uwDatacontrol1"),
    ] {
        assert!(check(&source.replace(a, b)).is_err(), "{a}");
    }
}

#[test]
fn suspended_click_must_use_the_same_event_columns() {
    let rows = vec![
        "LiveControl48\tControl\tgv_item[i0]".into(),
        "IndexedClick49\tControl\tgv_item[i0]\tgt\tPick\tgv_item[EventPlayer()]\t1".into(),
    ];
    let source = callback("UMSW_Run2();")
        + r#"bool UMSW_Run2(){
        uwParent=UMSW_Parent(gt,uwSlot);
        if(uwPc!=0){
            uwEventDialogControl=uwDatacontrol1[uwSlot];
            uwEventPlayer=uwDataplayer2[uwSlot];
        }else{
            uwEventDialogControl=EventDialogControl();
            uwEventPlayer=EventPlayer();
        }
        if(uwEventDialogControl==gv_item[uwEventPlayer]){
            uwDatacontrol1[uwSlot]=uwEventDialogControl;
            uwDataplayer2[uwSlot]=uwEventPlayer;
        }
        return true;
    }"#;
    let check = |s: &str| verify(&tokens(s).unwrap(), &rows);
    assert_eq!(check(&source), Ok(1));
    for (from, to) in [
        ("uwDataplayer2[uwSlot]=", "uwDataplayer3[uwSlot]="),
        (
            "uwEventPlayer=EventPlayer();",
            "uwEventPlayer=EventPlayer();uwEventPlayer=3;",
        ),
        ("uwDatacontrol1[uwSlot]=", "uwDatacontrol1[otherSlot]="),
        ("c_playerAny", "3"),
        ("UMSW_Parent(gt,", "UMSW_Parent(other,"),
        ("gv_item[uwEventPlayer]", "gv_item[EventPlayer()]"),
    ] {
        assert!(check(&source.replace(from, to)).is_err(), "{from}");
    }
}

#[test]
fn unmatched_report_and_literals_cannot_supply_a_live_comparison() {
    let good = callback("if(EventDialogControl()==panel[2]){Choose();}");
    let rows = vec![
        "LiveControl48\tControl\tpanel[i0]".into(),
        "ClickRoute48\tControl\tpanel[i0]\tgt\tPick\tpanel[2]\t1".into(),
    ];
    assert_eq!(verify(&tokens(&good).unwrap(), &rows), Ok(1));
    let bad = callback(
        r#"string msg="EventDialogControl()==panel[2]"; if(EventDialogControl()==panel[1]){Choose();}"#,
    );
    assert!(verify(&tokens(&bad).unwrap(), &rows).is_err());
    let mut duplicate = rows.clone();
    duplicate.push(rows[1].clone());
    assert!(verify(&tokens(&good).unwrap(), &duplicate).is_err());
}
