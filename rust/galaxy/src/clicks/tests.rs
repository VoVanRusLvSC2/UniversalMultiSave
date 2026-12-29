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
