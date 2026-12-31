//! Exercise the generated Galaxy statements with simulated engine hooks.
//! The XML type, path and vacancy checks are the production functions.
use super::{Control, Frame, Phase, Plan};

#[path = "../../../../../recovery/tests/support/galaxy_functions.rs"]
mod galaxy_functions;

#[test]
fn replay_localized_frames_across_sessions_and_reject_bad_bindings() {
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut script = String::new();
    for (source, symbol) in [
        (
            include_str!("../../../../../../src/ums_scenario/galaxy/ExternalLayout49.galaxy"),
            "UMSF49_SaveLayout",
        ),
        (
            include_str!("../../../../../../src/ums_scenario/galaxy/PassiveLayout49.galaxy"),
            "UMSF49_PassiveLayout",
        ),
    ] {
        galaxy_functions::append(&mut script, source, &[symbol]);
    }
    for (field, kind, path, initial_caption) in [
        ("hud.panel", "Panel", "Shell", None),
        (
            "hud.title",
            "Label",
            "Shell/Title",
            Some("\"Param/Title\"".into()),
        ),
    ] {
        let control = Control {
            frames: Some(vec![Frame {
                axes: vec![],
                kind: format!("c_triggerControlType{kind}"),
                layout: format!("\"HUD/{path}\""),
            }]),
            initial_caption,
            external: true,
            passive: true,
            ..Default::default()
        };
        let row = plan.row(field, "Control", vec![], Phase::Save).unwrap();
        let save = control.capture(&plan, &row, &row.key_line).unwrap();
        let prep = plan.row(field, "Control", vec![], Phase::Prepare).unwrap();
        let restore = control.prepare(&plan, &prep);
        for (name, code) in [
            ("save", save.code),
            ("check", save.checks.join("\n")),
            ("load", restore.code),
            ("verify", save.readback.join("\n")),
        ] {
            script += &format!(
                "function {name}{kind}(){{let k=\"{}\";{code}\nreturn true;}}\n",
                row.key
            );
        }
    }
    script += include_str!("replay.js");
    let mut session = ums_recovery::query::Session::new(String::new(), false);
    assert_eq!(
        session.probe(&script).unwrap().1,
        ums_recovery::Scalar::Boolean(true)
    );
}
