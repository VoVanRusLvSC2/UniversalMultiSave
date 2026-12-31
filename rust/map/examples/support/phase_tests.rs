use super::{verify_panel_order, verify_with_layouts};

#[test]
fn retained_children_follow_their_parent_and_each_other() {
    let rows = [
        "PanelOrder49\tControl\tpanel\ticon,label".into(),
        "PanelRepair49\tControl\ticon\tpanel\tImage\tTemplate".into(),
    ];
    assert!(verify_panel_order(&rows, ["panel", "icon", "label"].into_iter()).is_ok());
    for bad in [
        ["panel", "label", "icon"],
        ["icon", "panel", "label"],
        ["panel", "icon", "unrelated"],
    ] {
        assert!(verify_panel_order(&rows, bad.into_iter()).is_err());
    }
    assert!(verify_panel_order(&rows[1..], ["icon", "panel"].into_iter()).is_err());
}

#[test]
fn suspended_controls_require_links_in_both_directions_and_separate_guards() {
    for tag in ["FrameField50", "FrameCells55"] {
        verify_suspended_control(tag);
    }
}

fn verify_suspended_control(tag: &str) {
    let descriptor = serde_json::json!({
        "steps":[], "checks":[], "readback":[],
        "scalar":{"steps":[], "guards":[], "report":[], "retained":{
        "report":["DirectClaim48\tControl\tbadge\tOwner",format!("{tag}\tControl\tbadge\t7\tint1\tImage\t0\tbadge=1")],
        "steps":[["badge","Capture();","Rebind();","","Validate();","Readback();","Link();",""]],
        "isolated":{}, "checks":[], "verification":[], "links":[], "surfaces":[]
    }}});
    let script = "void UMS_AutoSave(){Capture();Link();}
        bool UMS_AutoCheckFields(){Validate();return true;}
        void UMS_AutoPrepareFields(){Rebind();Link();}
        void UMSX_Prepare(){Readback();}";
    let check = |script: &str| {
        verify_with_layouts(&[], &[], None, None, None, Some((&descriptor, &[])), script)
    };
    check(script).unwrap();
    for (fragment, reduced) in [
        ("Capture();Link();", "Capture();"),
        ("Rebind();Link();", "Rebind();"),
        ("Validate();", ""),
        ("Readback();", ""),
    ] {
        let missing = script.replace(fragment, reduced);
        assert!(check(&missing).is_err(), "missed removal in {fragment}");
        assert!(check(&script.replace(fragment, &fragment.repeat(2))).is_err());
    }
}
