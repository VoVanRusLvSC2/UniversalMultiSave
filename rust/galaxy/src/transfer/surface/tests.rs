use super::*;

fn field(path: &str, kind: &str, phase: Phase) -> Row {
    Plan::default().row(path, kind, vec![], phase).unwrap()
}

#[test]
fn transparent_curve_requires_binding_and_checked_journal() {
    let plan = Plan::default();
    let row = field("hud.blur", "Control", Phase::Save);
    let mut control = Control {
        frames: Some(vec![Frame {
            axes: vec![],
            kind: "panel".into(),
            layout: "path".into(),
        }]),
        external: true,
        transparent: true,
        transition: true,
        ..Default::default()
    };
    let output = control.capture(&plan, &row, "k").unwrap();
    for (phase, body) in [
        output.code,
        output.checks.join("\n"),
        output.readback.join("\n"),
    ]
    .iter()
    .enumerate()
    {
        assert!(
            body.contains("UMSF50_Opacity(")
                && body.contains(&format!("hud.blur,panel,path,{phase})"))
        );
    }
    let prepare = control.prepare(&plan, &field("hud.blur", "Control", Phase::Prepare));
    assert!(prepare
        .code
        .contains("UMSF49_RestoreTransparent(k,hud.blur)"));
    control.transparent = false;
    assert!(control.capture(&plan, &row, "k").is_err());
}

#[test]
fn anchor_cannot_overwrite_capture_or_passive_layout() {
    let row = field("gv_badge", "Control", Phase::Save);
    let data = Control {
        frames: Some(vec![Frame {
            axes: vec![],
            kind: "image".into(),
            layout: "stock".into(),
        }]),
        panel: Some(("size".into(), Panel::Sized)),
        position: Some(Position {
            panel: Some(("gv_panel".into(), "anchor".into())),
            ..Default::default()
        }),
        external: true,
        passive: true,
        surface: Some(("surface".into(), "3".into())),
        ..Default::default()
    };
    let out = data.capture(&Plan::default(), &row, "key").unwrap();
    assert!(out.code.starts_with("if (!UMSF49_SizedPanel("));
    assert!(out.code.contains(",gv_badge,size,0))"));
    for (phase, body) in [out.code, out.checks.join("\n"), out.readback.join("\n")]
        .iter()
        .enumerate()
    {
        assert!(body.contains(&format!("gv_badge,image,stock,{phase})")));
        assert!(body.contains(&format!("gv_badge,surface,3,{phase})")));
    }
    assert!(out
        .readback
        .iter()
        .any(|s| s.contains("gv_panel,anchor,false")));
}

#[test]
fn literal_markers_survive_and_missing_passive_layout_is_an_error() {
    let data = Control {
        worker: Some(("panel".into(), "MakeImage(panel)".into())),
        passive: true,
        ..Default::default()
    };
    let row = field("gv_child", "Control", Phase::Save);
    assert!(data.capture(&Plan::default(), &row, "k").is_err());
    let capture = r#"log("@child @parent @create");"#;
    assert!(
        worker_image("gv_child", data.worker.as_ref().unwrap(), Some(capture)).ends_with(capture)
    );
}

#[test]
fn retiring_an_absent_window_does_not_replay_a_constructor() {
    let dialog = Dialog {
        window: true,
        atomic: Some(vec!["gv_child".into()]),
        ..Default::default()
    };
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let row = field("gv_panel", "Dialog", Phase::Prepare);
    let result = dialog.emit(&plan, &row).unwrap();
    assert!(result.code.contains("UMSF49_ResolveWindow"));
    assert!(result.code.contains("else if (!UMS_LoadBool"));
    assert_eq!(result.code.matches("UMSX_Retire").count(), 1);
    let row = field("gv_panel", "Dialog", Phase::Save);
    let result = dialog.emit(&plan, &row).unwrap();
    assert!(result
        .checks
        .iter()
        .any(|s| s.contains("UMSF50_FamilySlot")));
}

#[test]
fn sparse_slot_only_forgets_a_previous_registration_once() {
    let row = field("gv_button", "Control", Phase::Refresh);
    let body = refresh(&row, true);
    assert!(body.contains("UMSW_Track(k,gv_button)"));
    assert!(body.contains("else if (DataTableValueExists"));
    assert!(body.contains("UMS_RegisterControl(k,0)"));
    assert_eq!(body.matches("DataTableValueRemove").count(), 1);
}
